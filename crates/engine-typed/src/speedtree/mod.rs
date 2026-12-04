//! The SpeedTree family: SpeedTreeRT, the tree library the game builds its trees' geometry with
//! (`crates/engine-speedtree`), native.
//!
//! **Threads.** A tree's geometry is computed when its model is made (`CSpeedTreeRT::Compute`,
//! `00b044a0`, from `BSTreeModel::InitFromBase`, `0066ac40`), and that runs from the loaders'
//! queued tree model (`QueuedTreeModel::Run`, `0043da00`, on the task threads) and from the tree
//! form's own load (`0050f810`, on main): [`Threads::Both`]. **Floats.** Each x87 step is computed
//! at the running thread's precision, 24 bits on main and 53 bits on the others, and stored as a
//! float where the exe stores one: through engine-core's x87 helpers (`x87_add`, `x87_mul`, ...,
//! which also keep the x87's choice of NaN and its double operands exact) or
//! `crate::native::Real`. A float the exe copies through the x87 (`FLD`, `FSTP`) is quieted as the
//! x87 quiets it.
//!
//! - [`branch`]: the Xbox PDB unit `SpeedTree/branch`, the branch builder (`CIdvBranch::Compute` and what it
//!   calls: the vertices, rings, normals, flares, buds and leaves), the `CVec3` and `CRotTransform`
//!   maths and the unit's `std::vector` code.
//! - [`indexedgeometry`]: the Xbox PDB unit `SpeedTree/indexedgeometry`, the geometry the branches fill: its
//!   detail levels and strips, the per-vertex arrays and the wind effect.

use engine_core::ptr::Ptr;
use engine_core::typed::{Family, FamilyId, Threads};
use engine_core::{entry, AbiFn};
use frond_d::idv_format_string_entry;

pub mod billboardleaf;
pub mod branch;
pub mod frond_a;
pub mod frond_b;
pub mod frond_c;
pub mod frond_d;
pub mod frond_e;
pub mod frond_f;
pub mod frond_g;
pub mod frond_h;
pub mod idvrandom;
pub mod idvspline;
pub mod idvspline_map;
pub mod idvspline_vector;
pub mod indexedgeometry;
pub mod layout;
pub mod leafinfo;
pub mod leaflod;
pub mod random;
pub mod run_b32410;
pub mod speedtreert_a;
pub mod speedtreert_b;
pub mod speedtreert_c;
pub mod speedtreert_d;
pub mod speedtreert_e;
pub mod speedtreert_f;
pub mod speedtreert_g;
pub mod speedtreert_h;
pub mod speedtreert_i;
pub mod speedtreert_j;
pub mod speedtreert_k;
pub mod treeengine;
pub mod treeengine_parse;
pub mod wind_engine;

/// This family's bit: what each `typed_call!` of it names.
pub const FAMILY: FamilyId = FamilyId::new(50);

/// `NV_TYPED=speedtree:off` turns it off. On by default, proved by its differential tests (each
/// planted mutant caught) and review.
pub static SPEEDTREE: Family = Family {
    name: "speedtree",
    id: FAMILY,
    past_gate: true,
    threads: Threads::Both,
    stage2: false,
    funcs,
};

