//! The pathing family (F4 of the migration plan, stage 1): the code the AI threads run most. The
//! census (measure/typed/t3, `threads.tsv`) puts the navmesh search on the tasklet threads 2 to 7
//! (start `00b023f0`) and the AI threads 17 and 18, with a little on the main thread: the navmesh's
//! triangle, vertex and edge getters, the matching edge across meshes, the triangle under a point and
//! its height, the search's node keys, goal test and arrays, the point-of-view search's angles, arcs
//! and sphere tangents, the pathing locations, and the point helpers all of them call.
//!
//! Stage 1: the objects stay in guest memory where the game made them and are read through their
//! [`layout`]. Each function stays registered at its exe address; a call by address inside the family
//! is a `typed_call!`.
//!
//! **Floats.** Every function here runs on the main thread and on other threads, so the family's row
//! is [`Threads::Both`] and its maths is native (ADR-0014's float rule), without the x87 helpers: a
//! function whose float results are each one operation on two floats (a difference, a sum, a scale,
//! a quotient, a root), stored, computes in plain `f32` on every thread, which is the same float the
//! exe stores at either precision. A function with longer chains (a sum of products, a product
//! compared before it is stored) is written once over [`Real`](crate::native::Real) and runs as `f32`
//! on the main thread (its 24-bit precision rounds every step to a float, as the exe's code does
//! there) or as `f64` on the AI threads (53 bits: each step a double, only the exe's float stores
//! rounding to a float), chosen once per call from the thread's control word. The operations keep
//! the exe's order. A comparison is written as the branch the exe's `FCOM` and flag test take, so
//! unordered operands (a NaN) take the exe's branch; a comparison with one of the exe's doubles
//! compares the value as a double, as `FCOM m64` does. Floats the exe only moves through the x87
//! stack are copied plain (a signalling NaN is not quieted on the way: the game can't see it).
//! Integers and logic are exact.

use engine_core::typed::{Family, FamilyId, Threads};
use engine_core::{entry, AbiFn, Engine};

use crate::culling::layout::NiPoint3;
use crate::native::Real;
use engine_core::ptr::{Field, Ptr};
use layout::{
    AStarQueue, AStarSearch, Arc, Counter, EdgeLocation, EdgePair, MeshEdge, NavMesh, NavMeshGrid,
    NavMeshInfo, NavMeshTriangle, PathingLocation, PathingRequestClosePoint,
    PathingRequestCoveredMove, PathingRequestFlee, PathingRequestHide,
    PathingRequestOptimalLocation, Point2, SearchLocation, SimpleArray, SortNode, Sphere,
    TeleportPath,
};
use raycast::{PathingSearchRayCast, RayCastPath, RayCastPathRequest};

pub mod activation_listener;
pub mod arrays;
pub mod circle;
pub mod covered_move;
pub mod element_array;
pub mod geometry;
pub mod layout;
pub mod loadsave;
pub mod location;
pub mod mark_set;
pub mod navmesh;
pub mod navmeshmath;
pub mod navsearch;
pub mod pathbuilder;
pub mod point;
pub mod pov;
pub mod raycast;
pub mod requests;
pub mod search;
pub mod slpoint;
pub mod smoother;
pub mod teleport;

/// This family's bit: what each `typed_call!` of it names.
pub const FAMILY: FamilyId = FamilyId::new(7);

/// `NV_TYPED=pathing`. Past its speed gate (2026-11-08, together with the other five families of this crate: real
/// threads, the fixes preset, the same exe off and on, BAAB): Goodsprings 55.0 to 60.1 fps (+9.3%), the crowded
/// street at 2560x1440 8x AA 52.3 to 57.7 fps (+10.3%), the sky above it 117 to 134 fps (+14%). On unless
/// `NV_TYPED` says otherwise (`NV_TYPED=off` or `pathing:off`).
pub static PATHING: Family = Family {
    name: "pathing",
    id: FAMILY,
    past_gate: true,
    threads: Threads::Both,
    stage2: false,
    funcs,
};

/// The float `FLT_MAX` at `01016970`.
pub(crate) const FLOAT_MAX: u32 = 0x0101_6970;

