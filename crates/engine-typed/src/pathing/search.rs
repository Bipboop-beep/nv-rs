//! The searches: node keys and costs, the navmesh search's goal test, and the arrays, queues and
//! slots the A* searches keep their nodes in.

use super::layout::{
    AStarQueue, AStarSearch, Counter, InfoNode, InfoSearch, MeshEdge, NodeSlots, PathingRequest,
    Scale, SearchLocation, SimpleArray, SmootherNode, SortNode,
};
use super::location;
use super::point::{length_xy_squared, subtract};
use super::{double_global, float_global, low_word, real, FAMILY};
use crate::culling::layout::NiPoint3;
use crate::native::{float_precision, Real};
use engine_core::ptr::Ptr;
use engine_core::typed::leaf;
use engine_core::x87::{fistp_chop64, x87_quiet_bits};
use engine_core::{args, typed_call, Engine};

/// The `double` 19 the scaled cost multiplies by (`010356e8`).
const NINETEEN: u32 = 0x0103_56e8;
/// The `double` 100 the request's radius has to pass (`01017a40`).
const HUNDRED: u32 = 0x0101_7a40;
/// The `double` 0.25 (`010290b0`).
const QUARTER: u32 = 0x0102_90b0;
/// The float -1 a new queue's best cost starts at (`01012054`).
const MINUS_ONE: u32 = 0x0101_2054;
/// The scrap heap's alignment word (`010a2720`).
const SCRAP_ALIGNMENT: u32 = 0x010a_2720;

/// Callees.
const SCRAP_ALLOCATE: u32 = 0x00aa_54a0;
const NODE_DATA: u32 = 0x0041_3f40;
const REQUEST_RADIUS: u32 = 0x009b_0bd0;
const LIST_ELEMENT: u32 = 0x005e_eda0;
const IS_FULL: u32 = 0x0043_8b90;
const GROWN_SIZE: u32 = 0x009a_3910;
const MOVE_INDICES: u32 = 0x005e_f6a0;
const MOVE_SLOTS: u32 = 0x006f_9eb0;
const CONSTRUCT_VERTICES: u32 = 0x0072_6bf0;
const CONSTRUCT_INDICES: u32 = 0x005e_f650;
const COPY_BLOCK: u32 = 0x0042_f5d0;
const ALLOCATE: u32 = 0x0040_1000;
const FREE: u32 = 0x0040_1030;
/// The triangle array's destructor body (`0069cd40`).
const TRIANGLE_ARRAY_DESTRUCT: u32 = 0x0069_cd40;
/// The pathing-location array's destructor body (`006abfc0`).
const LOCATION_ARRAY_DESTRUCT: u32 = 0x006a_bfc0;
/// `BSTaskletData`'s vtable (`0106c814`) and `BSWin32TaskletData`'s (`0106c800`).
const TASKLET_DATA_VTABLE: u32 = 0x0106_c814;
const WIN32_TASKLET_DATA_VTABLE: u32 = 0x0106_c800;
/// The tasklet data's member constructor (`0044dee0`).
const TASKLET_MEMBER_CTOR: u32 = 0x0044_dee0;
/// The thread data (`00c85750`) and its heap's allocate (`005e0ad0`).
const THREAD_DATA: u32 = 0x00c8_5750;
const HEAP_ALLOCATE: u32 = 0x005e_0ad0;
/// A cache object's vtable (`0106d4bc`) and its base constructor (`004968b0`).
const CACHE_VTABLE: u32 = 0x0106_d4bc;
const CACHE_BASE_CTOR: u32 = 0x0049_68b0;
/// `memmove` (`00ec7230`).
const MEMMOVE: u32 = 0x00ec_7230;
/// The member constructor run on `this + 8` by `006a68d0` (`0045cec0`).
const MEMBER_8_CTOR: u32 = 0x0045_cec0;
/// `00414430`, constructing four floats at a fresh element.
const FOUR_FLOATS_CTOR: u32 = 0x0041_4430;
/// The next capacity (`009a3910`) and the resize (`009f6540`) of `006f31f0`'s push.
const NEXT_CAPACITY: u32 = 0x009a_3910;
const RESIZE: u32 = 0x009f_6540;
/// The 0x28-byte element destructor of `006ac010` (`004ff7e0`).
const ELEMENT_28_DESTRUCT: u32 = 0x004f_f7e0;
/// `NavMeshSearchSLPoint`'s vtable (`0106b96c`) and its base constructor (`006a6a40`); the location
/// member's constructor (`006dcbb0`) is `location::new`.
const SL_POINT_SEARCH_VTABLE: u32 = 0x0106_b96c;
const SEARCH_BASE_CTOR: u32 = 0x006a_6a40;
/// The pathing LOS map's vtable (`0106cf5c`), its ref-object base (`004968b0`), map constructor
/// (`006e2080`) and array constructor (`0042f800`).
const LOS_MAP_VTABLE: u32 = 0x0106_cf5c;
const REF_OBJECT_CTOR: u32 = 0x0049_68b0;
const MAP_CTOR: u32 = 0x006e_2080;
const ARRAY_CTOR: u32 = 0x0042_f800;
const ARRAY_CLEAR: u32 = 0x0084_54f0;
const EDGE_ARRAY_INIT: u32 = 0x0069_ba70;
const PLACEMENT_NEW: u32 = 0x006e_6da0;
const SMOOTHER_EDGE_NEW: u32 = 0x006a_eb70;
const MEMSET: u32 = 0x0040_3d30;
const OPEN_LIST_NEW: u32 = 0x006a_8380;
const NEXT_EDGE_SLOT: u32 = 0x0097_8bc0;
const CONSTRUCT_EDGES: u32 = 0x0069_b9d0;
const EDGE_ASSIGN: u32 = 0x006d_bbb0;
const SOLUTION_NODE: u32 = 0x006e_8f40;
const TAG_INIT: u32 = 0x0044_e010;

/// The vtables the arrays' constructors and destructors install.
const INDEX_ARRAY_VTABLE: u32 = 0x0106_abe4;
const EDGE_ARRAY_VTABLE: u32 = 0x0106_b1e0;
const SEARCH_VTABLE: u32 = 0x0106_b650;
/// An array's vtable slots: allocate a buffer, free one.
const SLOT_ALLOCATE: u32 = 0x4;
const SLOT_FREE: u32 = 0x8;

// Typed from 006b9710
/// `SortNode::GetKey` (`thiscall(node)`): cost plus estimate, stored to a float (one operation:
/// plain `f32`).
pub fn sort_key(e: &mut Engine, this: Ptr<SortNode>) -> f32 {
    e.get(this, SortNode::cost) + e.get(this, SortNode::estimate)
}