/// The family's functions, by exe address.
#[rustfmt::skip]
fn funcs() -> Vec<(u32, AbiFn)> {
    vec![
        // the Xbox PDB unit `SpeedTree/branch`: CVec3 and CRotTransform maths.
        entry!(0x00b1_2720, branch::angle_between(Ptr, Ptr) -> f32),
        entry!(0x00b1_2790, branch::normalize(Ptr)),
        entry!(0x00b1_2810, branch::cross(Ptr, Ptr, Ptr) -> Ptr),
        entry!(0x00b1_2890, branch::vector_times_matrix(Ptr, Ptr, Ptr) -> Ptr),
        entry!(0x00b1_2940, branch::matrix_product(Ptr, Ptr, Ptr) -> Ptr),
        entry!(0x00b1_2af0, branch::identity(Ptr) -> Ptr),
        entry!(0x00b1_2b50, branch::matrix_times_vector(Ptr, Ptr, Ptr) -> Ptr),
        entry!(0x00b1_2c00, branch::rotate_yz(Ptr, f32, f32)),
        entry!(0x00b1_2d50, branch::rotate_axis(Ptr, f32, f32, f32, f32)),
        entry!(0x00b1_2ec0, branch::rotate_axis_from_identity(Ptr, f32, f32, f32, f32)),
        entry!(0x00b1_3000, branch::interpolate(Ptr, Ptr, Ptr, f32) -> Ptr),
        entry!(0x00b1_3040, branch::difference_of(Ptr, Ptr, Ptr) -> Ptr),
        entry!(0x00b1_34d0, branch::rotate_y(Ptr, f32)),
        entry!(0x00b1_4230, branch::fast_length(Ptr) -> f32),
        // CIdvBranch.
        entry!(0x00b1_0dc0, branch::construct(Ptr, Ptr) -> Ptr),
        entry!(0x00b1_0e90, branch::destruct(Ptr)),
        entry!(0x00b1_1050, branch::compute(Ptr, i32, f32, i32, Ptr, f32, f32, Ptr, Ptr, Ptr, Ptr, f32, i32, f32)),
        entry!(0x00b1_30a0, branch::vertex_construct(Ptr) -> Ptr),
        entry!(0x00b1_3100, branch::compute_bud(Ptr, Ptr, f32, u32, Ptr, f32, Ptr, Ptr, Ptr, f32, i32)),
        entry!(0x00b1_35a0, branch::build_strips(Ptr, u16, Ptr)),
        entry!(0x00b1_3820, branch::collect_branches(Ptr, Ptr)),
        entry!(0x00b1_3970, branch::parse_branch_parameter(Ptr) -> Ptr),
        entry!(0x00b1_3a40, branch::build_blossom_vectors(Ptr)),
        entry!(0x00b1_3b50, branch::is_blossom(Ptr, Ptr, f32) -> bool),
        entry!(0x00b1_3c10, branch::make_leaf(Ptr, Ptr, f32, Ptr, Ptr, Ptr, f32, i32, Ptr)),
        entry!(0x00b1_4280, branch::leaf_is_clear(Ptr, Ptr, u32, Ptr) -> bool),
        entry!(0x00b1_4450, branch::emit_ring(Ptr, Ptr, f32, f32, i32, Ptr, Ptr, f32, u32, f32, i32)),
        entry!(0x00b1_4980, branch::flare_influence(Ptr, f32, f32) -> f32),
        entry!(0x00b1_4ae0, branch::wind_at_marker(Ptr, i32, f32, f32) -> f32),
        entry!(0x00b1_4b10, branch::wind_blend(Ptr, f32, f32) -> f32),
        entry!(0x00b1_4b40, branch::compute_volume(Ptr)),
        entry!(0x00b1_4be0, branch::fill_branch(Ptr, Ptr, f32)),
        entry!(0x00b1_4ca0, branch::build_flares(Ptr, Ptr)),
        entry!(0x00b1_4e90, branch::random_between(f32, f32) -> f32),
        entry!(0x00b1_4ed0, branch::emit_normals(Ptr, Ptr, u16)),
        entry!(0x00b1_5110, branch::blended_percent(Ptr) -> f32),
        // The std::vector code of the branch unit.
        entry!(0x00b1_38c0, branch::whole_int_range(Ptr) -> u32),
        entry!(0x00b1_5170, branch::byte_vector_at(Ptr, u32) -> u32),
        entry!(0x00b1_51a0, branch::destroy_vector(Ptr)),
        entry!(0x00b1_5210, branch::destroy_flare_vector(Ptr)),
        entry!(0x00b1_5280, branch::push_flare(Ptr, Ptr)),
        entry!(0x00b1_5390, branch::push_int(Ptr, Ptr)),
        entry!(0x00b1_54d0, branch::insert_flare(Ptr, Ptr, u32, u32, Ptr) -> Ptr),
        entry!(0x00b1_5600, branch::clear_flares(Ptr)),
        entry!(0x00b1_6950, branch::int_range(u32, u32, u32, u32, u8) -> u32),
        entry!(0x00b3_2350, branch::clear_ints(Ptr)),
        // the Xbox PDB unit `SpeedTree/run_00b32410`: the checked-iterator `std::vector` code for
        // 16-bit and 32-bit elements.
        entry!(0x00b3_2410, run_b32410::fn_00b32410(Ptr, u32)),
        entry!(0x00b3_2540, run_b32410::fn_00b32540(Ptr)),
        entry!(0x00b3_2600, run_b32410::fn_00b32600(Ptr, u32, u32)),
        entry!(0x00b3_3240, run_b32410::fn_00b33240(Ptr, Ptr, u32, u32, u32) -> Ptr),
        entry!(0x00b3_3370, run_b32410::fn_00b33370(Ptr)),
        entry!(0x00b3_33e0, run_b32410::fn_00b333e0(Ptr, u32, u32)),
        entry!(0x00b3_35c0, run_b32410::fn_00b335c0(Ptr, Ptr, u32, u32, u32, u32) -> Ptr),
        entry!(0x00b3_36a0, run_b32410::fn_00b336a0(Ptr) -> Ptr),
        entry!(0x00b3_3780, run_b32410::fn_00b33780(Ptr)),
        entry!(0x00b3_37f0, run_b32410::fn_00b337f0(Ptr, u32, u32)),
        entry!(0x00b3_39d0, run_b32410::fn_00b339d0(Ptr, Ptr, u32, u32, u32) -> Ptr),
        entry!(0x00b3_3af0, run_b32410::fn_00b33af0(Ptr, Ptr, u32, u32, u32, u32) -> Ptr),
        entry!(0x00b3_4cd0, run_b32410::fn_00b34cd0(Ptr, u32) -> bool),
        entry!(0x00b3_4d90, run_b32410::fn_00b34d90(Ptr)),
        entry!(0x00b3_4e10, run_b32410::fn_00b34e10(Ptr, u32, u32, u32, u32)),
        entry!(0x00b3_5580, run_b32410::fn_00b35580(Ptr, u32, u32, u32) -> u32),
        entry!(0x00b3_55d0, run_b32410::fn_00b355d0(Ptr, Ptr) -> Ptr),
        entry!(0x00b3_57d0, run_b32410::fn_00b357d0(Ptr, Ptr) -> Ptr),
        entry!(0x00b3_59d0, run_b32410::fn_00b359d0(Ptr, u32) -> Ptr),
        entry!(0x00b3_5c30, run_b32410::fn_00b35c30(u32, u32, u32) -> u32),
        entry!(0x00b3_5ca0, run_b32410::fn_00b35ca0(u32, u32, u32, u32)),
        entry!(0x00b3_5e60, run_b32410::fn_00b35e60(u32, u32, u32) -> u32),
        entry!(0x00b3_5f00, run_b32410::fn_00b35f00(u32, u32) -> u32),
        entry!(0x00b3_62c0, run_b32410::fn_00b362c0(u32, u32, u32, u32, u32, u32) -> u32),
        entry!(0x00b3_6330, run_b32410::fn_00b36330(Ptr, Ptr) -> Ptr),
        entry!(0x00b3_6600, run_b32410::fn_00b36600(Ptr, Ptr) -> Ptr),
        entry!(0x00b3_6b10, run_b32410::fn_00b36b10(u32, u32, u32)),
        entry!(0x00b3_6b80, run_b32410::fn_00b36b80(u32, u32, u32)),
        entry!(0x00b3_6ef0, run_b32410::fn_00b36ef0(u32, u32, u32, u32) -> u32),
        entry!(0x00b3_6f60, run_b32410::fn_00b36f60(Ptr, Ptr)),
        entry!(0x00b3_7190, run_b32410::fn_00b37190(Ptr, Ptr)),
        entry!(0x00b3_26e0, run_b32410::fn_00b326e0(Ptr, u32) -> Ptr),
        entry!(0x00b3_2780, run_b32410::fn_00b32780(Ptr, u32, u32)),
        entry!(0x00b3_2880, run_b32410::resize_short_vectors(Ptr, u32, u32, u32, u32, u32, u32, u32)),
        entry!(0x00b3_2ad0, run_b32410::fn_00b32ad0(Ptr, Ptr, u32, u32, u32, u32) -> Ptr),
        entry!(0x00b3_2bb0, run_b32410::fn_00b32bb0(Ptr, u32, u32)),
        entry!(0x00b3_2c60, run_b32410::fn_00b32c60(Ptr)),
        entry!(0x00b3_2ce0, run_b32410::fn_00b32ce0(Ptr, u32, u32)),
        entry!(0x00b3_2de0, run_b32410::resize_word_vectors(Ptr, u32, u32, u32, u32, u32, u32, u32)),
        entry!(0x00b3_3030, run_b32410::fn_00b33030(Ptr, Ptr, u32, u32, u32, u32) -> Ptr),
        entry!(0x00b3_3110, run_b32410::fn_00b33110(Ptr, u32, u32)),
        entry!(0x00b3_31c0, run_b32410::fn_00b331c0(Ptr)),
        entry!(0x00b3_3bd0, run_b32410::fn_00b33bd0(Ptr, u32, u32, u32, u32)),
        entry!(0x00b3_4450, run_b32410::fn_00b34450(Ptr, u32, u32, u32, u32)),
        entry!(0x00b3_5a90, run_b32410::fn_00b35a90(u32, u32, u32) -> u32),
        entry!(0x00b3_5b60, run_b32410::fn_00b35b60(u32, u32, u32) -> u32),
        entry!(0x00b3_5ce0, run_b32410::fn_00b35ce0(u32, u32, u32) -> u32),
        entry!(0x00b3_5da0, run_b32410::fn_00b35da0(u32, u32, u32) -> u32),
        entry!(0x00b3_5f60, run_b32410::fn_00b35f60(u32, u32, u32, u32, u32, u32) -> u32),
        entry!(0x00b3_6000, run_b32410::fn_00b36000(u32, u32, u32, u32, u32, u32) -> u32),
        entry!(0x00b3_60a0, run_b32410::fn_00b360a0(u32, u32, u32, u32, u32, u32)),
        entry!(0x00b3_61b0, run_b32410::fn_00b361b0(u32, u32, u32, u32, u32, u32)),
        entry!(0x00b3_68d0, run_b32410::fn_00b368d0(u32, u32, u32, u32, u32, u32) -> u32),
        entry!(0x00b3_69f0, run_b32410::fn_00b369f0(u32, u32, u32, u32, u32, u32) -> u32),
        entry!(0x00b3_6bf0, run_b32410::fn_00b36bf0(u32, u32, u32, u32, u32, u32) -> u32),
        entry!(0x00b3_6d70, run_b32410::fn_00b36d70(u32, u32, u32, u32, u32, u32) -> u32),
        // the wind engine's constructor and its two setters.
        entry!(0x00b3_73c0, wind_engine::fn_00b373c0(Ptr) -> Ptr),
        entry!(0x00b3_7470, wind_engine::fn_00b37470(Ptr, f32, f32, f32) -> f32),
        entry!(0x00b3_7510, wind_engine::fn_00b37510(Ptr, Ptr)),
        // the Xbox PDB unit `SpeedTree/billboardleaf`: the leaf's lifetime, lighting, colour, parse
        // and the file-access byte read.
        entry!(0x00b3_f070, billboardleaf::cbillboard_leaf_scalar_deleting_destructor(Ptr<layout::CBillboardLeaf>, u32) -> Ptr<layout::CBillboardLeaf>),
        entry!(0x00b4_0150, billboardleaf::fn_00b40150(Ptr<layout::CBillboardLeaf>) -> Ptr<layout::CBillboardLeaf>),
        entry!(0x00b4_0210, billboardleaf::cbillboard_leaf_adjust_static_lighting(Ptr<layout::CBillboardLeaf>, Ptr, Ptr, f32)),
        entry!(0x00b4_02d0, billboardleaf::fn_00b402d0(Ptr<layout::CBillboardLeaf>, Ptr<layout::CBillboardLeaf>) -> Ptr<layout::CBillboardLeaf>),
        entry!(0x00b4_03a0, billboardleaf::fn_00b403a0(Ptr<layout::CBillboardLeaf>) -> Ptr<layout::CBillboardLeaf>),
        entry!(0x00b4_0430, billboardleaf::cbillboard_leaf_get_color(Ptr<layout::CBillboardLeaf>, Ptr) -> Ptr),
        entry!(0x00b4_04c0, billboardleaf::cbillboard_leaf_set_color(Ptr<layout::CBillboardLeaf>, Ptr, u8)),
        entry!(0x00b4_05c0, billboardleaf::cbillboard_leaf_parse(Ptr<layout::CTreeFileAccess>) -> Ptr<layout::CBillboardLeaf>),
        entry!(0x00b4_0800, billboardleaf::fn_00b40800(Ptr<layout::CTreeFileAccess>) -> u8),
        // the Xbox PDB unit `SpeedTree/leafinfo`: the leaf tables, the parse, the texture's
        // constructor and the texture vector's resize.
        entry!(0x00b3_cf40, leafinfo::sidv_leaf_info_init_tables(Ptr<layout::SIdvLeafInfo>, i32)),
        entry!(0x00b3_d1b0, leafinfo::sidv_leaf_info_parse(Ptr<layout::SIdvLeafInfo>, Ptr)),
        entry!(0x00b3_d720, leafinfo::fn_00b3d720(Ptr<layout::SIdvLeafTexture>) -> Ptr<layout::SIdvLeafTexture>),
        entry!(0x00b3_d910, leafinfo::texture_vector_resize(Ptr, u32, leafinfo::LeafTextureArg)),
        // the Xbox PDB unit `SpeedTree/leaflod`: the `std::vector<bool>` length check.
        entry!(0x00b4_29d0, leaflod::fn_00b429d0(Ptr)),
        // the Xbox PDB unit `SpeedTree/idvrandom`: IDV's random front end, its seeding and the
        // base classes' virtuals.
        entry!(0x00b3_f100, idvrandom::cidv_random_constructor(Ptr) -> Ptr),
        entry!(0x00b3_f130, idvrandom::cidv_random_get_uniform(Ptr, f32, f32) -> f32),
        entry!(0x00b3_f160, idvrandom::cidv_random_reseed(Ptr, i32)),
        entry!(0x00b3_f210, idvrandom::random_mean(Ptr, Ptr) -> Ptr),
        entry!(0x00b3_f240, idvrandom::random_variance(Ptr, Ptr) -> Ptr),
        entry!(0x00b3_f270, idvrandom::fn_00b3f270(Ptr) -> u32),
        entry!(0x00b3_f280, idvrandom::uniform_next(Ptr) -> f64),
        entry!(0x00b3_f2a0, idvrandom::uniform_density(Ptr, f32) -> f32),
        entry!(0x00b3_f2e0, idvrandom::random_scalar_deleting_destructor(Ptr, u32) -> Ptr),
        // the Xbox PDB unit `SpeedTree/robertdavies_random`: the Newran generator, its samplers
        // and their names.
        entry!(0x00b4_3310, random::random_raw() -> f32),
        entry!(0x00b4_3390, random::random_density(Ptr, u32) -> f32),
        entry!(0x00b4_33a0, random::random_next(Ptr) -> f32),
        entry!(0x00b4_3480, random::fn_00b43480(u32)),
        entry!(0x00b4_3490, random::random_load(Ptr)),
        entry!(0x00b4_3510, random::random_set(f64)),
        entry!(0x00b4_35f0, random::random_set_long(i32)),
        entry!(0x00b4_3630, random::pos_gen_construct(Ptr<random::PosGen>) -> Ptr<random::PosGen>),
        entry!(0x00b4_3680, random::pos_gen_mean(Ptr<random::PosGen>, Ptr) -> Ptr),
        entry!(0x00b4_36b0, random::pos_gen_destruct(Ptr<random::PosGen>)),
        entry!(0x00b4_3710, random::pos_gen_build(Ptr<random::PosGen>, u8)),
        entry!(0x00b4_3910, random::pos_gen_next(Ptr<random::PosGen>) -> f32),
        entry!(0x00b4_39e0, random::sym_gen_next(Ptr<random::PosGen>) -> f32),
        entry!(0x00b4_3ae0, random::normal_construct(Ptr<random::PosGen>) -> Ptr<random::PosGen>),
        entry!(0x00b4_3bc0, random::normal_mean(Ptr<random::PosGen>, Ptr) -> Ptr),
        entry!(0x00b4_3bf0, random::normal_variance(Ptr<random::PosGen>, Ptr) -> Ptr),
        entry!(0x00b4_3c20, random::normal_scalar_deleting_destructor(Ptr<random::PosGen>, u32) -> Ptr<random::PosGen>),
        entry!(0x00b4_3c50, random::fn_00b43c50(Ptr<random::PosGen>)),
        entry!(0x00b4_3c70, random::pos_gen_scalar_deleting_destructor(Ptr<random::PosGen>, u32) -> Ptr<random::PosGen>),
        entry!(0x00b4_3ca0, random::normal_destruct(Ptr<random::PosGen>)),
        entry!(0x00b4_3ce0, random::normal_density(Ptr<random::PosGen>, f32) -> f32),
        entry!(0x00b4_3d60, random::random_name(Ptr) -> u32),
        entry!(0x00b4_3d70, random::uniform_name(Ptr) -> u32),
        entry!(0x00b4_3d80, random::normal_name(Ptr) -> u32),
        entry!(0x00b4_3d90, random::pos_gen_name(Ptr) -> u32),
        entry!(0x00b4_3da0, random::sym_gen_name(Ptr) -> u32),
        // the Xbox PDB unit `SpeedTree/indexedgeometry`.
        entry!(0x00b2_fb30, indexedgeometry::set_num_lod_levels(Ptr, u16)),
        entry!(0x00b2_fc50, indexedgeometry::transform_coords(Ptr, Ptr)),
        entry!(0x00b2_fdc0, indexedgeometry::add_strip(Ptr, u16, u32, u16)),
        entry!(0x00b3_0020, indexedgeometry::add_color(Ptr, Ptr)),
        entry!(0x00b3_0060, indexedgeometry::pack_color(Ptr, Ptr) -> u32),
        entry!(0x00b3_00c0, indexedgeometry::add_position(Ptr, Ptr)),
        entry!(0x00b3_0190, indexedgeometry::add_normal(Ptr, Ptr)),
        entry!(0x00b3_01f0, indexedgeometry::add_tex_coords(Ptr, Ptr, i16)),
        entry!(0x00b3_04f0, indexedgeometry::add_tex_coord1(Ptr, Ptr)),
        entry!(0x00b3_0560, indexedgeometry::add_wind(Ptr, f32, u8)),
        entry!(0x00b3_05f0, indexedgeometry::add_tangent(Ptr, Ptr)),
        entry!(0x00b3_0660, indexedgeometry::add_binormal(Ptr, Ptr)),
        entry!(0x00b3_06d0, indexedgeometry::reset_strip_counter(Ptr, u16)),
        entry!(0x00b3_0730, indexedgeometry::first_strip(Ptr, u16) -> Ptr),
        entry!(0x00b3_0800, indexedgeometry::compute_wind_effect(Ptr, u16) -> bool),
        entry!(0x00b3_1020, indexedgeometry::original_coords(Ptr, u32) -> Ptr),
        entry!(0x00b3_2210, indexedgeometry::push_color(Ptr, Ptr)),
        // the tree object's accessors and the indexed-geometry front/strip getters.
        entry!(0x00b0_8c80, speedtreert_c::get_bounding_box(Ptr, u32)),
        entry!(0x00b0_8cc0, speedtreert_c::compute_leaf_static_lighting(Ptr)),
        entry!(0x00b0_96a0, speedtreert_c::construct_parse_error(Ptr, Ptr) -> Ptr),
        entry!(0x00b0_9780, speedtreert_c::parse_error_destruct(Ptr)),
        entry!(0x00b0_97b0, speedtreert_c::parse_error_copy_construct(Ptr, Ptr) -> Ptr),
        entry!(0x00b0_9f70, speedtreert_c::string_destruct(Ptr)),
        entry!(0x00b0_a260, speedtreert_c::collision_object_count(Ptr) -> i32),
        entry!(0x00b0_a2a0, speedtreert_c::get_collision_object(Ptr, u32, u32, u32, u32)),
        entry!(0x00b0_a7a0, speedtreert_c::delete_frond_geometry(Ptr)),
        entry!(0x00b0_a9a0, speedtreert_c::strip_count(Ptr, i16) -> u16),
        entry!(0x00b0_aa20, speedtreert_c::first_strip_length(Ptr, i16) -> u32),
        entry!(0x00b0_ab20, speedtreert_c::get_geometry(Ptr, u32, u32, u16, u16, u16)),
        entry!(0x00b0_b1d0, speedtreert_c::get_branch_geometry(Ptr, u32, i16)),
        entry!(0x00b0_b4b0, speedtreert_c::first_color(Ptr) -> u32),
        entry!(0x00b0_b530, speedtreert_c::first_coord(Ptr) -> u32),
        entry!(0x00b0_b5b0, speedtreert_c::first_normal(Ptr) -> u32),
        entry!(0x00b0_b630, speedtreert_c::first_binormal(Ptr) -> u32),
        entry!(0x00b0_b6b0, speedtreert_c::first_tangent(Ptr) -> u32),
        entry!(0x00b0_b730, speedtreert_c::first_tex_coord(Ptr) -> u32),
        entry!(0x00b0_b7b0, speedtreert_c::first_tex_coord1(Ptr) -> u32),
        // `CSpeedTreeRT` of the Xbox PDB unit `SpeedTree/speedtreert`.
        entry!(0x00b0_7490, speedtreert_b::store_engine_cc(Ptr, f32)),
        entry!(0x00b0_74c0, speedtreert_b::store_engine_d0(Ptr, f32)),
        entry!(0x00b0_74f0, speedtreert_b::leaf_wind_method(Ptr) -> u32),
        entry!(0x00b0_7510, speedtreert_b::set_leaf_wind_method(Ptr, u32)),
        entry!(0x00b0_76c0, speedtreert_b::branch_wind_method(Ptr) -> u32),
        entry!(0x00b0_76e0, speedtreert_b::set_branch_wind_method(Ptr, u32)),
        entry!(0x00b0_78e0, speedtreert_b::frond_wind_method(Ptr) -> u32),
        entry!(0x00b0_7900, speedtreert_b::set_frond_wind_method(Ptr, u32)),
        entry!(0x00b0_7db0, speedtreert_b::set_num_wind_matrices(u16)),
        entry!(0x00b0_7f20, speedtreert_b::resize_wind_matrices(Ptr, u16)),
        entry!(0x00b0_8050, speedtreert_b::set_local_matrices(Ptr, u32, u32)),
        entry!(0x00b0_84f0, speedtreert_b::set_discrete_leaf_flag(u32)),
        entry!(0x00b0_8500, speedtreert_b::set_two_engine_floats(Ptr, f32, f32)),
        entry!(0x00b0_85a0, speedtreert_b::discrete_frond_lod_level(Ptr, f32) -> u16),
        entry!(0x00b0_8730, speedtreert_b::frond_lod_levels(Ptr) -> u16),
        entry!(0x00b0_8750, speedtreert_b::clear_branch_colors(Ptr)),
        entry!(0x00b0_8780, speedtreert_b::clear_branch_wind(Ptr)),
        entry!(0x00b0_88b0, speedtreert_b::update_leaf_geometry(Ptr)),
        entry!(0x00b0_88d0, speedtreert_b::delete_branch_geometry(Ptr)),
        // the Xbox PDB unit `SpeedTree/speedtreert`, first group.
        entry!(0x00b0_5000, speedtreert_a::vector_times_matrix_4x4(Ptr, Ptr, Ptr) -> Ptr),
        entry!(0x00b0_50d0, speedtreert_a::destroy_embedded_tex_coords(Ptr)),
        entry!(0x00b0_5130, speedtreert_a::construct_embedded_tex_coords(Ptr) -> Ptr),
        entry!(0x00b0_5210, speedtreert_a::make_instance(Ptr) -> Ptr),
        entry!(0x00b0_6180, speedtreert_a::parse_bool(Ptr) -> bool),
        entry!(0x00b0_6260, speedtreert_a::set_size_outputs(Ptr, u32, u32)),
        entry!(0x00b0_6280, speedtreert_a::set_tree_size(Ptr, f32, f32)),
        entry!(0x00b0_6440, speedtreert_a::branch_wind_level(Ptr) -> u32),
        entry!(0x00b0_6660, speedtreert_a::set_branch_lighting_method(Ptr, u32)),
        entry!(0x00b0_6810, speedtreert_a::set_leaf_lighting_method(Ptr, u32)),
        entry!(0x00b0_69c0, speedtreert_a::set_frond_lighting_method(Ptr, u32)),
        entry!(0x00b0_6b70, speedtreert_a::get_camera(u32, u32)),
        entry!(0x00b0_7060, speedtreert_a::set_time(f32)),
        entry!(0x00b0_71c0, speedtreert_a::set_rocking_leaves(Ptr, u8)),
        entry!(0x00b0_71f0, speedtreert_a::set_num_leaf_rocking_groups(Ptr, u32)),
        entry!(0x00b0_7390, speedtreert_a::set_engine_float_9c(Ptr, f32)),
        entry!(0x00b0_73c0, speedtreert_a::set_engine_float_98(Ptr, f32)),
        entry!(0x00b0_73f0, speedtreert_a::trunk_width(Ptr) -> f32),
        entry!(0x00b0_7440, speedtreert_a::trunk_length(Ptr) -> f32),
        // the Xbox PDB unit `SpeedTree/speedtreert`.
        entry!(0x00b0_b830, speedtreert_d::wind_weights(Ptr) -> u32),
        entry!(0x00b0_c470, speedtreert_d::azimuth(Ptr) -> f32),
        entry!(0x00b0_c780, speedtreert_d::fill_billboard_vertices(Ptr, f32, f32) -> Ptr),
        entry!(0x00b0_cb10, speedtreert_d::leaf_lod_size_factors(Ptr) -> u32),
        entry!(0x00b0_cd40, speedtreert_d::parse_projected_shadow(Ptr, Ptr)),
        entry!(0x00b0_cdd0, speedtreert_d::compute_self_shadow_tex_coords(Ptr)),
        entry!(0x00b0_cf90, speedtreert_d::vec3_add(Ptr, Ptr, Ptr) -> Ptr),
        entry!(0x00b0_cff0, speedtreert_d::vec3_scale(Ptr, Ptr, f32) -> Ptr),
        entry!(0x00b0_d040, speedtreert_d::texture_names(Ptr, u32)),
        entry!(0x00b0_d490, speedtreert_d::frond_texture_name(Ptr, u32) -> u32),
        entry!(0x00b0_d5f0, speedtreert_d::horizontal_billboard_corners(Ptr)),
        entry!(0x00b0_d500, speedtreert_d::parse_user_data(Ptr, Ptr)),
        entry!(0x00b0_d7c0, speedtreert_d::copy_string(u32) -> u32),
        entry!(0x00b0_dc10, speedtreert_d::clear_vector(Ptr)),
        entry!(0x00b0_dfb0, speedtreert_d::construct_shape_vector(Ptr) -> Ptr),
        entry!(0x00b0_e090, speedtreert_d::push_shape(Ptr, Ptr)),
        entry!(0x00b0_eb30, speedtreert_d::shape_iterator_next(Ptr) -> Ptr),
        entry!(0x00b0_ebb0, speedtreert_d::shape_iterator_deref(Ptr) -> u32),
        entry!(0x00b0_ec20, speedtreert_d::word_iterator_next(Ptr) -> Ptr),
        // the tree's transient data release and `SetError`.
        entry!(0x00b0_87d0, speedtreert_g::free_transient_data(Ptr)),
        entry!(0x00b0_9270, speedtreert_g::set_error(u32)),
        // the Xbox PDB unit `SpeedTree/speedtreert`, fifth group.
        entry!(0x00b0_6c10, speedtreert_e::set_camera(u32, u32)),
        entry!(0x00b0_4db0, speedtreert_e::transform_collision_shapes(Ptr, Ptr)),
        entry!(0x00b0_7b00, speedtreert_e::set_wind_strength(Ptr, f32, f32, f32) -> f32),
        entry!(0x00b0_9730, speedtreert_e::parse_error_deleting_destruct(Ptr, u32) -> Ptr),
        entry!(0x00b0_b920, speedtreert_e::get_frond_geometry(Ptr, u32, i16)),
        entry!(0x00b0_36d0, speedtreert_h::instance_constructor(Ptr, Ptr) -> Ptr),
        entry!(0x00b0_bc00, speedtreert_h::leaf_geometry(Ptr, u32, i16)),
        entry!(0x00b0_b8b0, speedtreert_f::wind_matrix_indices(Ptr) -> u32),
        entry!(0x00b0_c8d0, speedtreert_f::get_transition_values(f32, u32, f32, f32, f32, f32, u32, u32, u32, u32)),
        entry!(0x00b0_c4f0, speedtreert_f::billboard_geometry(Ptr, u32)),
        entry!(0x00b0_c050, speedtreert_f::billboard_geometry_360(Ptr, u32, u32)),
        entry!(0x00b0_ad00, speedtreert_f::leaf_geometry_for_lod(Ptr, u32, f32)),
        // the Xbox PDB unit `SpeedTree/frondengine`, first group.
        entry!(0x00b1_8300, frond_a::level(Ptr) -> u32),
        entry!(0x00b1_8320, frond_a::enabled(Ptr) -> u8),
        entry!(0x00b1_de20, frond_a::clear_guide_vector(Ptr)),
        entry!(0x00b1_e2f0, frond_a::clear_texture_vector(Ptr)),
        // the frond engine's guide building.
        entry!(0x00b1_88d0, frond_e::begin_guide(Ptr)),
        entry!(0x00b1_8970, frond_e::guide_construct(Ptr) -> Ptr),
        entry!(0x00b1_89f0, frond_e::guide_destruct(Ptr)),
        entry!(0x00b1_8a60, frond_e::add_point(Ptr, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, f32, u32)),
        entry!(0x00b1_8b20, frond_e::vertex_construct(Ptr) -> Ptr),
        entry!(0x00b1_8b70, frond_e::end_guide(Ptr, f32)),
        entry!(0x00b1_d100, frond_e::texture_construct(Ptr) -> Ptr),

        // the frond engine's geometry building.
        entry!(0x00b1_9ad0, frond_f::blade_geometry(Ptr, Ptr)),
        entry!(0x00b1_aed0, frond_f::blade_strips(Ptr, u16, u32, Ptr)),
        entry!(0x00b1_b000, frond_f::cross_section_geometry(Ptr, Ptr)),
        entry!(0x00b1_b960, frond_f::cross_section_strips(Ptr, u32, u32, Ptr)),
        entry!(0x00b1_be50, frond_f::profile_points(Ptr, Ptr, Ptr, Ptr)),
        entry!(0x00b1_c6d0, frond_f::upload_tex_coords(Ptr, Ptr, u8, Ptr, u8)),
        // the frond engine's `std::vector` code and the `CVec3` store.
        entry!(0x00b1_add0, frond_c::vec3_store(Ptr, f32, f32, f32)),
        entry!(0x00b1_e1e0, frond_c::push_texture(Ptr, Ptr)),
        entry!(0x00b1_e640, frond_c::push_float_vector(Ptr, Ptr)),
        // the frond engine's constructor, destructor, parser, format string, profile setter,
        // compute and guide-lod builder.
        entry!(0x00b1_7fd0, frond_d::frond_engine_construct(Ptr) -> Ptr),
        entry!(0x00b1_81b0, frond_d::frond_engine_destruct(Ptr)),
        entry!(0x00b1_8340, frond_d::parse(Ptr, Ptr)),
        (0x00b1_8860, idv_format_string_entry as AbiFn),
        entry!(0x00b1_8f60, frond_d::set_profile(Ptr, Ptr)),
        entry!(0x00b1_8fd0, frond_d::compute(Ptr, Ptr, Ptr)),
        entry!(0x00b1_c850, frond_d::build_guide_lods(Ptr)),
        entry!(0x00b1_d980, frond_b::push_vertex(Ptr, Ptr)),
        entry!(0x00b1_db00, frond_b::element_at(Ptr, u32) -> Ptr),
        entry!(0x00b1_db40, frond_b::push_guide(Ptr, Ptr)),
        entry!(0x00b1_df80, frond_b::push_guide_lod(Ptr, Ptr)),
        // the frond engine's CVec3/CRotTransform helpers and its vector template code.
        entry!(0x00b1_ada0, frond_g::vec3_construct(Ptr, f32, f32, f32) -> Ptr),
        entry!(0x00b1_ae00, frond_g::rotate_x(Ptr, f32)),
        entry!(0x00b1_c7a0, frond_g::spline_assign(Ptr, Ptr) -> Ptr),
        entry!(0x00b1_d130, frond_g::cvec_vector_assign(Ptr, Ptr) -> Ptr),
        entry!(0x00b1_d5d0, frond_g::float_vector_assign(Ptr, Ptr) -> Ptr),
        entry!(0x00b1_d8a0, frond_g::guide_vector_construct(Ptr) -> Ptr),
        entry!(0x00b1_da90, frond_g::guide_vector_destruct(Ptr)),
        entry!(0x00b1_df10, frond_g::guide_lod_vector_destruct(Ptr)),
        entry!(0x00b1_e090, frond_g::texture_vector_construct(Ptr) -> Ptr),
        entry!(0x00b1_e170, frond_g::texture_vector_destruct(Ptr)),
        entry!(0x00b2_3e80, frond_g::cvec_range_copy(u32, u32, u32, u32, u32, u32) -> u32),
        entry!(0x00b4_2980, frond_g::const_iterator(Ptr, u32, Ptr) -> Ptr),
        // the frond engine's guide, guide-lod and texture vector template code.
        entry!(0x00b1_dc50, frond_h::insert_guide(Ptr, Ptr, u32, u32, Ptr) -> Ptr),
        entry!(0x00b1_dd80, frond_h::erase_guide(Ptr, Ptr, u32, u32) -> Ptr),
        entry!(0x00b1_e840, frond_h::insert_vertex(Ptr, Ptr, u32, u32, Ptr) -> Ptr),
        entry!(0x00b1_ea20, frond_h::erase_guide_range(Ptr, Ptr, u32, u32, u32, u32) -> Ptr),
        entry!(0x00b1_ecf0, frond_h::insert_n(Ptr, u32, u32, u32, Ptr)),
        entry!(0x00b1_f460, frond_h::insert_guide_lod(Ptr, Ptr, u32, u32, Ptr) -> Ptr),
        entry!(0x00b1_f650, frond_h::tidy_guide_lod(Ptr)),
        entry!(0x00b1_f6d0, frond_h::insert_texture(Ptr, Ptr, u32, u32, Ptr) -> Ptr),
        entry!(0x00b1_f800, frond_h::erase_texture_range(Ptr, Ptr, u32, u32, u32, u32) -> Ptr),
        entry!(0x00b1_f920, frond_h::reserve_textures(Ptr, u32) -> bool),
        entry!(0x00b1_f9e0, frond_h::tidy_textures(Ptr)),
        entry!(0x00b1_ff00, frond_h::iterator_difference(Ptr, Ptr) -> i32),
        entry!(0x00b0_53e0, speedtreert_i::delete_transient_data(Ptr)),
        entry!(0x00b0_5420, speedtreert_i::load_tree(Ptr, u32) -> u8),
        entry!(0x00b0_8ec0, speedtreert_i::notify_all_trees_of_event(i32)),
        entry!(0x00b0_44a0, speedtreert_j::compute(Ptr, Ptr, u32, bool) -> u8),
        entry!(0x00b0_6090, speedtreert_j::construct_memory_access(Ptr, u32, i32) -> Ptr),
        entry!(0x00b0_61e0, speedtreert_j::destruct_memory_access(Ptr)),
        entry!(0x00b0_59e0, speedtreert_j::load_tree_from_memory(Ptr, u32, u32) -> u8),
        // the tree file's lod, wind, embedded texture, composite-map and collision chunks, the
        // parse-error constructor, the by-value string constructor and `NoPath`.
        entry!(0x00b0_92a0, speedtreert_k::parse_lod_info(Ptr, Ptr)),
        entry!(0x00b0_9480, speedtreert_k::parse_error_construct(Ptr, Ptr, u32) -> Ptr),
        entry!(0x00b0_97e0, speedtreert_k::parse_wind_info(Ptr, Ptr)),
        entry!(0x00b0_9960, speedtreert_k::parse_embedded_tex_coords(Ptr, Ptr)),
        entry!(0x00b0_9ef0, speedtreert_k::string_construct_by_value(Ptr, u32, u32, u32, u32, u32, u32, u32) -> Ptr),
        entry!(0x00b0_9f90, speedtreert_k::filename_no_path(Ptr, Ptr) -> Ptr),
        entry!(0x00b0_a490, speedtreert_k::parse_collision_objects(Ptr, Ptr)),
        entry!(0x00b0_d810, speedtreert_k::parse_composite_map(Ptr, Ptr)),
        // the Xbox PDB unit `SpeedTree/treeengine`: the tree engine's lifetime, compute,
        // reduction and leaf lod builder, and its accessors.
        entry!(0x00b2_ae60, treeengine::scalar_deleting_destructor(Ptr, u32) -> Ptr),
        entry!(0x00b2_ae90, treeengine::destruct(Ptr)),
        entry!(0x00b2_af80, treeengine::compute(Ptr, f32)),
        entry!(0x00b2_b490, treeengine::vector_deleting_destructor(Ptr, u32) -> Ptr),
        entry!(0x00b2_b940, treeengine::free_transient_data(Ptr)),
        entry!(0x00b2_bc70, treeengine::set_wind_strength(Ptr, f32)),
        entry!(0x00b2_bcf0, treeengine::size_outputs(Ptr, Ptr, Ptr)),
        entry!(0x00b2_bd20, treeengine::set_size(Ptr, f32, f32)),
        entry!(0x00b2_bdc0, treeengine::set_lod_distances(Ptr, f32, f32)),
        entry!(0x00b2_c0c0, treeengine::set_seed(Ptr, u32)),
        entry!(0x00b2_c130, treeengine::reduce(Ptr)),
        entry!(0x00b2_c890, treeengine::build_leaf_lods(Ptr, f32)),
        entry!(0x00b2_cb50, treeengine::vector_8_byte_destruct(Ptr)),
        entry!(0x00b2_e1b0, treeengine::tidy_8_byte_vector(Ptr)),
        // the tree engine's file parsing and its section parsers.
        entry!(0x00b2_b550, treeengine_parse::parse(Ptr, Ptr) -> bool),
        entry!(0x00b2_b8d0, treeengine_parse::assign_after_empty(Ptr, Ptr) -> Ptr),
        entry!(0x00b2_b910, treeengine_parse::assign(Ptr, Ptr) -> Ptr),
        entry!(0x00b2_bde0, treeengine_parse::parse_tree_info(Ptr, Ptr)),
        entry!(0x00b2_c790, treeengine_parse::parse_branch_info(Ptr, Ptr)),
        entry!(0x00b2_cbc0, treeengine_parse::parse_leaf_cluster(Ptr, Ptr)),
        entry!(0x00b2_ceb0, treeengine_parse::parse_lod_info(Ptr, Ptr)),
        entry!(0x00b2_d090, treeengine_parse::parse_texture_controls(Ptr, Ptr)),
        entry!(0x00b2_d2e0, treeengine_parse::parse_flare_info(Ptr, Ptr)),
        entry!(0x00b2_db10, treeengine_parse::assign_textures(Ptr, Ptr) -> Ptr),
        entry!(0x00b2_def0, treeengine_parse::erase_one(Ptr, Ptr, u32, u32) -> Ptr),
        // the Xbox PDB unit `SpeedTree/idvspline`: the Bezier spline and the CVec maths.
        entry!(0x00b3_7660, idvspline::construct(Ptr, Ptr) -> Ptr),
        entry!(0x00b3_77c0, idvspline::copy_construct(Ptr, Ptr) -> Ptr),
        entry!(0x00b3_7880, idvspline::destruct(Ptr)),
        entry!(0x00b3_7a00, idvspline::clear_cache()),
        entry!(0x00b3_7ad0, idvspline::evaluate(Ptr, f32) -> f32),
        entry!(0x00b3_7cc0, idvspline::parse(Ptr, Ptr)),
        entry!(0x00b3_7f50, idvspline::next_token(u32, u32) -> u32),
        entry!(0x00b3_7fa0, idvspline::scaled_variance(Ptr, f32) -> f32),
        entry!(0x00b3_80e0, idvspline::add_point(Ptr, Ptr, Ptr, f32)),
        entry!(0x00b3_8430, idvspline::resample(Ptr, u32)),
        entry!(0x00b3_8b50, idvspline::point_at(Ptr, Ptr, f32) -> Ptr),
        entry!(0x00b3_8f40, idvspline::bezier(Ptr, Ptr, Ptr, Ptr, Ptr, Ptr, f32) -> Ptr),
        entry!(0x00b3_c500, idvspline::cvec_from_two(Ptr, f32, f32) -> Ptr),
        entry!(0x00b3_c550, idvspline::cvec_from_five(Ptr, f32, f32, f32, f32, f32) -> Ptr),
        entry!(0x00b3_c600, idvspline::cvec_normalize(Ptr)),
        entry!(0x00b3_c660, idvspline::cvec_add(Ptr, Ptr, Ptr) -> Ptr),
        entry!(0x00b3_c750, idvspline::cvec_subtract(Ptr, Ptr, Ptr) -> Ptr),
        entry!(0x00b3_c840, idvspline::cvec_scale(Ptr, Ptr, f32) -> Ptr),
        // the spline unit's `std::vector<CVec>`/`std::vector<float>` template code.
        entry!(0x00b3_9090, idvspline_vector::cvec_vector_destruct(Ptr)),
        entry!(0x00b3_9100, idvspline_vector::cvec_vector_push_back(Ptr, Ptr)),
        entry!(0x00b3_9210, idvspline_map::map_index(Ptr, Ptr) -> u32),
        entry!(0x00b3_93b0, idvspline_map::map_begin(Ptr, Ptr) -> Ptr),
        entry!(0x00b3_9400, idvspline_map::map_clear(Ptr)),
        entry!(0x00b3_9460, idvspline_vector::vector_proxy_delete(Ptr)),
        entry!(0x00b3_9490, idvspline_vector::cvec_vector_resize(Ptr, u32, idvspline_vector::CVecArg)),
        entry!(0x00b3_96c0, idvspline_vector::cvec_vector_insert_one(Ptr, Ptr, u32, u32, Ptr) -> Ptr),
        entry!(0x00b3_97f0, idvspline_vector::cvec_vector_tidy(Ptr)),
        entry!(0x00b3_98c0, idvspline_map::map_insert_hint(Ptr, Ptr, u32, u32, Ptr) -> Ptr),
        entry!(0x00b3_a050, idvspline_map::map_erase_subtree(Ptr, u32)),
        entry!(0x00b3_a0d0, idvspline_vector::cvec_vector_insert_n(Ptr, u32, u32, u32, Ptr)),
        entry!(0x00b3_a9b0, idvspline_map::map_insert_unique(Ptr, Ptr, Ptr) -> Ptr),
        entry!(0x00b3_ac00, idvspline_map::map_insert_node(Ptr, Ptr, u32, u32, Ptr) -> Ptr),
        entry!(0x00b3_afe0, idvspline_map::map_lower_bound(Ptr, Ptr) -> u32),
        entry!(0x00b3_b050, idvspline_map::map_iterator_new(Ptr, u32, u32) -> Ptr),
        entry!(0x00b3_b090, idvspline_map::map_iterator_value(Ptr) -> u32),
        entry!(0x00b3_b100, idvspline_map::map_iterator_increment(Ptr)),
        entry!(0x00b3_b1d0, idvspline_map::map_rotate_left(Ptr, u32)),
        entry!(0x00b3_b280, idvspline_map::map_rotate_right(Ptr, u32)),
        entry!(0x00b3_b330, idvspline_map::map_buy_node(Ptr, u32, u32, u32, Ptr, u32) -> u32),
        entry!(0x00b3_b440, idvspline_map::map_iterator_decrement(Ptr)),
        entry!(0x00b3_b540, idvspline_map::map_allocate_node(u32, u32) -> u32),
        entry!(0x00b3_b5a0, idvspline_vector::cvec_range_copy(u32, u32, u32, u32) -> u32),
        entry!(0x00b3_b5f0, idvspline_vector::cvec_uninit_fill_n(u32, u32, Ptr, u32, u32, u32)),
        entry!(0x00b3_b6f0, idvspline_vector::cvec_range_copy_alias(u32, u32, u32, u32) -> u32),
        entry!(0x00b3_b770, idvspline_map::map_construct(Ptr, Ptr, u32) -> Ptr),
        entry!(0x00b3_b810, idvspline_map::map_init(Ptr)),
        entry!(0x00b3_b880, idvspline_map::map_buy_head(Ptr) -> u32),
        entry!(0x00b3_b9d0, idvspline_map::map_allocate_head(Ptr, u32) -> u32),
        entry!(0x00b3_b9f0, idvspline_map::map_proxy_new(Ptr, u32, u32) -> Ptr),
        entry!(0x00b3_ba90, idvspline_map::map_tidy(Ptr)),
        entry!(0x00b3_bb90, idvspline_map::map_erase_range(Ptr, Ptr, u32, u32, u32, u32) -> Ptr),
        entry!(0x00b3_bd80, idvspline_map::map_erase_one(Ptr, Ptr, u32, u32) -> Ptr),
    ]
}