/// The low word of a 64-bit integer (what the exe reads back after `FISTP qword`).
#[inline(always)]
pub(crate) fn low_word(v: i64) -> u32 {
    let b = v.to_le_bytes();
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

/// A float in the exe's data.
#[inline(always)]
pub(crate) fn float_global(e: &Engine, addr: u32) -> f32 {
    f32::from_bits(e.global::<u32>(addr))
}

/// A `double` in the exe's data.
#[inline(always)]
pub(crate) fn double_global(e: &Engine, addr: u32) -> f64 {
    f64::from_bits(e.global::<u64>(addr))
}

/// A float field loaded as `R` (`FLD dword`, or a memory operand).
#[inline(always)]
pub(crate) fn get<R: Real, S>(e: &Engine, p: Ptr<S>, f: Field<S, f32>) -> R {
    R::load(e.get(p, f).to_bits())
}

/// A float as `R`.
#[inline(always)]
pub(crate) fn real<R: Real>(v: f32) -> R {
    R::load(v.to_bits())
}

/// `FSTP dword`: `R` rounded to a float.
#[inline(always)]
pub(crate) fn float<R: Real>(v: R) -> f32 {
    f32::from_bits(v.store())
}

/// Copies a point's three floats as words (`MOV`, never through the x87 stack).
#[inline(always)]
pub(crate) fn copy_point(e: &mut Engine, from: Ptr<NiPoint3>, to: Ptr<NiPoint3>) {
    for f in [NiPoint3::x, NiPoint3::y, NiPoint3::z] {
        let v = e.get(from, f);
        e.set(to, f, v);
    }
}

/// The family's functions, by exe address.
#[rustfmt::skip]
fn funcs() -> Vec<(u32, AbiFn)> {
    vec![
        // Point helpers.
        entry!(0x0043_9ef0, point::subtract(Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>) -> Ptr<NiPoint3>),
        entry!(0x0043_9e90, point::add(Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>) -> Ptr<NiPoint3>),
        entry!(0x004a_3760, point::scaled(Ptr<NiPoint3>, f32, Ptr<NiPoint3>) -> Ptr<NiPoint3>),
        entry!(0x0043_9180, point::scale_by(Ptr<NiPoint3>, f32) -> Ptr<NiPoint3>),
        entry!(0x0063_c8a0, point::add_to(Ptr<NiPoint3>, Ptr<NiPoint3>) -> Ptr<NiPoint3>),
        entry!(0x0059_5c80, point::length_xy_squared(Ptr<NiPoint3>) -> f32),
        entry!(0x004a_7290, point::length_squared(Ptr<NiPoint3>) -> f32),
        entry!(0x0045_7990, point::length(Ptr<NiPoint3>) -> f32),
        entry!(0x0058_9850, point::length_2d(Ptr<Point2>) -> f32),
        entry!(0x0040_8840, point::abs(f32) -> f32),
        entry!(0x0040_19b0, point::root(f32) -> f32),
        entry!(0x0045_79e0, point::root_of(f32) -> f32),
        entry!(0x0040_19d0, point::root_rounded(f32) -> f32),
        entry!(0x004a_0bd0, point::negated(Ptr<NiPoint3>, Ptr<NiPoint3>) -> Ptr<NiPoint3>),
        entry!(0x0069_e0c0, point::on_circle(Ptr<Point2>, Ptr<NiPoint3>, f32) -> Ptr<NiPoint3>),
        // The navmesh.
        entry!(0x0055_82f0, navmesh::triangle(Ptr<NavMesh>, u16) -> Ptr<NavMeshTriangle>),
        entry!(0x0055_8dd0, navmesh::triangle_at(Ptr<SimpleArray>, u32) -> Ptr<NavMeshTriangle>),
        entry!(0x0055_82d0, navmesh::vertex(Ptr<NavMeshTriangle>, u32) -> u16),
        entry!(0x0055_8200, navmesh::triangle_count(Ptr<NavMesh>) -> u32),
        entry!(0x0055_8220, navmesh::center(Ptr<NavMesh>, Ptr<NiPoint3>, u16) -> Ptr<NiPoint3>),
        entry!(0x0068_f0a0, navmesh::vertex_point(Ptr<NavMesh>, u16) -> Ptr<NiPoint3>),
        entry!(0x006a_1440, navmesh::entry_12(Ptr<SimpleArray>, u32) -> u32),
        entry!(0x006a_7af0, navmesh::entry_12_of(Ptr<SimpleArray>, u32) -> u32),
        entry!(0x0069_1140, navmesh::has_flags(Ptr<NavMeshTriangle>, u32) -> bool),
        entry!(0x0068_f1d0, navmesh::edge_flag(Ptr<NavMeshTriangle>, u32) -> bool),
        entry!(0x0069_3b70, navmesh::flag_40(Ptr<NavMeshTriangle>) -> bool),
        entry!(0x0069_3b90, navmesh::flag_10(Ptr<NavMeshTriangle>) -> bool),
        entry!(0x006a_5ec0, navmesh::flag_200(Ptr<NavMeshTriangle>) -> bool),
        entry!(0x0068_f200, navmesh::has_link(Ptr<NavMeshTriangle>, i32) -> bool),
        entry!(0x0068_f2c0, navmesh::link(Ptr<NavMeshTriangle>, i32) -> u16),
        entry!(0x0068_f230, navmesh::edge_info(Ptr<NavMesh>, u16, i32) -> u32),
        entry!(0x0069_3d30, navmesh::edge_info_at(Ptr<NavMesh>, u16) -> u32),
        entry!(0x0068_efb0, navmesh::info(Ptr<NavMesh>) -> u32),
        entry!(0x0068_f460, navmesh::matching_edge(Ptr<NavMesh>, u16, i32, Ptr, Ptr, Ptr) -> bool),
        entry!(0x0068_f670, navmesh::matching_edge_of(Ptr<NavMesh>, Ptr<MeshEdge>, Ptr) -> bool),
        entry!(0x0068_f3b0, navmesh::matching_edge_held(Ptr<NavMesh>, u16, i32, Ptr, Ptr, Ptr) -> bool),
        entry!(0x0068_f0c0, navmesh::edge_points(Ptr<NavMesh>, u16, i32, Ptr<NiPoint3>, Ptr<NiPoint3>) -> bool),
        entry!(0x0068_efd0, navmesh::edge(Ptr<NavMesh>, Ptr, u16, i32) -> Ptr),
        entry!(0x0068_f040, navmesh::edge_vertices(Ptr<NavMesh>, Ptr, u16, i32) -> Ptr),
        entry!(0x0069_7980, navmesh::triangle_z(Ptr<NavMesh>, u16, Ptr<NiPoint3>, f32, f32, Ptr) -> bool),
        entry!(0x0069_8320, navmesh::crossed_edge(Ptr<NavMesh>, u16, i32, Ptr<Point2>, Ptr<Point2>) -> i32),
        entry!(0x0069_8060, navmesh::triangle_edge(Ptr<NavMesh>, u16, i32, Ptr<Point2>, Ptr<Point2>, Ptr<Point2>) -> i32),
        entry!(0x0069_6a50, navmesh::triangle_for(Ptr<NavMesh>, Ptr<NiPoint3>, u32) -> u16),
        entry!(0x0069_6cf0, navmesh::closest_triangle(Ptr<NavMesh>, Ptr<NiPoint3>, Ptr, Ptr) -> bool),
        entry!(0x0069_69e0, navmesh::grid_range(Ptr<NavMesh>, Ptr, Ptr) -> bool),
        entry!(0x0069_67c0, navmesh::grid_cell(Ptr<NavMeshGrid>, u32, u32) -> u32),
        entry!(0x0069_d370, navmesh::grid_cell_at(Ptr<NavMeshGrid>, Ptr<NiPoint3>, Ptr)),
        entry!(0x0069_71e0, navmesh::plane_normal(Ptr<NavMesh>, Ptr<NiPoint3>, u16) -> Ptr<NiPoint3>),
        entry!(0x006c_d5c0, navmesh::water_can_cross(Ptr, u32, u32, u32, Ptr<NavMesh>, u16, u32) -> bool),
        entry!(0x006a_78d0, navmesh::referenced_triangle(Ptr<MeshEdge>) -> Ptr<NavMeshTriangle>),
        entry!(0x0069_ad00, navmesh::resolve(Ptr<NavMeshInfo>, Ptr) -> bool),
        entry!(0x0069_0890, navmesh::hold(Ptr, u32)),
        entry!(0x0069_0830, navmesh::info_world_space(Ptr<NavMeshInfo>) -> u32),
        entry!(0x0069_0800, navmesh::parent_world_space(Ptr<NavMeshInfo>) -> u32),
        entry!(0x0069_dfb0, navmesh::is_loaded(Ptr<NavMeshInfo>) -> bool),
        entry!(0x006a_1b60, navmesh::info_mesh(Ptr<NavMeshInfo>) -> u32),
        entry!(0x0069_3d70, navmesh::reference_by_id(Ptr, u32) -> u32),
        entry!(0x006b_77e0, navmesh::info_for_cell(Ptr, Ptr) -> u32),
        entry!(0x006b_7850, navmesh::info_in_world(Ptr, Ptr, u32) -> u32),
        entry!(0x006d_6f40, navmesh::potential_info(u32) -> u32),
        entry!(0x006d_6f60, navmesh::potential_info_in_world(u32, u32) -> u32),
        // The search.
        entry!(0x006b_9710, search::sort_key(Ptr<SortNode>) -> f32),
        entry!(0x006b_9130, search::second_float(Ptr<SortNode>) -> f64),
        entry!(0x0069_ef80, search::request_radius(Ptr) -> f64),
        entry!(0x006a_7f50, search::first_float(Ptr<SortNode>) -> f64),
        entry!(0x006b_81d0, search::keys_equal(Ptr, u32, u32) -> u8),
        entry!(0x0069_1e50, search::keys_equal_16(Ptr, u16, u16) -> bool),
        entry!(0x006c_6a60, search::hash(Ptr<Counter>, u32) -> u32),
        entry!(0x0049_c4c0, search::hash_16(Ptr<Counter>, u16) -> u32),
        entry!(0x006a_94f0, search::node_key(Ptr, Ptr, u16) -> u32),
        entry!(0x0069_e390, search::first_word_at_94(Ptr) -> u32),
        entry!(0x006f_4790, search::scaled_cost(Ptr, Ptr<SortNode>) -> u32),
        entry!(0x006a_1f90, search::scrap_new(u32, Ptr) -> u32),
        entry!(0x006a_79c0, search::is_goal(Ptr<AStarSearch>, Ptr) -> bool),
        entry!(0x006b_8c20, search::info_is_goal(Ptr, Ptr) -> u32),
        entry!(0x006a_6eb0, search::location_center(Ptr<SearchLocation>, Ptr<NiPoint3>) -> Ptr<NiPoint3>),
        entry!(0x006a_7ad0, search::element(Ptr, u32) -> u32),
        entry!(0x0069_dec0, search::list_element(Ptr, u32) -> u32),
        entry!(0x0069_50d0, search::entry_8(Ptr<SimpleArray>, u32) -> u32),
        entry!(0x006b_3160, search::entry_14(Ptr<SimpleArray>, u32) -> u32),
        entry!(0x006d_ad90, search::entry_14_of(Ptr<SimpleArray>, u32) -> u32),
        entry!(0x006a_8500, search::free_data(Ptr<SimpleArray>)),
        entry!(0x006f_30e0, search::smoother_path_edge_array(Ptr<SimpleArray>) -> Ptr<SimpleArray>),
        entry!(0x006f_3110, search::smoother_unique_vertex_array(Ptr<SimpleArray>) -> Ptr<SimpleArray>),
        entry!(0x006f_3140, search::smoother_bounds_edge_array(Ptr<SimpleArray>) -> Ptr<SimpleArray>),
        entry!(0x006f_3170, search::smoother_array_should_shrink(Ptr<SimpleArray>) -> bool),
        entry!(0x006b_3eb0, search::init_vertices(Ptr<SimpleArray>, u32, u32)),
        entry!(0x006b_3f40, search::init_nodes(Ptr<SimpleArray>, u32, u32)),
        entry!(0x0069_2290, search::init_indices(Ptr<SimpleArray>, u32, u32)),
        entry!(0x0069_2200, search::next_index(Ptr<SimpleArray>) -> u32),
        entry!(0x006b_4060, search::next_slot(Ptr<SimpleArray>) -> u32),
        entry!(0x0069_1820, search::push_index(Ptr<SimpleArray>, Ptr) -> u32),
        entry!(0x0069_18a0, search::copy_indices(Ptr<SimpleArray>, u32, u32) -> u32),
        entry!(0x0069_1870, search::allocate_indices(Ptr<SimpleArray>, u32) -> u32),
        entry!(0x0069_af80, search::allocate_entries(Ptr<SimpleArray>, u32) -> u32),
        entry!(0x006d_b090, search::free_block(Ptr<SimpleArray>, u32)),
        entry!(0x0069_17d0, search::index_array_new(Ptr<SimpleArray>) -> Ptr<SimpleArray>),
        entry!(0x0069_1800, search::index_array_drop(Ptr<SimpleArray>)),
        entry!(0x0069_b2c0, search::edge_array_new(Ptr<SimpleArray>) -> Ptr<SimpleArray>),
        entry!(0x0069_b2f0, search::edge_array_drop(Ptr<SimpleArray>)),
        entry!(0x006a_8a30, search::construct_20s(Ptr, u32, u32)),
        entry!(0x006d_03d0, search::construct_12s(Ptr, u32, u32)),
        entry!(0x006b_40f0, search::construct_32s(Ptr, u32, u32)),
        entry!(0x006b_3de0, search::slots_new(Ptr) -> Ptr),
        entry!(0x006b_9470, search::queue_new(Ptr<AStarQueue>) -> Ptr<AStarQueue>),
        entry!(0x006a_7b10, search::search_new(Ptr<AStarSearch>) -> Ptr<AStarSearch>),
        entry!(0x006c_9900, search::at_5c(u32) -> u32),
        entry!(0x006a_9540, search::at_34(Ptr) -> u32),
        entry!(0x0069_d0c0, search::bounds_triangle_array_delete(Ptr, u32) -> Ptr),
        entry!(0x006a_bfe0, search::location_array_delete(Ptr, u32) -> Ptr),
        entry!(0x006c_78d0, search::tasklet_data_new(Ptr) -> Ptr),
        entry!(0x006c_7850, search::win32_tasklet_data_new(Ptr) -> Ptr),
        entry!(0x006e_7620, search::thread_heap_alloc(u32, u32) -> u32),
        entry!(0x006e_7650, search::cache_new(Ptr) -> Ptr),
        entry!(0x006a_68b0, search::fwd_68d0(Ptr)),
        entry!(0x006a_68d0, search::member_8_ctor(Ptr)),
        entry!(0x006a_68f0, search::construct_zeroed_fours(Ptr, u32, u32)),
        entry!(0x006e_1280, search::placement_new_ones(Ptr, u32, u32)),
        entry!(0x006e_12c0, search::array_grow(Ptr<SimpleArray>, u32, u32)),
        entry!(0x006e_1370, search::los_map_new(Ptr, u32, u32, u32, f32) -> Ptr),
        entry!(0x006e_3f10, search::delete_fwd_3a50(Ptr, u32) -> u32),
        entry!(0x006e_3f20, search::delete_fwd_3880(Ptr, u32) -> u32),
        entry!(0x006e_3e70, search::move_elements_24(Ptr, u32, u32, u32)),
        entry!(0x006f_31f0, search::array_push(Ptr<SimpleArray>) -> u32),
        entry!(0x006f_3280, search::construct_elements_10(Ptr, u32, u32)),
        entry!(0x006f_3320, search::array_init_sized(Ptr<SimpleArray>, u32, u32)),
        entry!(0x006e_3c90, search::construct_elements_24(Ptr, u32, u32)),
        entry!(0x006e_3d30, search::array_grow_3d30(Ptr<SimpleArray>, u32, u32)),
        entry!(0x0069_2870, search::small_element_new(Ptr) -> Ptr),
        entry!(0x006927d0, search::construct_small_elements(Ptr, u32, u32)),
        entry!(0x006928a0, search::move_elements_28(Ptr, u32, u32, u32)),
        entry!(0x00692940, search::navmesh_delete_fwd(Ptr, u32) -> Ptr),
        entry!(0x006a_c0b0, search::element_28_delete(Ptr, u32) -> Ptr),
        entry!(0x006a_c070, search::destruct_elements_28(Ptr, u32, u32)),
        entry!(0x006a_c010, search::array_clear_sized(Ptr<SimpleArray>, u8)),
        entry!(0x006a_c0e0, search::sl_point_search_new(Ptr) -> Ptr),
        // The navmesh search's straight-line point (navmeshsearchslpoint): its destructor and
        // scalar deleting destructor, the two request-taking search runs, the straight-line point
        // test and `IsGoalNode`.
        entry!(0x006a_c1b0, slpoint::sl_point_dtor(Ptr)),
        entry!(0x006a_c180, slpoint::sl_point_delete(Ptr, u32) -> Ptr),
        entry!(0x006a_c220, slpoint::sl_point_run(Ptr, u32, u32, u32) -> bool),
        entry!(
            0x006a_c340,
            slpoint::sl_point_run_word(Ptr, u32, u32, u32, u32, u32) -> u32
        ),
        entry!(0x006a_c8b0, slpoint::sl_point_test(Ptr, Ptr, Ptr, u32, Ptr) -> bool),
        entry!(0x006a_c3f0, slpoint::sl_point_is_goal(Ptr, Ptr) -> bool),
        entry!(0x006b_05d0, search::byte_at_40(Ptr) -> u8),
        entry!(0x006d_4ca0, search::edges_equal(Ptr<MeshEdge>, Ptr<MeshEdge>) -> bool),
        entry!(0x006d_b4f0, search::append_edge(Ptr<SimpleArray>, u32) -> u32),
        entry!(0x006e_78b0, search::solution_node(Ptr, u32) -> u32),
        entry!(0x006e_cba0, search::tagged_new(Ptr, u8, u32) -> Ptr),
        // The arrays' element constructors, construct loops, moves, grows and pushes.
        entry!(0x006c_8b30, arrays::element_ctor_8b30(Ptr) -> Ptr),
        entry!(0x006c_8a90, arrays::construct_8a90(Ptr, u32, u32)),
        entry!(0x006c_8b90, arrays::destruct_8b90(Ptr, u32, u32)),
        entry!(0x006c_8bd0, arrays::move_8bd0(Ptr, u32, u32, u32)),
        entry!(0x006d_03a0, arrays::array_a_new(Ptr<SimpleArray>) -> Ptr<SimpleArray>),
        entry!(0x006d_0420, arrays::array_b_new(Ptr<SimpleArray>) -> Ptr<SimpleArray>),
        entry!(0x006d_0450, arrays::next_slot_0450(Ptr<SimpleArray>) -> u32),
        entry!(0x006d_0510, arrays::element_delete_0510(Ptr, u32) -> Ptr),
        entry!(0x006d_04e0, arrays::array_dtor_04e0(Ptr<SimpleArray>) -> Ptr<SimpleArray>),
        entry!(0x006d_0540, arrays::move_0540(Ptr, u32, u32, u32)),
        entry!(0x006d_05e0, arrays::construct_05e0(Ptr, u32, u32)),
        entry!(0x006d_0680, arrays::grow_0680(Ptr<SimpleArray>, u32, u32)),
        entry!(0x006d_0730, arrays::move_0730(Ptr, u32, u32, u32)),
        entry!(0x006d_07d0, arrays::move_07d0(Ptr, u32, u32, u32)),
        entry!(0x0069_2320, arrays::construct_2320(Ptr, u32, u32)),
        entry!(0x0069_23c0, arrays::element_ctor_23c0(Ptr) -> Ptr),
        entry!(0x0069_23f0, arrays::init_23f0(Ptr<SimpleArray>, u32, u32)),
        entry!(0x0069_2480, arrays::move_2480(Ptr, u32, u32, u32)),
        entry!(0x0069_2520, arrays::init_2520(Ptr<SimpleArray>, u32, u32)),
        entry!(0x0069_25b0, arrays::push_25b0(Ptr<SimpleArray>) -> u32),
        entry!(0x0069_2710, arrays::element_ctor_2710(Ptr) -> Ptr),
        entry!(0x0069_2640, arrays::construct_2640(Ptr, u32, u32)),
        entry!(0x0069_26e0, arrays::element_ctor_26e0(Ptr) -> Ptr),
        // The 0x54-byte cover-location array's clear, construct, destruct, move and grow.
        entry!(0x006d_bde0, arrays::clear_54(Ptr<SimpleArray>, u8)),
        entry!(0x006d_be40, arrays::construct_bde0(Ptr, u32, u32)),
        entry!(0x006d_bee0, arrays::destruct_bde0(Ptr, u32, u32)),
        entry!(0x006d_bf20, arrays::move_bf20(Ptr, u32, u32, u32)),
        entry!(0x006d_bfc0, arrays::grow_bfc0(Ptr<SimpleArray>, u32, u32)),
        // The reference-is-set test and the POV search's constructor.
        entry!(0x0069_e090, pov::ref_is_set(Ptr) -> bool),
        entry!(0x0069_e110, pov::pov_search_new(Ptr) -> Ptr),
        // The unnamed run_006e2210 object and the flee and close-point requests.
        entry!(0x006e_22d0, requests::destruct_22d0(Ptr)),
        entry!(0x006e_2280, requests::construct_2280(Ptr, u32, Ptr) -> Ptr),
        entry!(0x006e_22f0, requests::activate_22f0(Ptr, u32) -> bool),
        entry!(0x006e_2330, requests::flags_2330(Ptr) -> bool),
        entry!(0x006e_2350, requests::save_2350(Ptr, u32)),
        entry!(0x006e_2210, requests::default_new_2210(Ptr) -> Ptr),
        entry!(0x006e_23b0, requests::load_23b0(Ptr, u32)),
        entry!(
            0x006e_3f30,
            requests::close_point_new(Ptr<PathingRequestClosePoint>) -> Ptr<PathingRequestClosePoint>
        ),
        entry!(
            0x006e_3f70,
            requests::close_point_delete(Ptr<PathingRequestClosePoint>, u32) -> Ptr<PathingRequestClosePoint>
        ),
        entry!(
            0x006e_3fb0,
            requests::close_point_copy_new(Ptr<PathingRequestClosePoint>, Ptr<PathingRequestClosePoint>) -> Ptr<PathingRequestClosePoint>
        ),
        entry!(
            0x006e_4030,
            requests::close_point_copy_to(Ptr<PathingRequestClosePoint>, Ptr<PathingRequestClosePoint>)
        ),
        entry!(0x006e_53c0, requests::flee_delete(Ptr, u32) -> Ptr),
        entry!(
            0x006e_5390,
            requests::flee_new(Ptr<PathingRequestFlee>) -> Ptr<PathingRequestFlee>
        ),
        entry!(
            0x006e_5400,
            requests::flee_copy_new(Ptr<PathingRequestFlee>, Ptr) -> Ptr<PathingRequestFlee>
        ),
        entry!(0x006e_5470, requests::flee_copy_to(Ptr<PathingRequestFlee>, Ptr)),
        entry!(0x006e_54b0, requests::flee_save(Ptr<PathingRequestFlee>, u32)),
        entry!(0x006e_54e0, requests::flee_load(Ptr<PathingRequestFlee>, u32)),
        // The hide and optimal-location requests.
        entry!(0x006e_55a0, requests::hide_delete(Ptr, u32) -> Ptr),
        entry!(
            0x006e_5510,
            requests::hide_new(Ptr<PathingRequestHide>) -> Ptr<PathingRequestHide>
        ),
        entry!(0x006e_55e0, requests::hide_dtor(Ptr<PathingRequestHide>)),
        entry!(
            0x006e_5640,
            requests::hide_copy_new(Ptr<PathingRequestHide>, Ptr) -> Ptr<PathingRequestHide>
        ),
        entry!(0x006e_56f0, requests::hide_copy_to(Ptr<PathingRequestHide>, Ptr)),
        entry!(0x006e_5740, requests::hide_save(Ptr<PathingRequestHide>, u32)),
        entry!(0x006e_5790, requests::hide_load(Ptr<PathingRequestHide>, u32)),
        entry!(0x006e_5d70, requests::opt_delete(Ptr, u32) -> Ptr),
        entry!(0x006e_5ee0, requests::opt_set_max(Ptr, f32)),
        entry!(
            0x006e_5d10,
            requests::opt_new(Ptr<PathingRequestOptimalLocation>) -> Ptr<PathingRequestOptimalLocation>
        ),
        entry!(
            0x006e_5db0,
            requests::opt_copy_new(Ptr<PathingRequestOptimalLocation>, Ptr) -> Ptr<PathingRequestOptimalLocation>
        ),
        entry!(
            0x006e_5e60,
            requests::opt_copy_to(Ptr<PathingRequestOptimalLocation>, Ptr)
        ),
        entry!(0x006e_5f00, requests::opt_save(Ptr<PathingRequestOptimalLocation>, u32)),
        entry!(0x006e_5f50, requests::opt_load(Ptr<PathingRequestOptimalLocation>, u32)),
        // The covered-move request.
        entry!(
            0x006e_4a50,
            covered_move::covered_move_new(Ptr<PathingRequestCoveredMove>) -> Ptr<PathingRequestCoveredMove>
        ),
        entry!(
            0x006e_4ba0,
            covered_move::get_type_4ba0(Ptr<PathingRequestCoveredMove>) -> u32
        ),
        entry!(
            0x006e_4bb0,
            covered_move::covered_move_delete(Ptr<PathingRequestCoveredMove>, u32) -> Ptr<PathingRequestCoveredMove>
        ),
        entry!(
            0x006e_4bf0,
            covered_move::covered_move_dtor(Ptr<PathingRequestCoveredMove>)
        ),
        entry!(0x006e_4cd0, covered_move::search_info_delete(Ptr, u32) -> Ptr),
        entry!(0x006e_4d00, covered_move::search_info_dtor(Ptr)),
        entry!(
            0x006e_4d20,
            covered_move::covered_move_copy_new(Ptr<PathingRequestCoveredMove>, Ptr<PathingRequestCoveredMove>) -> Ptr<PathingRequestCoveredMove>
        ),
        entry!(
            0x006e_4dd0,
            covered_move::covered_move_copy_to(Ptr<PathingRequestCoveredMove>, Ptr<PathingRequestCoveredMove>)
        ),
        entry!(
            0x006e_4ef0,
            covered_move::set_height_4ef0(Ptr<PathingRequestCoveredMove>, f32)
        ),
        entry!(
            0x006e_4f10,
            covered_move::set_target_4f10(Ptr<PathingRequestCoveredMove>, Ptr)
        ),
        entry!(0x006e_4f50, covered_move::reset_target_4f50(Ptr<PathingRequestCoveredMove>)),
        entry!(
            0x006e_4f90,
            covered_move::unreachable_array_4f90(Ptr<PathingRequestCoveredMove>) -> Ptr<SimpleArray>
        ),
        entry!(
            0x006e_4fb0,
            covered_move::target_array_4fb0(Ptr<PathingRequestCoveredMove>) -> Ptr<SimpleArray>
        ),
        entry!(
            0x006e_4fd0,
            covered_move::save_game_4fd0(Ptr<PathingRequestCoveredMove>, Ptr)
        ),
        entry!(
            0x006e_51a0,
            covered_move::load_game_51a0(Ptr<PathingRequestCoveredMove>, Ptr)
        ),
        entry!(
            0x006e_5330,
            covered_move::uint_array_copy_to(Ptr<SimpleArray>, Ptr<SimpleArray>)
        ),
        // The path smoother's arrays.
        entry!(0x006f_2e00, smoother::avoid_array_dtor_2e00(Ptr)),
        entry!(
            0x006f_2e20,
            smoother::avoid_buffer_realloc_2e20(Ptr, u32, u32) -> u32
        ),
        entry!(0x006e_d220, smoother::smoother_dtor_d220(Ptr)),
        entry!(0x006e_d4e0, smoother::element_delete_ed4e0(Ptr, u32) -> Ptr),
        entry!(
            0x006f_2c10,
            smoother::location_scrap_allocate_2c10(Ptr, u32) -> u32
        ),
        entry!(
            0x006f_2c40,
            smoother::location_scrap_realloc_2c40(Ptr, u32, u32) -> u32
        ),
        entry!(0x006f_2ca0, smoother::bool_scrap_array_new_2ca0(Ptr, u32) -> Ptr),
        entry!(0x006f_2d20, smoother::avoid_push_2d20(Ptr, Ptr) -> u32),
        entry!(0x006f_2d80, smoother::avoid_scrap_array_new_2d80(Ptr) -> Ptr),
        entry!(0x006f_2e40, smoother::avoid_scrap_array_dtor_2e40(Ptr)),
        entry!(
            0x006f_2ea0,
            smoother::avoid_scrap_allocate_2ea0(Ptr, u32) -> u32
        ),
        entry!(
            0x006f_2ed0,
            smoother::avoid_scrap_realloc_2ed0(Ptr, u32, u32) -> u32
        ),
        entry!(
            0x006f_2f30,
            smoother::path_edge_simple_delete_2f30(Ptr, u32) -> Ptr
        ),
        entry!(
            0x006f_2f60,
            smoother::path_edge_scrap_delete_2f60(Ptr, u32) -> Ptr
        ),
        entry!(
            0x006f_2f90,
            smoother::unique_vert_simple_delete_2f90(Ptr, u32) -> Ptr
        ),
        entry!(
            0x006f_2fc0,
            smoother::unique_vert_scrap_delete_2fc0(Ptr, u32) -> Ptr
        ),
        entry!(
            0x006f_2ff0,
            smoother::bounds_edge_simple_delete_2ff0(Ptr, u32) -> Ptr
        ),
        entry!(
            0x006f_3020,
            smoother::bounds_edge_scrap_delete_3020(Ptr, u32) -> Ptr
        ),
        entry!(
            0x006f_3050,
            smoother::location_scrap_delete_3050(Ptr, u32) -> Ptr
        ),
        entry!(
            0x006f_3080,
            smoother::avoid_simple_delete_3080(Ptr, u32) -> Ptr
        ),
        entry!(
            0x006f_30b0,
            smoother::avoid_scrap_delete_30b0(Ptr, u32) -> Ptr
        ),
        entry!(0x006f_31c0, smoother::avoid_simple_array_new_31c0(Ptr) -> Ptr),
        // The teleport path and its two arrays.
        entry!(
            0x006f_48b0,
            teleport::teleport_path_new(Ptr<TeleportPath>) -> Ptr<TeleportPath>
        ),
        entry!(0x006f_4930, teleport::teleport_path_dtor(Ptr<TeleportPath>)),
        entry!(0x006f_4990, teleport::teleport_path_clear(Ptr<TeleportPath>)),
        entry!(
            0x006f_49c0,
            teleport::teleport_path_compute_length(Ptr<TeleportPath>) -> f64
        ),
        entry!(
            0x006f_4b10,
            teleport::spaces_array_new(Ptr<SimpleArray>) -> Ptr<SimpleArray>
        ),
        entry!(0x006f_4b40, teleport::spaces_array_dtor(Ptr<SimpleArray>)),
        entry!(
            0x006f_4b60,
            teleport::doors_array_new(Ptr<SimpleArray>) -> Ptr<SimpleArray>
        ),
        entry!(0x006f_4b90, teleport::doors_array_dtor(Ptr<SimpleArray>)),
        entry!(0x006f_4bb0, teleport::doors_allocate_4bb0(Ptr, u32) -> Ptr),
        entry!(
            0x006f_4be0,
            teleport::spaces_delete_4be0(Ptr<SimpleArray>, u32) -> Ptr<SimpleArray>
        ),
        entry!(
            0x006f_4c10,
            teleport::doors_delete_4c10(Ptr<SimpleArray>, u32) -> Ptr<SimpleArray>
        ),
        entry!(
            0x006f_4c40,
            teleport::doors_init(Ptr<SimpleArray>, u32, u32)
        ),
        entry!(0x009d_9ee0, teleport::copy_to_9d9ee0(Ptr, Ptr)),
        // The navmesh-search scrap arrays, the side-field packer, the quantizer, the POV search
        // constructor and the 2D point scaler of run_006ad180.
        entry!(
            0x006a_d1b0,
            navsearch::node_scrap_array_new(Ptr, u32, u32, u32) -> Ptr
        ),
        entry!(
            0x006a_d250,
            navsearch::link_scrap_array_new(Ptr, u32, u32, u32) -> Ptr
        ),
        entry!(
            0x006a_d2f0,
            navsearch::side_field_pack(Ptr, u16, u16, u8, u8)
        ),
        entry!(0x006a_d3b0, navsearch::quantize_scaled(f32, bool, bool) -> u32),
        entry!(0x006a_d4c0, navsearch::pov_search_new(Ptr) -> Ptr),
        entry!(0x006a_d180, navsearch::scale_point_2d(Ptr, f32) -> Ptr),
        // The marked-index byte-map object of run_006df200.
        entry!(0x006d_f200, mark_set::mark_set_init(Ptr, u32, u32)),
        entry!(0x006d_f230, mark_set::mark_set_write(Ptr, Ptr) -> bool),
        entry!(0x006d_f440, mark_set::mark_set_read(Ptr, Ptr) -> bool),
        entry!(0x006d_f5f0, mark_set::mark_set_is_marked(Ptr, Ptr) -> bool),
        entry!(0x006d_f760, mark_set::index_getter_f760(Ptr) -> u16),
        entry!(0x006d_f780, mark_set::mark_set_mark(Ptr, Ptr, u8) -> bool),
        // The 6-byte-element array, the two EdgeExtraInfo loaders and the search grid of
        // run_0069d0f0.
        entry!(0x0069_d0f0, element_array::construct_elements(Ptr, u32, u32)),
        entry!(
            0x0069_d140,
            element_array::init_element_array(Ptr<SimpleArray>, u32, u32)
        ),
        entry!(0x0069_d1d0, element_array::edge_extra_info_load(Ptr, Ptr, u32)),
        entry!(
            0x0069_d240,
            element_array::edge_extra_info_load_old(Ptr, Ptr, u32)
        ),
        entry!(0x0069_d280, element_array::grid_new(Ptr<NavMeshGrid>) -> Ptr<NavMeshGrid>),
        entry!(0x0069_d2d0, element_array::grid_reset(Ptr<NavMeshGrid>)),
        entry!(
            0x0069_d4b0,
            element_array::grid_collect_triangles(Ptr<NavMeshGrid>, Ptr, u32, Ptr)
        ),
        entry!(
            0x0069_d790,
            element_array::grid_cell_corner(Ptr<NavMeshGrid>, Ptr, u32, u32) -> Ptr
        ),
        entry!(0x0069_d800, element_array::grid_setup(Ptr<NavMeshGrid>, Ptr, Ptr, u32)),
        // The 0x1c-byte obstacle vertex/edge array's init, dtors, push, construct, grow and move.
        entry!(0x006b_fe70, arrays::init_1c(Ptr<SimpleArray>, u32, u32)),
        entry!(
            0x006b_ff00,
            arrays::obstacle_vertex_array_dtor(Ptr<SimpleArray>) -> Ptr<SimpleArray>
        ),
        entry!(
            0x006b_ff30,
            arrays::obstacle_edge_array_dtor(Ptr<SimpleArray>) -> Ptr<SimpleArray>
        ),
        entry!(0x006b_fd40, arrays::push_bfd40(Ptr<SimpleArray>) -> u32),
        entry!(0x006b_fdd0, arrays::construct_1c(Ptr, u32, u32)),
        entry!(0x006b_ff60, arrays::grow_bff60(Ptr<SimpleArray>, u32, u32)),
        entry!(0x006c_0010, arrays::move_c0010(Ptr, u32, u32, u32)),
        // The virtual-pathing-node and pathing-location arrays of run_006cfe30.
        entry!(0x006c_fe30, arrays::destruct_fe30(Ptr, u32, u32)),
        entry!(0x006c_fe70, arrays::grow_fe70(Ptr<SimpleArray>, u32, u32)),
        entry!(0x006c_ff20, arrays::destruct_ff20(Ptr, u32, u32)),
        entry!(0x006d_00a0, arrays::construct_d00a0(Ptr, u32, u32)),
        entry!(0x006d_0140, arrays::init_d0140(Ptr<SimpleArray>, u32, u32)),
        entry!(0x006c_ff60, arrays::set_size_cff60(Ptr<SimpleArray>, u32, u8)),
        entry!(0x006d_01d0, arrays::set_size_d01d0(Ptr<SimpleArray>, u32, u8)),
        // The BSSimpleArray template code of run_006dc100.
        entry!(0x006d_c100, arrays::node_array_new(Ptr<SimpleArray>) -> Ptr<SimpleArray>),
        entry!(0x006d_c130, arrays::construct_dc130(Ptr, Ptr, u32)),
        entry!(0x006d_c1d0, arrays::init_dc1d0(Ptr<SimpleArray>, u32, u32)),
        entry!(0x006d_c260, arrays::add_slot_dc260(Ptr<SimpleArray>) -> u32),
        entry!(0x006d_c2f0, arrays::float_array_new(Ptr<SimpleArray>) -> Ptr<SimpleArray>),
        entry!(0x006d_c320, arrays::push_float(Ptr<SimpleArray>, Ptr) -> u32),
        entry!(
            0x006d_c370,
            arrays::crossed_triangle_array_new(Ptr<SimpleArray>) -> Ptr<SimpleArray>
        ),
        entry!(0x006d_c3a0, arrays::construct_dc3a0(Ptr, Ptr, u32)),
        entry!(0x006d_c440, arrays::init_dc440(Ptr<SimpleArray>, u32, u32)),
        entry!(0x006d_c4d0, arrays::element_dc4d0_delete(Ptr, u32) -> Ptr),
        entry!(0x006d_c500, arrays::add_slot_dc500(Ptr<SimpleArray>) -> u32),
        entry!(0x006d_c590, arrays::grow_dc590(Ptr<SimpleArray>, u32, u32)),
        entry!(0x006d_c640, arrays::move_dc640(Ptr, u32, u32, u32)),
        entry!(0x006d_c6e0, arrays::move_dc6e0(Ptr, u32, u32, u32)),
        // The point-of-view search.
        entry!(0x0069_85f0, pov::copy_pair(Ptr<Point2>, Ptr<Point2>) -> Ptr<Point2>),
        entry!(0x006b_c8b0, pov::queue_pair_new(Ptr) -> Ptr),
        entry!(0x0069_8620, pov::relative(Ptr<Point2>, Ptr<Point2>, Ptr<Point2>) -> Ptr<Point2>),
        entry!(0x006a_0e90, pov::rotated(Ptr<Point2>, Ptr<Point2>, Ptr<Point2>) -> Ptr<Point2>),
        entry!(0x0069_8680, pov::quadrant(Ptr<Point2>) -> u32),
        entry!(0x006a_0660, pov::arc_contains(Ptr<Arc>, Ptr<Point2>) -> bool),
        entry!(0x006a_04b0, pov::sphere_new(Ptr<Sphere>, Ptr<NiPoint3>, f32) -> Ptr<Sphere>),
        entry!(0x006a_04e0, pov::angle_new(Ptr<Point2>, f32) -> Ptr<Point2>),
        entry!(0x006a_05e0, pov::arc_new(Ptr<Arc>, Ptr<Point2>, Ptr<Point2>, u32) -> Ptr<Arc>),
        entry!(0x006a_0620, pov::arc_assign(Ptr<Arc>, Ptr<Arc>) -> Ptr<Arc>),
        entry!(0x006a_0480, pov::vertex_new(Ptr) -> Ptr),
        entry!(0x006a_0870, pov::tangents_new(Ptr) -> Ptr),
        entry!(0x006c_4350, pov::mesh_edge_new(Ptr<MeshEdge>, Ptr<MeshEdge>) -> Ptr<MeshEdge>),
        entry!(0x006b_c870, pov::mesh_edge_copy(Ptr<MeshEdge>, Ptr<MeshEdge>) -> Ptr<MeshEdge>),
        entry!(0x0069_a690, pov::triangle_ref_copy(Ptr<MeshEdge>, Ptr<MeshEdge>) -> Ptr<MeshEdge>),
        entry!(0x0069_a660, pov::triangle_ref_set(Ptr<MeshEdge>, u32, u16) -> Ptr<MeshEdge>),
        entry!(0x0069_a6c0, pov::mesh_edge_set(Ptr<MeshEdge>, u32, u16, u32) -> Ptr<MeshEdge>),
        entry!(0x006b_39a0, pov::edge_pair_copy(Ptr<EdgePair>, Ptr<EdgePair>) -> Ptr<EdgePair>),
        entry!(0x006a_0c10, pov::edge_location_new(Ptr<EdgeLocation>, Ptr<MeshEdge>, Ptr<NiPoint3>) -> Ptr<EdgeLocation>),
        entry!(0x006a_0e50, pov::edge_location_copy(Ptr<EdgeLocation>, Ptr<EdgeLocation>) -> Ptr<EdgeLocation>),
        entry!(0x006b_9b10, pov::distance_to_segment(Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr) -> f32),
        entry!(0x006b_a240, pov::intersection(Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>) -> bool),
        entry!(0x006b_9e90, pov::crossing(Ptr<Point2>, Ptr<Point2>, Ptr<Point2>, Ptr<Point2>, Ptr<Point2>) -> bool),
        entry!(0x006b_9cf0, pov::height_in(Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr, f32, f32) -> bool),
        entry!(0x006b_ab00, pov::segment_within(Ptr<NiPoint3>, f32, Ptr<NiPoint3>, Ptr<NiPoint3>) -> bool),
        entry!(0x006b_b570, pov::sphere_tangents(Ptr<Sphere>, Ptr<Sphere>, u32, Ptr) -> u32),
        // The unnamed geometry helpers.
        entry!(0x006b_9790, geometry::barycentric_copied(Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr) -> bool),
        entry!(0x006b_9820, geometry::barycentric_2d(Ptr<Point2>, Ptr<Point2>, Ptr<Point2>, Ptr<Point2>, Ptr) -> bool),
        entry!(0x006b_9940, geometry::distance_to_line(Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>) -> f32),
        entry!(0x006b_99e0, geometry::dot_2d(Ptr<Point2>, Ptr<Point2>) -> f32),
        entry!(0x006b_9a10, geometry::segment_plane(Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>) -> i32),
        entry!(0x006b_9c20, geometry::closest_on_segment(Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>) -> Ptr<NiPoint3>),
        entry!(0x006b_a010, geometry::segments_cross(Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>) -> bool),
        entry!(0x006b_a100, geometry::crossing_at(Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>) -> bool),
        // Pathing locations.
        entry!(0x0044_1110, location::world_space(Ptr<PathingLocation>) -> u32),
        entry!(0x006a_9520, location::is_valid(Ptr<PathingLocation>) -> bool),
        entry!(0x006d_d640, location::mesh_and_triangle(Ptr<PathingLocation>, Ptr, Ptr) -> bool),
        entry!(0x006d_d610, location::mesh(Ptr<PathingLocation>, Ptr) -> bool),
        entry!(0x006d_d6a0, location::has_triangle(Ptr<PathingLocation>) -> bool),
        entry!(0x006d_d4f0, location::cell(Ptr<PathingLocation>) -> u32),
        entry!(0x006d_cbb0, location::new(Ptr<PathingLocation>) -> Ptr<PathingLocation>),
        entry!(0x006d_cee0, location::new_at(Ptr<PathingLocation>, u32, u32, u32) -> Ptr<PathingLocation>),
        entry!(0x006d_cf20, location::new_in(Ptr<PathingLocation>, Ptr<NiPoint3>, Ptr<NavMeshInfo>) -> Ptr<PathingLocation>),
        entry!(0x006d_cc40, location::copy(Ptr<PathingLocation>, Ptr<PathingLocation>) -> Ptr<PathingLocation>),
        entry!(0x006d_cce0, location::assign(Ptr<PathingLocation>, Ptr<PathingLocation>) -> Ptr<PathingLocation>),
        entry!(0x006d_5320, location::world_location_new(Ptr) -> Ptr),
        // The PathBuilder of run_006c8d00.
        entry!(0x006c_8d00, pathbuilder::builder_delete(Ptr<pathbuilder::PathBuilder>, u32) -> Ptr<pathbuilder::PathBuilder>),
        entry!(0x006c_8d30, pathbuilder::builder_new(Ptr<pathbuilder::PathBuilder>, Ptr, Ptr<pathbuilder::PathingSolution>) -> Ptr<pathbuilder::PathBuilder>),
        entry!(0x006c_8dd0, pathbuilder::water_filter_new(Ptr) -> Ptr),
        entry!(0x006c_8df0, pathbuilder::filter_new(Ptr) -> Ptr),
        entry!(0x006c_8e10, pathbuilder::prepare(Ptr<pathbuilder::PathBuilder>) -> bool),
        entry!(0x006c_8f50, pathbuilder::build_between_infos(Ptr<pathbuilder::PathBuilder>, u32, u32) -> bool),
        entry!(0x006c_90d0, pathbuilder::add_virtual_node(Ptr<pathbuilder::PathingSolution>, Ptr) -> u32),
        entry!(0x006c_9170, pathbuilder::update_from_node(Ptr<pathbuilder::PathBuilder>, u32, Ptr) -> i32),
        entry!(0x006c_9350, pathbuilder::remove_last_current_node(Ptr<pathbuilder::PathingSolution>)),
        entry!(0x006c_9380, pathbuilder::remove_current_node_at(Ptr<pathbuilder::PathingSolution>, u32)),
        entry!(0x006c_93a0, pathbuilder::clear_loaded_range(Ptr<pathbuilder::PathingSolution>)),
        entry!(0x006c_93d0, pathbuilder::reset_loaded_range(Ptr<pathbuilder::PathBuilder>) -> u32),
        entry!(0x006c_93f0, pathbuilder::reset_nodes(Ptr<pathbuilder::PathBuilder>, u32) -> i32),
        // The ray-cast search (`PathingSearchRayCast`) of pathingsearchraycast: the constructor
        // and destructors, `BuildPath`, the cache's build and release, `InitRayCasts`, the
        // stepped and single casts, the edges' bounds and the edge removal.
        entry!(
            0x006e_61a0,
            raycast::construct(Ptr<PathingSearchRayCast>) -> Ptr<PathingSearchRayCast>
        ),

        entry!(
            0x006e_6280,
            raycast::scalar_delete(Ptr<PathingSearchRayCast>, u32) -> Ptr<PathingSearchRayCast>
        ),

        entry!(0x006e_62b0, raycast::destruct(Ptr<PathingSearchRayCast>)),
        entry!(
            0x006e_6320,
            raycast::build_path(Ptr<PathingSearchRayCast>, Ptr<RayCastPathRequest>, Ptr<RayCastPath>) -> u32
        ),

        entry!(0x006e_6ae0, raycast::build_cache(Ptr<PathingSearchRayCast>)),
        entry!(0x006e_6bd0, raycast::free_cache(Ptr<PathingSearchRayCast>)),
        entry!(0x006e_6c00, raycast::init_ray_casts(Ptr<PathingSearchRayCast>) -> bool),
        entry!(0x006e_6db0, raycast::release_ray_casts(Ptr<PathingSearchRayCast>)),
        entry!(
            0x006e_6e40,
            raycast::stepped_cast(Ptr<PathingSearchRayCast>, Ptr, Ptr) -> bool
        ),

        entry!(
            0x006e_7190,
            raycast::single_cast(Ptr<PathingSearchRayCast>, Ptr, Ptr) -> bool
        ),

        entry!(
            0x006e_7230,
            raycast::edge_bounds(Ptr<PathingSearchRayCast>, Ptr<SimpleArray>)
        ),

        entry!(0x006e_7500, raycast::remove_edge(Ptr<SimpleArray>, u32, bool)),

        // The navmesh maths: the XY-plane segment and line intersections and the segment-circle test.
        entry!(0x006b_a3d0, navmeshmath::segment_line_2d(Ptr<Point2>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>) -> Ptr<Point2>),
        entry!(0x006b_a550, navmeshmath::segment_line(Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>) -> Ptr<NiPoint3>),
        entry!(0x006b_a6e0, navmeshmath::line_hit_by_segment(Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>) -> bool),
        entry!(0x006b_a7e0, navmeshmath::segment_hit_by_line(Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>) -> bool),
        entry!(0x006b_a8c0, navmeshmath::circle_tangents(Ptr<NiPoint3>, f32, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>) -> bool),
        entry!(0x006b_a9e0, navmeshmath::segment_circle_intersection(Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, f32) -> bool),

        // The unnamed load/save helpers of run_006b4850.
        entry!(0x006b_4850, loadsave::scalar_delete(Ptr, u32) -> Ptr),
        entry!(0x006b_4b50, loadsave::load_fixed_part(Ptr, u32, Ptr, i32)),
        entry!(0x006b_4880, loadsave::fixed_part_size(Ptr) -> u32),
        entry!(0x006b_48f0, loadsave::save_fixed_part(Ptr, u32)),
        entry!(0x006b_4e10, loadsave::connections_size(Ptr) -> u32),
        entry!(0x006b_4e80, loadsave::save_connections(Ptr, u32)),

        // The hkpEntityActivationListener interface of run_006c00d0.
        entry!(0x006c_0100, activation_listener::activation_listener_new(Ptr) -> Ptr),
        entry!(0x006c_0150, activation_listener::activation_listener_destructor(Ptr)),
        entry!(0x006c_0170, activation_listener::activation_listener_forwarder(Ptr)),
        entry!(0x006c_00d0, activation_listener::deleting_destructor_00d0(Ptr, u32) -> Ptr),
        entry!(0x006c_0120, activation_listener::deleting_destructor_0120(Ptr, u32) -> Ptr),

        // The circle geometry of the path smoother (run_006bab00).
        entry!(0x006b_ac20, circle::segment_circle(Ptr<Sphere>, Ptr<circle::Segment>, Ptr) -> bool),
        entry!(0x006b_b510, circle::add_offset(Ptr<circle::Segment>, Ptr<NiPoint3>)),
        entry!(0x006b_b540, circle::direction(Ptr<circle::Segment>, Ptr<NiPoint3>) -> Ptr<NiPoint3>),
        entry!(0x006b_bad0, circle::random_in_triangle(Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>, Ptr<NiPoint3>) -> Ptr<NiPoint3>),
        entry!(0x006b_b8b0, circle::circle_test(Ptr<Sphere>, Ptr, Ptr<Sphere>) -> bool),

    ]
}