// Typed from 006b9130
/// The second float (`thiscall(this)`), as `FLD` leaves it.
pub fn second_float(e: &mut Engine, this: Ptr<SortNode>) -> f64 {
    f64::from(e.get(this, SortNode::estimate))
}

// Typed from 0069ef80
/// `PathingRequest::GetRadius` (`thiscall(request)`), as `FLD` leaves it.
pub fn request_radius(e: &mut Engine, this: Ptr) -> f64 {
    f64::from(e.get(this.cast::<PathingRequest>(), PathingRequest::radius))
}

// Typed from 006a7f50
/// The first float (`thiscall(this)`), as `FLD` leaves it.
pub fn first_float(e: &mut Engine, this: Ptr<SortNode>) -> f64 {
    f64::from(e.get(this, SortNode::cost))
}

// Typed from 006b81d0
/// Whether two keys are equal (`thiscall(map, a, b)`).
pub fn keys_equal(_e: &mut Engine, _this: Ptr, a: u32, b: u32) -> u8 {
    u8::from(a == b)
}

// Typed from 00691e50
/// Whether two 16-bit keys are equal (`thiscall(map, a, b)`).
pub fn keys_equal_16(_e: &mut Engine, _this: Ptr, a: u16, b: u16) -> bool {
    a == b
}

// Typed from 006c6a60
/// `NiTMapBase::KeyToHashIndex` (`thiscall(map, key)`): `key % buckets` (`DIV`; none faults).
pub fn hash(e: &mut Engine, this: Ptr<Counter>, key: u32) -> u32 {
    key % e.get(this, Counter::buckets)
}

// Typed from 0049c4c0
/// The same for a 16-bit key (`thiscall(map, key)`).
pub fn hash_16(e: &mut Engine, this: Ptr<Counter>, key: u16) -> u32 {
    u32::from(key) % e.get(this, Counter::buckets)
}

// Typed from 006a94f0
/// A search node's key (`thiscall(search, mesh, triangle)`): the mesh's form id (`0084e3a0`) in the
/// high half, the triangle in the low.
pub fn node_key(e: &mut Engine, _this: Ptr, mesh: Ptr, index: u16) -> u32 {
    let id = typed_call!(leaf::FAMILY, 0x0084_e3a0, leaf::word_at_c(e, mesh));
    ((id & 0xffff) << 16) | u32::from(index)
}

// Typed from 0069e390
/// The first word of the object at +0x94 (`thiscall(this)`, `00559450`).
pub fn first_word_at_94(e: &mut Engine, this: Ptr) -> u32 {
    typed_call!(
        leaf::FAMILY,
        0x0055_9450,
        leaf::word_at_0(e, this.byte_add(0x94))
    )
}

/// `key * nineteen / scale` in `R` (the double 19 an exact float), as a double.
#[inline(always)]
fn scaled_key<R: Real>(key: f32, nineteen: f64, scale: f32) -> f64 {
    (real::<R>(key) * R::narrow(nineteen) / real::<R>(scale)).wide()
}

// Typed from 006f4790
/// A node's cost scaled (`thiscall(scale, node)`): 0x13 when the scale is at most the node's key
/// ([`sort_key`]); else `key * 19 / scale` truncated to a 64-bit integer, its low word. The product
/// and quotient are not stored between, so they run at the thread's precision ([`Real`]).
pub fn scaled_cost(e: &mut Engine, this: Ptr, node: Ptr<SortNode>) -> u32 {
    let this = this.cast::<Scale>();
    let key = typed_call!(FAMILY, 0x006b_9710, sort_key(e, node));
    // FLD key; FLD scale; FCOMPP; TEST AH,0x41; JP: on when the scale is above or unordered.
    if e.get(this, Scale::value) <= key {
        return 0x13;
    }
    let nineteen = double_global(e, NINETEEN);
    let scale = e.get(this, Scale::value);
    let v = if float_precision() {
        scaled_key::<f32>(key, nineteen, scale)
    } else {
        scaled_key::<f64>(key, nineteen, scale)
    };
    low_word(fistp_chop64(v))
}

// Typed from 006a1f90
/// `operator new` on a scrap heap (`cdecl(size, heap)`): `00aa54a0` with the heap's alignment.
pub fn scrap_new(e: &mut Engine, size: u32, heap: Ptr) -> u32 {
    let alignment = e.global::<u32>(SCRAP_ALIGNMENT);
    e.call(SCRAP_ALLOCATE, &args![heap, size, alignment]).u32()
}

/// Whether `xy` is below `t2 * (t * quarter)` in `R` (the products unstored).
#[inline(always)]
fn within_radius<R: Real>(xy: f32, t: f64, quarter: f64, t2: f64) -> bool {
    let limit = R::narrow(t2) * (R::narrow(t) * R::narrow(quarter));
    real::<R>(xy) < limit
}

// Typed from 006a79c0
/// `NavMeshSearch::IsGoalNode` (Xbox PDB, `thiscall(search, node)`): with a request whose radius is
/// above 100, a node whose centre is within half the request's radius of the goal's in x and y
/// (squared against `r * (r * 0.25)`, `009b0bd0` read twice, at the thread's precision) and farther
/// in x and y than in z; else the node on the goal's mesh and triangle.
pub fn is_goal(e: &mut Engine, this: Ptr<AStarSearch>, node: Ptr) -> bool {
    let request = e.get(this, AStarSearch::request);
    if request != 0 {
        let r = typed_call!(FAMILY, 0x0069_ef80, request_radius(e, Ptr::new(request)));
        // FCOMP m64; TEST AH,0x41: on when above 100.
        if r > double_global(e, HUNDRED) {
            let near = e.with_stack(0x24, |e, locals| {
                let node_center = locals.cast::<NiPoint3>();
                let goal_center = locals.byte_add(0xc).cast::<NiPoint3>();
                let difference = locals.byte_add(0x18).cast::<NiPoint3>();
                let data = e.call(NODE_DATA, &args![node]).u32();
                let c1 = typed_call!(
                    FAMILY,
                    0x006a_6eb0,
                    location_center(e, Ptr::new(data), node_center)
                );
                let goal = this.at(AStarSearch::goal);
                let c2 = typed_call!(FAMILY, 0x006a_6eb0, location_center(e, goal, goal_center));
                typed_call!(FAMILY, 0x0043_9ef0, subtract(e, c2, difference, c1));
                let xy = typed_call!(FAMILY, 0x0059_5c80, length_xy_squared(e, difference));
                // One operation on two floats: plain `f32`.
                let zz = e.get(difference, NiPoint3::z) * e.get(difference, NiPoint3::z);
                let t = e.call(REQUEST_RADIUS, &args![request]).f64();
                let quarter = double_global(e, QUARTER);
                let t2 = e.call(REQUEST_RADIUS, &args![request]).f64();
                // FLD xy; FCOMPP against the limit: on when below.
                let below = if float_precision() {
                    within_radius::<f32>(xy, t, quarter, t2)
                } else {
                    within_radius::<f64>(xy, t, quarter, t2)
                };
                if !below {
                    return false;
                }
                // FLD zz; FLD xy; FCOMPP: on when xy is above zz.
                xy > zz
            });
            if near {
                return true;
            }
        }
    }
    let data = Ptr::<SearchLocation>::new(e.call(NODE_DATA, &args![node]).u32());
    if e.get(data, SearchLocation::mesh) != e.get(this.at(AStarSearch::goal), SearchLocation::mesh)
    {
        return false;
    }
    let data = Ptr::<SearchLocation>::new(e.call(NODE_DATA, &args![node]).u32());
    e.get(data, SearchLocation::triangle)
        == e.get(this.at(AStarSearch::goal), SearchLocation::triangle)
}

// Typed from 006b8c20
/// `NavMeshInfoSearch::IsGoalNode` (`thiscall(search, node)`): the node's info is the goal.
pub fn info_is_goal(e: &mut Engine, this: Ptr, node: Ptr) -> u32 {
    let goal = e.get(this.cast::<InfoSearch>(), InfoSearch::goal);
    u32::from(e.get(node.cast::<InfoNode>(), InfoNode::info) == goal)
}

// Typed from 006a6eb0
/// A search location's point as a new point (`thiscall(location, out)`), each float passed on (through
/// the x87 stack in the exe).
pub fn location_center(
    e: &mut Engine,
    this: Ptr<SearchLocation>,
    out: Ptr<NiPoint3>,
) -> Ptr<NiPoint3> {
    let p = this.at(SearchLocation::point);
    let z = e.get(p, NiPoint3::z);
    let y = e.get(p, NiPoint3::y);
    let x = e.get(p, NiPoint3::x);
    typed_call!(leaf::FAMILY, 0x0041_6870, leaf::point3_new(e, out, x, y, z));
    out
}

// Typed from 006a7ad0
/// `BSSimpleArray::operator[]` (`thiscall(array, index)`, `00877a30`).
pub fn element(e: &mut Engine, this: Ptr, index: u32) -> u32 {
    typed_call!(
        leaf::FAMILY,
        0x0087_7a30,
        leaf::array_element(e, this, index)
    )
}

// Typed from 0069dec0
/// Element `index` of a triangle list (`thiscall(list, index)`, `005eeda0`).
pub fn list_element(e: &mut Engine, this: Ptr, index: u32) -> u32 {
    e.call(LIST_ELEMENT, &args![this, index]).u32()
}

// Typed from 006950d0
/// Entry `index` of an array of 8-byte entries (`thiscall(array, index)`), unchecked.
pub fn entry_8(e: &mut Engine, this: Ptr<SimpleArray>, index: u32) -> u32 {
    e.get(this, SimpleArray::data)
        .wrapping_add(index.wrapping_mul(8))
}

// Typed from 006b3160
/// Entry `index` of an array of 0x14-byte entries (`thiscall(array, index)`), unchecked.
pub fn entry_14(e: &mut Engine, this: Ptr<SimpleArray>, index: u32) -> u32 {
    index
        .wrapping_mul(0x14)
        .wrapping_add(e.get(this, SimpleArray::data))
}

// Typed from 006dad90
/// The same entry through [`entry_14`] (`thiscall(array, index)`).
pub fn entry_14_of(e: &mut Engine, this: Ptr<SimpleArray>, index: u32) -> u32 {
    typed_call!(FAMILY, 0x006b_3160, entry_14(e, this, index))
}

// Typed from 006a8500
/// Frees an array's buffer (`thiscall(array)`): the vtable's free slot, then a null buffer.
pub fn free_data(e: &mut Engine, this: Ptr<SimpleArray>) {
    let data = e.get(this, SimpleArray::data);
    e.vcall(this.addr(), SLOT_FREE, &args![data]);
    e.set(this, SimpleArray::data, 0);
}

/// `BSSimpleArray::BSSimpleArray(capacity, size)` (Xbox PDB): all three words zero; the capacity
/// raised to the size; a buffer of the capacity from the vtable's allocate slot; `size` elements
/// constructed in it.
pub(crate) fn init_array(
    e: &mut Engine,
    this: Ptr<SimpleArray>,
    capacity: u32,
    size: u32,
    make_elements: impl FnOnce(&mut Engine, u32, u32),
) {
    e.set(this, SimpleArray::data, 0);
    e.set(this, SimpleArray::size, 0);
    e.set(this, SimpleArray::capacity, 0);
    let capacity = capacity.max(size);
    if capacity > 0 {
        let data = e.vcall(this.addr(), SLOT_ALLOCATE, &args![capacity]).u32();
        e.set(this, SimpleArray::data, data);
        e.set(this, SimpleArray::capacity, capacity);
    }
    if size > 0 {
        let data = e.get(this, SimpleArray::data);
        make_elements(e, data, size);
        e.set(this, SimpleArray::size, size);
    }
}

// Typed from 006b3eb0
/// `BSSimpleArray::BSSimpleArray` of the vertex arrays (`thiscall(array, capacity, size)`), the
/// elements made by `00726bf0`.
pub fn init_vertices(e: &mut Engine, this: Ptr<SimpleArray>, capacity: u32, size: u32) {
    init_array(e, this, capacity, size, |e, data, size| {
        e.call(CONSTRUCT_VERTICES, &args![this, data, size]);
    });
}

// Typed from 006b3f40
/// The same for the node arrays, the elements made by [`construct_12s`].
pub fn init_nodes(e: &mut Engine, this: Ptr<SimpleArray>, capacity: u32, size: u32) {
    init_array(e, this, capacity, size, |e, data, size| {
        typed_call!(
            FAMILY,
            0x006d_03d0,
            construct_12s(e, this.cast(), data, size)
        );
    });
}

// Typed from 00692290
/// The same for the index arrays, the elements made by `005ef650`.
pub fn init_indices(e: &mut Engine, this: Ptr<SimpleArray>, capacity: u32, size: u32) {
    init_array(e, this, capacity, size, |e, data, size| {
        e.call(CONSTRUCT_INDICES, &args![this, data, size]);
    });
}

/// The next free index of an array, growing it when full (`00438b90`): an empty one gets four from
/// the allocate slot, else the grown size (`009a3910`) and a move (`grow`); the count is raised.
pub(crate) fn next_of(e: &mut Engine, this: Ptr<SimpleArray>, grow: u32) -> u32 {
    if e.call(IS_FULL, &args![this]).u8() != 0 {
        if e.get(this, SimpleArray::capacity) == 0 {
            let n = 4u32;
            let data = e.vcall(this.addr(), SLOT_ALLOCATE, &args![n]).u32();
            e.set(this, SimpleArray::data, data);
            e.set(this, SimpleArray::capacity, n);
        } else {
            let n = e.call(GROWN_SIZE, &args![this]).u32();
            let count = e.get(this, SimpleArray::size);
            e.call(grow, &args![this, n, count]);
            e.set(this, SimpleArray::capacity, n);
        }
    }
    let size = e.get(this, SimpleArray::size).wrapping_add(1);
    e.set(this, SimpleArray::size, size);
    e.get(this, SimpleArray::size).wrapping_sub(1)
}

// Typed from 00692200
/// The next index of an index array (`thiscall(array)`), grown by `005ef6a0`.
pub fn next_index(e: &mut Engine, this: Ptr<SimpleArray>) -> u32 {
    next_of(e, this, MOVE_INDICES)
}

// Typed from 006b4060
/// The next index of a slot array (`thiscall(array)`), grown by `006f9eb0`.
pub fn next_slot(e: &mut Engine, this: Ptr<SimpleArray>) -> u32 {
    next_of(e, this, MOVE_SLOTS)
}

// Typed from 00691820
/// Appends a 16-bit value (`thiscall(array, value)`): the next index ([`next_index`]), the element
/// constructed (`005ef650`), the value copied; the index.
pub fn push_index(e: &mut Engine, this: Ptr<SimpleArray>, value: Ptr) -> u32 {
    let i = typed_call!(FAMILY, 0x0069_2200, next_index(e, this));
    let slot = e
        .get(this, SimpleArray::data)
        .wrapping_add(i.wrapping_mul(2));
    e.call(CONSTRUCT_INDICES, &args![this, slot, 1u32]);
    let v = e.mem.u16(value.addr());
    let slot = e
        .get(this, SimpleArray::data)
        .wrapping_add(i.wrapping_mul(2));
    e.mem.set_u16(slot, v);
    i
}

// Typed from 006918a0
/// Copies `count` 16-bit values out of a block (`thiscall(array, block, count)`, `0042f5d0`).
pub fn copy_indices(e: &mut Engine, _this: Ptr<SimpleArray>, block: u32, count: u32) -> u32 {
    e.call(COPY_BLOCK, &args![block, count << 1]).u32()
}

// Typed from 00691870
/// A buffer of `count` 16-bit values (`thiscall(array, count)`, `00401000`).
pub fn allocate_indices(e: &mut Engine, _this: Ptr<SimpleArray>, count: u32) -> u32 {
    e.call(ALLOCATE, &args![count << 1]).u32()
}

// Typed from 0069af80
/// A buffer of `count` 0xc-byte entries (`thiscall(array, count)`, `00401000`).
pub fn allocate_entries(e: &mut Engine, _this: Ptr<SimpleArray>, count: u32) -> u32 {
    e.call(ALLOCATE, &args![count.wrapping_mul(0xc)]).u32()
}

// Typed from 006db090
/// Frees a buffer (`thiscall(array, block)`, `00401030`).
pub fn free_block(e: &mut Engine, _this: Ptr<SimpleArray>, block: u32) {
    e.call(FREE, &args![block]);
}

// Typed from 006917d0
/// `BSSimpleArray<unsigned short>::BSSimpleArray` (`thiscall(array)`): the vtable, then empty
/// ([`init_indices`]).
pub fn index_array_new(e: &mut Engine, this: Ptr<SimpleArray>) -> Ptr<SimpleArray> {
    e.set(this, SimpleArray::vtable, INDEX_ARRAY_VTABLE);
    typed_call!(FAMILY, 0x0069_2290, init_indices(e, this, 0, 0));
    this
}

// Typed from 00691800
/// Its destructor (`thiscall(array)`): the vtable, then `008454f0` frees the elements.
pub fn index_array_drop(e: &mut Engine, this: Ptr<SimpleArray>) {
    e.set(this, SimpleArray::vtable, INDEX_ARRAY_VTABLE);
    e.call(ARRAY_CLEAR, &args![this, 1u32]);
}

// Typed from 0069b2c0
/// The edge array's constructor (`thiscall(array)`): the vtable, then empty (`0069ba70`).
pub fn edge_array_new(e: &mut Engine, this: Ptr<SimpleArray>) -> Ptr<SimpleArray> {
    e.set(this, SimpleArray::vtable, EDGE_ARRAY_VTABLE);
    e.call(EDGE_ARRAY_INIT, &args![this, 0u32, 0u32]);
    this
}

// Typed from 0069b2f0
/// Its destructor (`thiscall(array)`).
pub fn edge_array_drop(e: &mut Engine, this: Ptr<SimpleArray>) {
    e.set(this, SimpleArray::vtable, EDGE_ARRAY_VTABLE);
    e.call(ARRAY_CLEAR, &args![this, 1u32]);
}

/// `count` placements of `size` bytes from `elements` on (`006e6da0`).
fn construct_each(e: &mut Engine, elements: u32, count: u32, size: u32) {
    for i in 0..count {
        let at = i.wrapping_mul(size).wrapping_add(elements);
        e.call(PLACEMENT_NEW, &args![size, at]);
    }
}

// Typed from 006a8a30
/// Constructs `count` 0x14-byte elements (`thiscall(array, elements, count)`).
pub fn construct_20s(e: &mut Engine, _this: Ptr, elements: u32, count: u32) {
    construct_each(e, elements, count, 0x14);
}

// Typed from 006d03d0
/// Constructs `count` 0xc-byte elements (`thiscall(array, elements, count)`).
pub fn construct_12s(e: &mut Engine, _this: Ptr, elements: u32, count: u32) {
    construct_each(e, elements, count, 0xc);
}

// Typed from 006b40f0
/// Constructs `count` 0x20-byte path-smoother edges (`thiscall(array, elements, count)`): each
/// placement that isn't null runs the constructor `006aeb70`.
pub fn construct_32s(e: &mut Engine, _this: Ptr, elements: u32, count: u32) {
    for i in 0..count {
        let at = (i << 5).wrapping_add(elements);
        let p = e.call(PLACEMENT_NEW, &args![0x20u32, at]).u32();
        if p != 0 {
            e.call(SMOOTHER_EDGE_NEW, &args![p]);
        }
    }
}

// Typed from 006b3de0
/// The node slots' constructor (`thiscall(slots)`): the count zero, the slots cleared (`memset`).
pub fn slots_new(e: &mut Engine, this: Ptr) -> Ptr {
    e.set(this.cast::<NodeSlots>(), NodeSlots::count, 0);
    e.call(MEMSET, &args![this, 0u32, 0x1fdcu32]);
    this
}

// Typed from 006b9470
/// `AStarQueue::AStarQueue` (`thiscall(queue)`): the best cost -1, the slots cleared.
pub fn queue_new(e: &mut Engine, this: Ptr<AStarQueue>) -> Ptr<AStarQueue> {
    let best = float_global(e, MINUS_ONE);
    e.set(this, AStarQueue::best, best);
    e.call(MEMSET, &args![this.byte_add(4), 0u32, 0x50u32]);
    this
}

// Typed from 006a7b10
/// `AStarSearch<NavMeshSearchNode, NavMeshSearchLink>::AStarSearch` (Xbox PDB, `thiscall(search)`):
/// the vtable, the open list (`006a8380`), the slots, the queue, three words and a flag cleared.
pub fn search_new(e: &mut Engine, this: Ptr<AStarSearch>) -> Ptr<AStarSearch> {
    e.set(this, AStarSearch::vtable, SEARCH_VTABLE);
    e.call(OPEN_LIST_NEW, &args![this.byte_add(4)]);
    typed_call!(FAMILY, 0x006b_3de0, slots_new(e, this.byte_add(0x14)));
    typed_call!(
        FAMILY,
        0x006b_9470,
        queue_new(e, this.at(AStarSearch::queue))
    );
    e.set(this, AStarSearch::unknown_2048, 0);
    e.set(this, AStarSearch::unknown_204c, 0);
    e.set(this, AStarSearch::unknown_2050, 0);
    e.set(this, AStarSearch::done, 0);
    this
}

// Typed from 006c9900
/// The address of the object's part at +0x5c (`thiscall(this)`).
pub fn at_5c(_e: &mut Engine, this: u32) -> u32 {
    this.wrapping_add(0x5c)
}

// Typed from 006a9540
/// The address of the request's part at +0x34 (`thiscall(request)`).
pub fn at_34(_e: &mut Engine, this: Ptr) -> u32 {
    this.addr().wrapping_add(0x34)
}

// Typed from 0069d0c0
/// `BSSimpleArray<NavMeshBounds::NavMeshBoundsTriangle,1024>`'s scalar deleting destructor
/// (`thiscall(this, flags) -> this`): the destructor body `0069cd40`, then `operator delete`
/// (`00401030`) on `this` when bit 0 of `flags` is set.
pub fn bounds_triangle_array_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    e.call(TRIANGLE_ARRAY_DESTRUCT, &args![this]);
    if flags & 1 != 0 {
        e.call(FREE, &args![this]);
    }
    this
}

// Typed from 006abfe0
/// `BSSimpleArray<PathingLocation,1024>`'s scalar deleting destructor (`thiscall(this, flags)
/// -> this`): the destructor body `006abfc0`, then `operator delete` on `this` when bit 0 of
/// `flags` is set.
pub fn location_array_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    e.call(LOCATION_ARRAY_DESTRUCT, &args![this]);
    if flags & 1 != 0 {
        e.call(FREE, &args![this]);
    }
    this
}

// Typed from 006c78d0
/// `BSTaskletData`'s constructor (`thiscall(this) -> this`): vtable `0106c814`, the flag byte at
/// +4 cleared.
pub fn tasklet_data_new(e: &mut Engine, this: Ptr) -> Ptr {
    e.mem.set_u32(this.addr(), TASKLET_DATA_VTABLE);
    e.mem.set_u8(this.addr() + 4, 0);
    this
}

// Typed from 006c7850
/// `BSWin32TaskletData`'s constructor (`thiscall(this) -> this`): the `BSTaskletData` base
/// (`006c78d0`), vtable `0106c800`, the word at +8 cleared, the byte at +0xc set to 1, and the
/// member at +0x10 constructed (`0044dee0`).
pub fn win32_tasklet_data_new(e: &mut Engine, this: Ptr) -> Ptr {
    let base = this.addr();
    typed_call!(FAMILY, 0x006c_78d0, tasklet_data_new(e, this));
    e.mem.set_u32(base, WIN32_TASKLET_DATA_VTABLE);
    e.mem.set_u32(base + 8, 0);
    e.mem.set_u8(base + 0xc, 1);
    e.call(TASKLET_MEMBER_CTOR, &args![base + 0x10]);
    this
}

// Typed from 006e7620
/// An allocation from the thread's heap (`cdecl(size, extra)`): the thread data (`00c85750`),
/// its heap (`006815c0`), then `005e0ad0(heap, size rounded up to 0x80, extra)`.
pub fn thread_heap_alloc(e: &mut Engine, size: u32, extra: u32) -> u32 {
    let thread_data = e.call(THREAD_DATA, &[]).u32();
    let heap = typed_call!(leaf::FAMILY, 0x0068_15c0, leaf::same_word(e, thread_data));
    e.call(
        HEAP_ALLOCATE,
        &args![heap, size.wrapping_add(0x7f) & 0xffff_ff80, extra],
    )
    .u32()
}

// Typed from 006e7650
/// A cache object's constructor (`thiscall(this) -> this`): the base `004968b0`, vtable
/// `0106d4bc`, the members at +8, +0x20 and +0x30 constructed (`006e9050`, `006e9230`, `00438660`),
/// in that order, and the byte at +0x40 cleared.
pub fn cache_new(e: &mut Engine, this: Ptr) -> Ptr {
    let base = this.addr();
    e.call(CACHE_BASE_CTOR, &args![this]);
    e.mem.set_u32(base, CACHE_VTABLE);
    e.call(0x006e_9050, &args![base + 8]);
    e.call(0x006e_9230, &args![base + 0x20]);
    e.call(0x0043_8660, &args![base + 0x30]);
    e.mem.set_u8(base + 0x40, 0);
    this
}

// Typed from 006a68b0
/// Forwards `this` to `006a68d0` (`thiscall`, plain `RET`).
pub fn fwd_68d0(e: &mut Engine, this: Ptr) {
    typed_call!(FAMILY, 0x006a_68d0, member_8_ctor(e, this));
}

// Typed from 006a68d0
/// Runs `0045cec0` on the member at `this + 8` (`thiscall`, plain `RET`).
pub fn member_8_ctor(e: &mut Engine, this: Ptr) {
    e.call(MEMBER_8_CTOR, &args![this.addr().wrapping_add(8)]);
}

// Typed from 006a68f0
/// Placement-news `count` 0x10-byte elements at `storage + index*0x10` and constructs each with
/// `00414430(element, 0, 0, 0, 0)` where the placement new answered.
pub fn construct_zeroed_fours(e: &mut Engine, _unused: Ptr, storage: u32, count: u32) {
    for index in 0..count {
        let memory = e
            .call(
                PLACEMENT_NEW,
                &args![0x10, (index << 4).wrapping_add(storage)],
            )
            .u32();
        if memory != 0 {
            e.call(
                FOUR_FLOATS_CTOR,
                &args![memory, 0.0f32, 0.0f32, 0.0f32, 0.0f32],
            );
        }
    }
}

// Typed from 006e1280
/// Placement-news `count` one-byte elements at `elements + index` (`cdecl`, plain `RET`).
pub fn placement_new_ones(e: &mut Engine, _this: Ptr, elements: u32, count: u32) {
    for index in 0..count {
        e.call(PLACEMENT_NEW, &args![1, elements.wrapping_add(index)]);
    }
}

// Typed from 006e12c0
/// The array's grow (`thiscall(this, capacity, count)`): allocates through the vtable's slot 1
/// when the buffer is null, reallocates through slot 3 when `count` equals the capacity, else
/// allocates, moves the `count` elements (`006d07d0`) and frees the old buffer (`006a8500`).
pub fn array_grow(e: &mut Engine, this: Ptr<SimpleArray>, capacity: u32, count: u32) {
    let base = this.addr();
    if e.get(this, SimpleArray::data) == 0 {
        let buffer = e.vcall(base, 4, &args![capacity]).u32();
        e.set(this, SimpleArray::data, buffer);
        e.set(this, SimpleArray::capacity, capacity);
    } else if count == e.get(this, SimpleArray::capacity) {
        let old = e.get(this, SimpleArray::data);
        let buffer = e.vcall(base, 0xc, &args![old, capacity]).u32();
        e.set(this, SimpleArray::data, buffer);
    } else {
        let buffer = e.vcall(base, 4, &args![capacity]).u32();
        let old = e.get(this, SimpleArray::data);
        typed_call!(
            FAMILY,
            0x006d_07d0,
            super::arrays::move_07d0(e, this.cast(), buffer, old, count)
        );
        typed_call!(FAMILY, 0x006a_8500, free_data(e, this));
        e.set(this, SimpleArray::data, buffer);
    }
}

// Typed from 006e1370
/// The pathing LOS map's constructor (`thiscall(this, cx, cy, cz, radius) -> this`): the
/// ref-object base (`004968b0`), vtable `0106cf5c`, the map at +8 (`006e2080`, 0x25), the array at
/// +0x1c (`0042f800`), the center at +0x3c..+0x48 (the radius quieted), then +0x2c, +0x30, +0x34
/// and +0x18 cleared and the bytes at +0x38, +0x39 cleared, in that order.
pub fn los_map_new(
    e: &mut Engine,
    this: Ptr,
    center_x: u32,
    center_y: u32,
    center_z: u32,
    radius: f32,
) -> Ptr {
    let base = this.addr();
    e.call(REF_OBJECT_CTOR, &args![this]);
    e.mem.set_u32(base, LOS_MAP_VTABLE);
    e.call(MAP_CTOR, &args![base + 8, 0x25]);
    e.call(ARRAY_CTOR, &args![base + 0x1c]);
    e.mem.set_u32(base + 0x3c, center_x);
    e.mem.set_u32(base + 0x40, center_y);
    e.mem.set_u32(base + 0x44, center_z);
    e.mem.set_u32(base + 0x48, x87_quiet_bits(radius.to_bits()));
    e.mem.set_u32(base + 0x2c, 0);
    e.mem.set_u32(base + 0x30, 0);
    e.mem.set_u32(base + 0x34, 0);
    e.mem.set_u32(base + 0x18, 0);
    e.mem.set_u8(base + 0x38, 0);
    e.mem.set_u8(base + 0x39, 0);
    this
}

// Typed from 006e3f10
/// The deleting destructor thunk at `006e3f10`: `006e3a50(this - 0x10, flags)`.
pub fn delete_fwd_3a50(e: &mut Engine, this: Ptr, flags: u32) -> u32 {
    e.call(0x006e_3a50, &args![this.addr().wrapping_sub(0x10), flags])
        .u32()
}

// Typed from 006e3f20
/// The deleting destructor thunk at `006e3f20`: `006e3880(this - 0x10, flags)`.
pub fn delete_fwd_3880(e: &mut Engine, this: Ptr, flags: u32) -> u32 {
    e.call(0x006e_3880, &args![this.addr().wrapping_sub(0x10), flags])
        .u32()
}

// Typed from 006e3e70
/// Moves `count` 0x24-byte elements from `source` to `destination`: `memmove` per element, forward
/// when `destination < source`, backward when `source < destination`, nothing when equal or when
/// `count` is 0 (`cdecl`, plain `RET`).
pub fn move_elements_24(e: &mut Engine, _unused: Ptr, destination: u32, source: u32, count: u32) {
    if count == 0 {
        return;
    }
    if destination < source {
        for index in 0..count {
            let offset = index.wrapping_mul(0x24);
            e.call(
                MEMMOVE,
                &args![
                    destination.wrapping_add(offset),
                    source.wrapping_add(offset),
                    0x24,
                ],
            );
        }
    } else if source < destination {
        let mut index = count.wrapping_sub(1) as i32;
        while index >= 0 {
            let offset = (index as u32).wrapping_mul(0x24);
            e.call(
                MEMMOVE,
                &args![
                    destination.wrapping_add(offset),
                    source.wrapping_add(offset),
                    0x24,
                ],
            );
            index -= 1;
        }
    }
}

// Typed from 006f31f0
/// The array's push, returning the count before it (`thiscall(this) -> u32`): when full
/// (`00438b90`), allocates capacity 4 through the vtable's slot 1 when the capacity is 0, else
/// takes the next capacity (`009a3910`) and resizes (`009f6540`); then the count at +8 grows by
/// one and the old count is returned.
pub fn array_push(e: &mut Engine, this: Ptr<SimpleArray>) -> u32 {
    let array = this.addr();
    if e.call(IS_FULL, &args![this]).bool() {
        if e.get(this, SimpleArray::capacity) == 0 {
            let capacity = 4;
            let data = e.vcall(array, 4, &args![capacity]).u32();
            e.set(this, SimpleArray::data, data);
            e.set(this, SimpleArray::capacity, capacity);
        } else {
            let capacity = e.call(NEXT_CAPACITY, &args![this]).u32();
            let count = e.get(this, SimpleArray::size);
            e.call(RESIZE, &args![this, capacity, count]);
            e.set(this, SimpleArray::capacity, capacity);
        }
    }
    let count = e.get(this, SimpleArray::size).wrapping_add(1);
    e.set(this, SimpleArray::size, count);
    e.get(this, SimpleArray::size).wrapping_sub(1)
}

// Typed from 006f3280
/// Placement-news `count` 0x10-byte elements at `first + index*0x10` and constructs each with
/// `006240d0` where the placement new answered (`cdecl`, plain `RET`).
pub fn construct_elements_10(e: &mut Engine, _unused: Ptr, first: u32, count: u32) {
    for index in 0..count {
        let place = e
            .call(
                PLACEMENT_NEW,
                &args![0x10, (index << 4).wrapping_add(first)],
            )
            .u32();
        if place != 0 {
            e.call(0x0062_40d0, &args![place]);
        }
    }
}

// Typed from 006f3320
/// The array's sized init (`thiscall(this, reserve, size)`): data, size and capacity zeroed, then
/// `max(reserve, size)` reserved through the vtable's slot 1 when positive, then `size` elements
/// constructed (`006f3280`) and the size set.
pub fn array_init_sized(e: &mut Engine, this: Ptr<SimpleArray>, reserve: u32, size: u32) {
    let array = this.addr();
    e.set(this, SimpleArray::data, 0);
    e.set(this, SimpleArray::size, 0);
    e.set(this, SimpleArray::capacity, 0);
    let reserve = if size > reserve { size } else { reserve };
    if reserve > 0 {
        let data = e.vcall(array, 4, &args![reserve]).u32();
        e.set(this, SimpleArray::data, data);
        e.set(this, SimpleArray::capacity, reserve);
    }
    if size > 0 {
        let data = e.get(this, SimpleArray::data);
        typed_call!(
            FAMILY,
            0x006f_3280,
            construct_elements_10(e, this.cast(), data, size)
        );
        e.set(this, SimpleArray::size, size);
    }
}

// Typed from 006e3c90
/// Placement-news `count` 0x24-byte elements at `elements + index*0x24` and constructs each with
/// `00692710` where the placement new answered (`cdecl`, plain `RET`).
pub fn construct_elements_24(e: &mut Engine, _this: Ptr, elements: u32, count: u32) {
    for index in 0..count {
        let element = e
            .call(
                PLACEMENT_NEW,
                &args![0x24, index.wrapping_mul(0x24).wrapping_add(elements)],
            )
            .u32();
        if element != 0 {
            typed_call!(
                FAMILY,
                0x0069_2710,
                super::arrays::element_ctor_2710(e, Ptr::new(element))
            );
        }
    }
}

// Typed from 006e3d30
/// The array's grow (`thiscall(this, capacity, count)`): as `006e12c0`, but moving the `count`
/// elements with `006e3e70`.
pub fn array_grow_3d30(e: &mut Engine, this: Ptr<SimpleArray>, capacity: u32, count: u32) {
    let base = this.addr();
    if e.get(this, SimpleArray::data) == 0 {
        let buffer = e.vcall(base, 4, &args![capacity]).u32();
        e.set(this, SimpleArray::data, buffer);
        e.set(this, SimpleArray::capacity, capacity);
    } else if count == e.get(this, SimpleArray::capacity) {
        let old = e.get(this, SimpleArray::data);
        let buffer = e.vcall(base, 0xc, &args![old, capacity]).u32();
        e.set(this, SimpleArray::data, buffer);
    } else {
        let buffer = e.vcall(base, 4, &args![capacity]).u32();
        let old = e.get(this, SimpleArray::data);
        typed_call!(
            FAMILY,
            0x006e_3e70,
            move_elements_24(e, this.cast(), buffer, old, count)
        );
        typed_call!(FAMILY, 0x006a_8500, free_data(e, this));
        e.set(this, SimpleArray::data, buffer);
    }
}

// Typed from 00692870
/// A small (8-byte) element's constructor (`thiscall(this) -> this`): the word at +0 cleared, the
/// half word at +4 set to 0xffff.
pub fn small_element_new(e: &mut Engine, this: Ptr) -> Ptr {
    e.mem.set_u32(this.addr(), 0);
    e.mem.set_u16(this.addr().wrapping_add(4), 0xffff);
    this
}

// Typed from 006927d0
/// Placement-news `count` 8-byte elements at `elements + index*8` and constructs each
/// (`00692870`) where the placement new answered (`cdecl`, plain `RET`).
pub fn construct_small_elements(e: &mut Engine, _this: Ptr, elements: u32, count: u32) {
    for index in 0..count {
        let slot = elements.wrapping_add(index.wrapping_mul(8));
        let placed = e.call(PLACEMENT_NEW, &args![8, slot]).u32();
        if placed != 0 {
            typed_call!(FAMILY, 0x0069_2870, small_element_new(e, Ptr::new(placed)));
        }
    }
}

// Typed from 006928a0
/// Moves `count` 0x28-byte elements from `source` to `destination`: `memmove` per element, forward
/// when `destination < source`, backward when `source > destination`, nothing when equal or when
/// `count` is 0 (`cdecl`, plain `RET`).
pub fn move_elements_28(e: &mut Engine, _this: Ptr, destination: u32, source: u32, count: u32) {
    if count == 0 {
        return;
    }
    if destination < source {
        for index in 0..count {
            let offset = index.wrapping_mul(0x28);
            e.call(
                MEMMOVE,
                &args![
                    destination.wrapping_add(offset),
                    source.wrapping_add(offset),
                    0x28,
                ],
            );
        }
    } else if destination > source {
        let mut index = count.wrapping_sub(1) as i32;
        while index >= 0 {
            let offset = (index as u32).wrapping_mul(0x28);
            e.call(
                MEMMOVE,
                &args![
                    destination.wrapping_add(offset),
                    source.wrapping_add(offset),
                    0x28,
                ],
            );
            index -= 1;
        }
    }
}

// Typed from 00692940
/// The navmesh's deleting destructor thunk: `0068ed30(this - 0x1c, flags)`, its answer returned as
/// a pointer.
pub fn navmesh_delete_fwd(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    e.call(0x0068_ed30, &args![this.addr().wrapping_sub(0x1c), flags])
        .ptr()
}

// Typed from 006ac0b0
/// A 0x28-byte element's scalar deleting destructor (`thiscall(this, flags) -> this`):
/// `004ff7e0(this)`, then `00401030(this)` when bit 0 of `flags` is set.
pub fn element_28_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    e.call(ELEMENT_28_DESTRUCT, &args![this]);
    if flags & 1 != 0 {
        e.call(FREE, &args![this]);
    }
    this
}

// Typed from 006ac070
/// Destructs `count` 0x28-byte elements at `elements` (`006ac0b0` each, flags 0) (`cdecl`, plain
/// `RET`).
pub fn destruct_elements_28(e: &mut Engine, _this: Ptr, elements: u32, count: u32) {
    for index in 0..count {
        let slot = elements.wrapping_add(index.wrapping_mul(0x28));
        typed_call!(FAMILY, 0x006a_c0b0, element_28_delete(e, Ptr::new(slot), 0));
    }
}

// Typed from 006ac010
/// The array's clear, optionally freeing the buffer (`thiscall(this, free_buffer)`): destructs the
/// `size` elements (`006ac070`), then when `free_buffer` is set frees the buffer (`006a8500`) and
/// clears data and capacity; the size is cleared either way.
pub fn array_clear_sized(e: &mut Engine, this: Ptr<SimpleArray>, free_buffer: u8) {
    let buffer = e.get(this, SimpleArray::data);
    if buffer == 0 {
        return;
    }
    let size = e.get(this, SimpleArray::size);
    typed_call!(
        FAMILY,
        0x006a_c070,
        destruct_elements_28(e, this.cast(), buffer, size)
    );
    if free_buffer != 0 {
        typed_call!(FAMILY, 0x006a_8500, free_data(e, this));
        e.set(this, SimpleArray::data, 0);
        e.set(this, SimpleArray::capacity, 0);
    }
    e.set(this, SimpleArray::size, 0);
}

// Typed from 006ac0e0
/// The `NavMeshSearchSLPoint`'s constructor (`thiscall(this) -> this`): the search base
/// (`006a6a40`), vtable `0106b96c`, the location at +0x20a4 (`006dcbb0`), and the words at +0x20cc,
/// +0x20d8 and +0x20e4 constructed (`006815c0`).
pub fn sl_point_search_new(e: &mut Engine, this: Ptr) -> Ptr {
    e.call(SEARCH_BASE_CTOR, &args![this]);
    e.mem.set_u32(this.addr(), SL_POINT_SEARCH_VTABLE);
    typed_call!(
        FAMILY,
        0x006d_cbb0,
        location::new(e, this.byte_add(0x20a4).cast())
    );
    for offset in [0x20cc_u32, 0x20d8, 0x20e4] {
        typed_call!(
            leaf::FAMILY,
            0x0068_15c0,
            leaf::same_word(e, this.addr().wrapping_add(offset))
        );
    }
    this
}

// Typed from 006b05d0
/// A path smoother node's flag byte (`thiscall(node)`).
pub fn byte_at_40(e: &mut Engine, this: Ptr) -> u8 {
    e.get(this.cast::<SmootherNode>(), SmootherNode::flag)
}

// Typed from 006d4ca0
/// Whether two references name the same mesh and triangle (`thiscall(a, b)`).
pub fn edges_equal(e: &mut Engine, this: Ptr<MeshEdge>, other: Ptr<MeshEdge>) -> bool {
    e.get(this, MeshEdge::mesh) == e.get(other, MeshEdge::mesh)
        && e.get(this, MeshEdge::triangle) == e.get(other, MeshEdge::triangle)
}

// Typed from 006db4f0
/// Appends an edge (`thiscall(array, edge)`): the next slot (`00978bc0`), constructed
/// (`0069b9d0`), assigned (`006dbbb0`); the index.
pub fn append_edge(e: &mut Engine, this: Ptr<SimpleArray>, item: u32) -> u32 {
    let i = e.call(NEXT_EDGE_SLOT, &args![this]).u32();
    let slot = i
        .wrapping_mul(0xc)
        .wrapping_add(e.get(this, SimpleArray::data));
    e.call(CONSTRUCT_EDGES, &args![this, slot, 1u32]);
    let slot = i
        .wrapping_mul(0xc)
        .wrapping_add(e.get(this, SimpleArray::data));
    e.call(EDGE_ASSIGN, &args![slot, item]);
    i
}

// Typed from 006e78b0
/// Node `index` of a pathing solution (`thiscall(solution, index)`): `006e8f40` on its array at +8.
pub fn solution_node(e: &mut Engine, this: Ptr, index: u32) -> u32 {
    e.call(SOLUTION_NODE, &args![this.byte_add(8), index]).u32()
}

// Typed from 006ecba0
/// A tagged word's constructor (`thiscall(this, mode, value)`): the value, then `0044e010` with the
/// mode byte.
pub fn tagged_new(e: &mut Engine, this: Ptr, mode: u8, value: u32) -> Ptr {
    e.mem.set_u32(this.addr(), value);
    e.call(TAG_INIT, &args![this, u32::from(mode)]);
    this
}

/// These path-smoother arrays share an empty-array initializer and each installs its own vtable.
fn empty_smoother_array(e: &mut Engine, this: Ptr<SimpleArray>, vtable: u32) -> Ptr<SimpleArray> {
    e.set(this, SimpleArray::vtable, vtable);
    typed_call!(FAMILY, 0x006b_3eb0, init_vertices(e, this, 0, 0));
    this
}

// Typed from 006f30e0
pub fn smoother_path_edge_array(e: &mut Engine, this: Ptr<SimpleArray>) -> Ptr<SimpleArray> {
    empty_smoother_array(e, this, 0x0106_d800)
}

// Typed from 006f3110
pub fn smoother_unique_vertex_array(e: &mut Engine, this: Ptr<SimpleArray>) -> Ptr<SimpleArray> {
    empty_smoother_array(e, this, 0x0106_d828)
}

// Typed from 006f3140
pub fn smoother_bounds_edge_array(e: &mut Engine, this: Ptr<SimpleArray>) -> Ptr<SimpleArray> {
    empty_smoother_array(e, this, 0x0106_d850)
}

// Typed from 006f3170
pub fn smoother_array_should_shrink(e: &mut Engine, this: Ptr<SimpleArray>) -> bool {
    let capacity = e.get(this, SimpleArray::capacity);
    // The subtraction also wraps for capacities between 0x401 and 0x7ff.
    let limit = if capacity > 0x400 {
        capacity.wrapping_sub(0x800)
    } else {
        capacity >> 2
    };
    e.get(this, SimpleArray::size) <= limit
}
