//! The path smoother's POV search: the constructors, destructor bodies and buffer allocations of
//! its `BSSimpleArray`s, the reference-counted pointer holder's constructor and destructor, the
//! `AStarSearch`'s constructor, destructor and scalar deleting destructor, the element accessors
//! of its link, edge-vert and triangle arrays, the link and edge-vert copies, the start-node add,
//! the search loop, the path build, the node heap's allocation, the queue's push and pop, and the
//! link array's set-size and grow.

use super::{search, FAMILY};
use engine_core::ptr::Ptr;
use engine_core::x87::x87_quiet;
use engine_core::{args, typed_call, Engine};

/// The vtable of `BSSimpleArray<PathSmootherPOV*,1024>` (`0106ba1c`).
const POV_ARRAY_VTABLE: u32 = 0x0106_ba1c;
/// The vtable of `BSSimpleArray<PathSmootherPOVNode,1024>` (`0106ba30`).
const NODE_ARRAY_VTABLE: u32 = 0x0106_ba30;
/// The vtable of `BSSimpleArray<PathSmootherPOVLink,1024>` (`0106ba44`).
const LINK_ARRAY_VTABLE: u32 = 0x0106_ba44;

/// Callees.
const ARRAY_CLEAR: u32 = 0x0084_54f0;
const ALLOCATE: u32 = 0x0040_1000;
const LINK_ARRAY_INIT: u32 = 0x006a_2130;
const INTERLOCKED_INCREMENT: u32 = 0x0040_f6e0;
const INTERLOCKED_DECREMENT: u32 = 0x0040_1970;

/// A reference count, at `+0x10` of the held object.
const COUNT: u32 = 0x10;

// Typed from 006b3570
/// The `BSSimpleArray<PathSmootherPOV*,1024>` constructor (by the vtable it sets): its vtable
/// `0106ba1c`, then `006b3eb0(this, 0, 0)`. Answers `this`.
pub fn pov_array_ctor(e: &mut Engine, this: Ptr) -> Ptr {
    e.mem.set_u32(this.addr(), POV_ARRAY_VTABLE);
    typed_call!(
        FAMILY,
        0x006b_3eb0,
        search::init_vertices(e, this.cast(), 0, 0)
    );
    this
}

// Typed from 006b35a0
/// The `BSSimpleArray<PathSmootherPOV*,1024>` destructor body (by the vtable it sets): its
/// vtable `0106ba1c`, then the array's release (`008454f0(this, 1)`).
pub fn pov_array_dtor(e: &mut Engine, this: Ptr) {
    e.mem.set_u32(this.addr(), POV_ARRAY_VTABLE);
    e.call(ARRAY_CLEAR, &args![this, 1u32]);
}

// Typed from 006b35c0
/// The `BSSimpleArray<PathSmootherPOVNode,1024>` constructor (by the vtable it sets): its
/// vtable `0106ba30`, then `006b3f40(this, 0, 0)`. Answers `this`.
pub fn node_array_ctor(e: &mut Engine, this: Ptr) -> Ptr {
    e.mem.set_u32(this.addr(), NODE_ARRAY_VTABLE);
    typed_call!(
        FAMILY,
        0x006b_3f40,
        search::init_nodes(e, this.cast(), 0, 0)
    );
    this
}

// Typed from 006b35f0
/// The `BSSimpleArray<PathSmootherPOVNode,1024>` destructor body: its vtable `0106ba30`, then
/// the release (`008454f0(this, 1)`).
pub fn node_array_dtor(e: &mut Engine, this: Ptr) {
    e.mem.set_u32(this.addr(), NODE_ARRAY_VTABLE);
    e.call(ARRAY_CLEAR, &args![this, 1u32]);
}

// Typed from 006b3610
/// The `BSSimpleArray<PathSmootherPOVLink,1024>` constructor (by the vtable it sets): its
/// vtable `0106ba44`, then `006a2130(this, 0, 0)`. Answers `this`.
pub fn link_array_ctor(e: &mut Engine, this: Ptr) -> Ptr {
    e.mem.set_u32(this.addr(), LINK_ARRAY_VTABLE);
    e.call(LINK_ARRAY_INIT, &args![this, 0u32, 0u32]);
    this
}

// Typed from 006b3640
/// The `BSSimpleArray<PathSmootherPOVLink,1024>` destructor body: its vtable `0106ba44`, then
/// the release (`008454f0(this, 1)`).
pub fn link_array_dtor(e: &mut Engine, this: Ptr) {
    e.mem.set_u32(this.addr(), LINK_ARRAY_VTABLE);
    e.call(ARRAY_CLEAR, &args![this, 1u32]);
}

// Typed from 006b36b0
/// The link array's buffer allocation: `00401000(count << 6)` (0x40-byte links).
pub fn link_buffer_allocate(e: &mut Engine, _this: Ptr, count: u32) -> u32 {
    e.call(ALLOCATE, &args![count << 6]).u32()
}

// Typed from 006b3780
/// The `PathEdgeVert` array's buffer allocation: `00401000(count << 5)` (0x20-byte elements).
pub fn edge_vert_buffer_allocate(e: &mut Engine, _this: Ptr, count: u32) -> u32 {
    e.call(ALLOCATE, &args![count << 5]).u32()
}

// Typed from 006b37b0
/// A holder of a reference-counted pointer: stores `object` at `+0` and, when it is not null,
/// increments its count at `+0x10` (`0040f6e0`). Answers `this`.
pub fn holder_new(e: &mut Engine, this: Ptr, object: u32) -> Ptr {
    e.mem.set_u32(this.addr(), object);
    if e.mem.u32(this.addr()) != 0 {
        let held = e.mem.u32(this.addr());
        e.call(INTERLOCKED_INCREMENT, &args![held + COUNT]);
    }
    this
}

// Typed from 006b37e0
/// That holder's destructor: when the pointer is not null, `00401970` on its count at `+0x10`.
pub fn holder_drop(e: &mut Engine, this: Ptr) {
    let held = e.mem.u32(this.addr());
    if held != 0 {
        let held = e.mem.u32(this.addr());
        e.call(INTERLOCKED_DECREMENT, &args![held + COUNT]);
    }
}

// ---- The A* search, its arrays and the path build ----

/// The vtable of `AStarSearch<PathSmootherPOVNode,PathSmootherPOVLink>` (`0106ba0c`).
const ASTAR_SEARCH_VTABLE: u32 = 0x0106_ba0c;
/// The vtable of `BSSimpleArray<AStarNode<PathSmootherPOVNode,PathSmootherPOVLink>*,1024>`
/// (`0106ba94`).
const ASTAR_NODE_ARRAY_VTABLE: u32 = 0x0106_ba94;
/// The vtable of `BSScrapArray<AStarNode<PathSmootherPOVNode,PathSmootherPOVLink>*,1024>`
/// (`0106ba80`).
const ASTAR_NODE_SCRAP_ARRAY_VTABLE: u32 = 0x0106_ba80;

/// Callees.
const DEALLOCATE: u32 = 0x0040_1030;
const TRIANGLE_AT: u32 = 0x006b_3160;
const LINK_AT: u32 = 0x006b_30e0;
const EDGE_VERT_AT: u32 = 0x006b_3120;
const ASTAR_DTOR: u32 = 0x006b_3270;
const FIND_OR_ADD: u32 = 0x006b_3420;
const LINK_COPY: u32 = 0x006b_3910;
const SEARCH_LOOP: u32 = 0x006b_3a30;
const BUILD_PATH: u32 = 0x006b_3cb0;
const HEAP_NEW_NODE: u32 = 0x006b_3d90;
const QUEUE_PUSH: u32 = 0x006b_3e10;
const SCRAP_ARRAY_CTOR: u32 = 0x006b_4220;
const NODE_ARRAY_DTOR: u32 = 0x006b_42a0;
const SCRAP_ARRAY_DTOR: u32 = 0x006b_42f0;
const QUEUE_POP: u32 = 0x006b_4350;
const NODE_CTOR: u32 = 0x006b_43f0;
const LINK_SET_SIZE: u32 = 0x006b_4450;
const LINK_GROW: u32 = 0x006b_4590;
const NODE_ARRAY_CTOR: u32 = 0x006b_4670;
const NODE_HEAP_INIT: u32 = 0x006a_1f70;
const NODE_MAP_CTOR: u32 = 0x006b_3de0;
const QUEUE_CTOR: u32 = 0x006b_9470;
const MAP_DTOR: u32 = 0x0048_3710;
const NODE_HEAP_DTOR: u32 = 0x0098_2610;
const QUEUE_REMOVE: u32 = 0x006a_1fb0;
const BUCKET_INDEX: u32 = 0x0099_6840;
const NODE_HEAP_ALLOC: u32 = 0x006a_1f90;
const PARENT_LINK_CTOR: u32 = 0x006b_1d80;
const ARRAY_INIT: u32 = 0x006b_3eb0;
const CONSTRUCT_EDGE_VERTS: u32 = 0x006b_40f0;
const IS_FULL: u32 = 0x0043_8b90;
const GROWN_SIZE: u32 = 0x009a_3910;
const LINK_PREPARE: u32 = 0x006a_2630;
const DROP_ELEMENTS: u32 = 0x0072_ba80;
const MOVE_LINKS: u32 = 0x004a_9b50;
const RELEASE_BUFFER: u32 = 0x006a_8500;
const SET_SIZE_NODES: u32 = 0x006a_8890;
const NODE_DATA_SLOT: u32 = 0x006a_1440;
const LINK_PART_COPY: u32 = 0x0069_85f0;
const LOCATION_COPY: u32 = 0x006c_f900;
const EDGE_VERT_ARRAY_DTOR_BODY: u32 = 0x006b_3710;
const NAVMESH_ARRAY_DTOR_BODY: u32 = 0x006b_3830;
const TASKLET_MANAGER: u32 = 0x00b0_0a00;
const THREAD_VALUE: u32 = 0x0040_fc90;
const SLEEP: u32 = 0x0040_fca0;
const MEMORY_MANAGER: u32 = 0x0040_1020;
const THREAD_SCRAP_HEAP: u32 = 0x00aa_42e0;
const ARRAY_SIZE: u32 = 0x0044_ddc0;
const ARRAY_WORD_AT: u32 = 0x0087_7a30;
const NODE_VALUE: u32 = 0x006b_9130;
const QUEUE_VALUE: u32 = 0x006b_9710;
const QUEUE_BUCKET: u32 = 0x006f_4790;

/// `AStarSearch`'s node heap (+0x04), node map (+0x14) and search queue (+0x1ff4).
const NODE_HEAP: u32 = 0x04;
const NODE_MAP: u32 = 0x14;
const SEARCH_QUEUE: u32 = 0x1ff4;
/// `AStarSearch`'s `BestNodeSoFar` (+0x2048), `pLastSearchedNode` (+0x204c),
/// `pStartAStarNode` (+0x2050) and `bIsRunningInTasklet` (+0x2054).
const BEST_NODE_SO_FAR: u32 = 0x2048;
const LAST_SEARCHED_NODE: u32 = 0x204c;
const START_NODE: u32 = 0x2050;
const IN_TASKLET: u32 = 0x2054;

/// `AStarNode<PathSmootherPOVNode,PathSmootherPOVLink>` (Xbox PDB), 0x68 bytes: `fCost` (+0),
/// `fHeuristic` (+4), `NodeData` (+8, 12 bytes), `ParentLink` (+0x14, 0x40 bytes),
/// `pParentAStarNode` (+0x54), `ppPrevNode` (+0x58), `pNextNode` (+0x5c), `iKey` (+0x60) and
/// `pNextNodeInBucket` (+0x64).
const NODE_COST: u32 = 0x00;
const NODE_HEURISTIC: u32 = 0x04;
const NODE_PARENT: u32 = 0x54;
const NODE_PREV_SLOT: u32 = 0x58;
const NODE_NEXT: u32 = 0x5c;
const NODE_KEY: u32 = 0x60;
const NODE_NEXT_IN_BUCKET: u32 = 0x64;

/// Copies three words (a point) with `MOV`s.
fn copy3(e: &mut Engine, dst: u32, src: u32) {
    for k in 0..3 {
        let w = e.mem.u32(src + 4 * k);
        e.mem.set_u32(dst + 4 * k, w);
    }
}

/// The scalar deleting destructors' tail: frees `this` (`00401030`) when bit 0 of `flags` is set.
fn free_if_flagged(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    if flags & 1 != 0 {
        e.call(DEALLOCATE, &args![this]);
    }
    this
}

/// The array initialiser shape `006b3eb0`, `006b3f40` and `006b4190` share: buffer, size and
/// reserved size 0; the reserved size is the larger of `reserved_hint` and `size` (unsigned); when
/// nonzero the buffer comes from virtual slot +4 and +0xc is set; when `size` is nonzero
/// `prepare(buffer)` runs on the buffer and +8 is set.
fn init_array(
    e: &mut Engine,
    this: Ptr,
    reserved_hint: u32,
    size: u32,
    fill_buffer: impl FnOnce(&mut Engine, u32),
) {
    let p = this.addr();
    e.mem.set_u32(p + 4, 0);
    e.mem.set_u32(p + 8, 0);
    e.mem.set_u32(p + 0xc, 0);
    let mut reserved = reserved_hint;
    if size > reserved {
        reserved = size;
    }
    if reserved > 0 {
        let buffer = e.vcall(p, 4, &args![reserved]).u32();
        e.mem.set_u32(p + 4, buffer);
        e.mem.set_u32(p + 0xc, reserved);
    }
    if size > 0 {
        let buffer = e.mem.u32(p + 4);
        fill_buffer(e, buffer);
        e.mem.set_u32(p + 8, size);
    }
}

/// `006b3fd0` / `006b4060`: the index of a new last element. When the array is full (`00438b90`):
/// without a reserve the buffer comes from virtual slot +4 with 4 and the reserve is 4; otherwise
/// the new reserve from `009a3910` goes to `grow(capacity, size)` and to +0xc. Then the size grows
/// by one; returns the old size.
fn index_of_new(e: &mut Engine, this: Ptr, grow: u32) -> u32 {
    let p = this.addr();
    if e.call(IS_FULL, &args![this]).u8() != 0 {
        if e.mem.u32(p + 0xc) == 0 {
            let buffer = e.vcall(p, 4, &args![4u32]).u32();
            e.mem.set_u32(p + 4, buffer);
            e.mem.set_u32(p + 0xc, 4);
        } else {
            let capacity = e.call(GROWN_SIZE, &args![this]).u32();
            let size = e.mem.u32(p + 8);
            e.call(grow, &args![this, capacity, size]);
            e.mem.set_u32(p + 0xc, capacity);
        }
    }
    let size = e.mem.u32(p + 8).wrapping_add(1);
    e.mem.set_u32(p + 8, size);
    size.wrapping_sub(1)
}

// Typed from 006b30e0
/// The address of element `index` of a `BSSimpleArray` of 0x40-byte elements
/// (`PathSmootherPOVLink`): the buffer at +4 plus `index << 6`.
pub fn link_at(e: &mut Engine, this: Ptr, index: u32) -> Ptr {
    let buffer = e.mem.u32(this.addr() + 4);
    Ptr::new((index << 6).wrapping_add(buffer))
}

// Typed from 006b3100
/// The last element of that array (`006b30e0(size - 1)`).
pub fn link_last(e: &mut Engine, this: Ptr) -> Ptr {
    let last = e.mem.u32(this.addr() + 8).wrapping_sub(1);
    e.call(LINK_AT, &args![this, last]).ptr()
}

// Typed from 006b3120
/// The address of element `index` of a `BSSimpleArray` of 0x20-byte elements (`PathEdgeVert`):
/// the buffer at +4 plus `index << 5`.
pub fn edge_vert_at(e: &mut Engine, this: Ptr, index: u32) -> Ptr {
    let buffer = e.mem.u32(this.addr() + 4);
    Ptr::new((index << 5).wrapping_add(buffer))
}

// Typed from 006b3140
/// The last element of that array (`006b3120(size - 1)`).
pub fn edge_vert_last(e: &mut Engine, this: Ptr) -> Ptr {
    let last = e.mem.u32(this.addr() + 8).wrapping_sub(1);
    e.call(EDGE_VERT_AT, &args![this, last]).ptr()
}

// Typed from 006b3180
/// Element 0 of the `BSSimpleArray` of 0x14-byte elements (the corridor's triangles,
/// `006b3160(this, 0)`).
pub fn triangle_first(e: &mut Engine, this: Ptr) -> Ptr {
    e.call(TRIANGLE_AT, &args![this, 0u32]).ptr()
}

// Typed from 006b31a0
/// The last element of that array (`006b3160(size - 1)`).
pub fn triangle_last(e: &mut Engine, this: Ptr) -> Ptr {
    let last = e.mem.u32(this.addr() + 8).wrapping_sub(1);
    e.call(TRIANGLE_AT, &args![this, last]).ptr()
}

// Typed from 006b31c0
/// The `AStarSearch<PathSmootherPOVNode,PathSmootherPOVLink>` constructor: the vtable, the node
/// heap (`006a1f70`), the node map (`006b3de0`), the queue (`006b9470`); `BestNodeSoFar`,
/// `pLastSearchedNode`, `pStartAStarNode` null and `bIsRunningInTasklet` false. Returns `this`.
pub fn astar_ctor(e: &mut Engine, this: Ptr) -> Ptr {
    let p = this.addr();
    e.mem.set_u32(p, ASTAR_SEARCH_VTABLE);
    e.call(NODE_HEAP_INIT, &args![p + NODE_HEAP]);
    e.call(NODE_MAP_CTOR, &args![p + NODE_MAP]);
    e.call(QUEUE_CTOR, &args![p + SEARCH_QUEUE]);
    e.mem.set_u32(p + BEST_NODE_SO_FAR, 0);
    e.mem.set_u32(p + LAST_SEARCHED_NODE, 0);
    e.mem.set_u32(p + START_NODE, 0);
    e.mem.set_u8(p + IN_TASKLET, 0);
    this
}

// Typed from 006b3270
/// The `AStarSearch` destructor body: the vtable, then the queue and the node map (`00483710` on
/// each) and the node heap (`00982610`).
pub fn astar_dtor(e: &mut Engine, this: Ptr) {
    let p = this.addr();
    e.mem.set_u32(p, ASTAR_SEARCH_VTABLE);
    e.call(MAP_DTOR, &args![p + SEARCH_QUEUE]);
    e.call(MAP_DTOR, &args![p + NODE_MAP]);
    e.call(NODE_HEAP_DTOR, &args![p + NODE_HEAP]);
}

// Typed from 006b32f0
/// Adds the start node: `006b3420` with cost 0; a new node gets `estimate`, the 12-byte node data
/// at `data`, is queued (`006b3e10`) and becomes `pStartAStarNode`; returns the node (also an
/// existing one with a higher cost), null when an equal or cheaper one exists.
pub fn add_start_node(e: &mut Engine, this: Ptr, key: u32, data: Ptr, estimate: f32) -> u32 {
    let p = this.addr();
    e.with_stack(0xc, |e, frame| {
        let out = frame.addr() + 0xc - 0x4;
        match e.call(FIND_OR_ADD, &args![this, key, 0.0f32, out]).u32() {
            0 => {
                let node = e.mem.u32(out);
                e.mem.set_f32(node + NODE_HEURISTIC, x87_quiet(estimate));
                copy3(e, node + 8, data.addr());
                e.call(QUEUE_PUSH, &args![p + SEARCH_QUEUE, node]);
                e.mem.set_u32(p + START_NODE, node);
                node
            }
            1 => e.mem.u32(out),
            _ => 0,
        }
    })
}

// Typed from 006b3380
/// Runs the search. Stores whether this runs in a tasklet (`BSTaskletManager` instance
/// `00b00a00`, virtual slot +0xc on `0040fc90`'s value), searches (`006b3a30`) and builds the
/// path from the goal node it returns into `nodes` and `links` (`006b3cb0`); without one and with
/// `use_best`, from `BestNodeSoFar`. Returns whether the goal was reached.
pub fn run_search(e: &mut Engine, this: Ptr, nodes: Ptr, links: Ptr, use_best: u8) -> bool {
    let manager = e.call(TASKLET_MANAGER, &[]).u32();
    let value = e.call(THREAD_VALUE, &[]).u32();
    let in_tasklet = e.vcall(manager, 0xc, &args![value]).u8();
    e.mem.set_u8(this.addr() + IN_TASKLET, in_tasklet);
    let goal = e.call(SEARCH_LOOP, &args![this]).u32();
    let (found, node) = if goal != 0 {
        (true, goal)
    } else if use_best != 0 {
        (false, e.mem.u32(this.addr() + BEST_NODE_SO_FAR))
    } else {
        (false, 0)
    };
    if node != 0 {
        e.call(BUILD_PATH, &args![this, node, nodes, links]);
    }
    found
}

/// `006b3420`'s improve step: a node with the key and a higher cost is taken out of the queue
/// (`006a1fb0`), gets `cost` and is returned in `out` (1); an equal or lower one gives 2.
fn improve(e: &mut Engine, p: u32, out: Ptr, node: u32, cost: f32) -> u32 {
    if f64::from(cost) < f64::from(e.mem.f32(node + NODE_COST)) {
        e.mem.set_u32(out.addr(), node);
        e.call(QUEUE_REMOVE, &args![p + SEARCH_QUEUE, node]);
        e.mem.set_f32(node + NODE_COST, x87_quiet(cost));
        1
    } else {
        2
    }
}

// Typed from 006b3420
/// Looks `key` up in the node map's bucket (`00996840` gives the bucket index). A node with that
/// key and a higher cost is taken out of the queue (`006a1fb0`), gets `cost` and is returned in
/// `out` (1); one with an equal or lower cost, or an unordered one, gives 2; otherwise a new node
/// from the heap (`006b3d90`) with the key and cost is put at the bucket's head and returned in
/// `out` (0).
pub fn find_or_add_node(e: &mut Engine, this: Ptr, key: u32, cost: f32, out: Ptr) -> u32 {
    let p = this.addr();
    let index = e.call(BUCKET_INDEX, &args![p + NODE_MAP, key]).u32();
    let bucket = p + NODE_MAP + index.wrapping_mul(4);
    let head = e.mem.u32(bucket);
    if head != 0 {
        if e.mem.u32(head + NODE_KEY) == key {
            return improve(e, p, out, head, cost);
        }
        let mut node = e.mem.u32(head + NODE_NEXT_IN_BUCKET);
        while node != 0 {
            if e.mem.u32(node + NODE_KEY) == key {
                return improve(e, p, out, node, cost);
            }
            node = e.mem.u32(node + NODE_NEXT_IN_BUCKET);
        }
    }
    let node = e.call(HEAP_NEW_NODE, &args![p + NODE_HEAP]).u32();
    e.mem.set_u32(out.addr(), node);
    e.mem.set_u32(node + NODE_KEY, key);
    e.mem.set_f32(node + NODE_COST, x87_quiet(cost));
    let head = e.mem.u32(bucket);
    e.mem.set_u32(node + NODE_NEXT_IN_BUCKET, head);
    e.mem.set_u32(bucket, node);
    0
}

// Typed from 006b3850
/// `AStarSearch<PathSmootherPOVNode,PathSmootherPOVLink>::`scalar deleting destructor'` (Xbox
/// PDB): the destructor `006b3270`, then frees the object when bit 0 of `flags` is set; returns
/// `this`.
pub fn astar_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    e.call(ASTAR_DTOR, &args![this]);
    free_if_flagged(e, this, flags)
}

// Typed from 006b3910
/// The `PathSmootherPOVLink` copy: `006985f0` on the two 8-byte parts (+0, +8) and `006cf900` on
/// the two locations (+0x10, +0x28), each from the same part of `other`. Returns `this`.
pub fn link_copy(e: &mut Engine, this: Ptr, other: Ptr) -> Ptr {
    let (p, o) = (this.addr(), other.addr());
    e.call(LINK_PART_COPY, &args![p, o]);
    e.call(LINK_PART_COPY, &args![p + 8, o + 8]);
    e.call(LOCATION_COPY, &args![p + 0x10, o + 0x10]);
    e.call(LOCATION_COPY, &args![p + 0x28, o + 0x28]);
    this
}

// Typed from 006b3970
/// `BSSimpleArray<PathSmootherPOVSearch::PathEdgeVert,1024>::`scalar deleting destructor'` (Xbox
/// PDB): the destructor `006b3710`, then frees the object when bit 0 of `flags` is set; returns
/// `this`.
pub fn edge_vert_array_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    e.call(EDGE_VERT_ARRAY_DTOR_BODY, &args![this]);
    free_if_flagged(e, this, flags)
}

// Typed from 006b3a00
/// `BSSimpleArray<NavMesh*,1024>::`scalar deleting destructor'` (Xbox PDB): the destructor
/// `006b3830`, then frees the object when bit 0 of `flags` is set; returns `this`.
pub fn navmesh_array_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    e.call(NAVMESH_ARRAY_DTOR_BODY, &args![this]);
    free_if_flagged(e, this, flags)
}

// Typed from 006b3a30
/// The A* search loop. With a scrap array of node pointers on the stack (`006b4220`, destroyed
/// with `006b42f0` on every way out), it takes the best node from the queue (`006b4350`) into
/// `pLastSearchedNode` (none: returns null) and makes it `BestNodeSoFar`. Then, while there is a
/// node: when virtual slot +8 (`IsGoalNode`, Xbox PDB) says it is the goal, it becomes
/// `BestNodeSoFar` and is returned; otherwise the array is cleared (`008454f0(0)`), filled by
/// virtual slot +4 (`GetNodeConnections`) and each child is taken out of the queue (`006a1fb0`),
/// returns null when it is the node's own parent, else gets the node as parent, is queued
/// (`006b3e10`) and becomes `BestNodeSoFar` when its value (`006b9130`) is below the best one's
/// (NaN: not below). In a tasklet it sleeps (`0040fca0(0)`) every 50 nodes. When the queue runs
/// out, `pLastSearchedNode` gets back the last node searched and the result is null.
pub fn search_loop_entry(e: &mut Engine, this: Ptr) -> u32 {
    let queue = Ptr::new(this.addr() + SEARCH_QUEUE);
    e.with_stack(0x14, |e, scrap| {
        e.call(SCRAP_ARRAY_CTOR, &args![scrap]);
        let result = search_loop(e, this, queue, scrap);
        e.call(SCRAP_ARRAY_DTOR, &args![scrap]);
        result
    })
}

/// The body of `006b3a30` between the scrap array's constructor and destructor.
fn search_loop(e: &mut Engine, this: Ptr, queue: Ptr, scrap: Ptr) -> u32 {
    let p = this.addr();
    let mut last = e.mem.u32(p + LAST_SEARCHED_NODE);
    let first = e.call(QUEUE_POP, &args![queue]).u32();
    e.mem.set_u32(p + LAST_SEARCHED_NODE, first);
    if first == 0 {
        return 0;
    }
    e.mem.set_u32(p + BEST_NODE_SO_FAR, first);
    let mut steps = 0u32;
    loop {
        let node = e.mem.u32(p + LAST_SEARCHED_NODE);
        if node == 0 {
            break;
        }
        if e.vcall(p, 8, &args![node]).u8() != 0 {
            e.mem.set_u32(p + BEST_NODE_SO_FAR, node);
            return node;
        }
        e.call(ARRAY_CLEAR, &args![scrap, 0u32]);
        e.vcall(p, 4, &args![node, scrap]);
        let mut index = 0u32;
        while index < e.call(ARRAY_SIZE, &args![scrap.addr()]).u32() {
            let slot = e.call(ARRAY_WORD_AT, &args![scrap, index]).u32();
            let child = e.mem.u32(slot);
            e.call(QUEUE_REMOVE, &args![queue, child]);
            let node = e.mem.u32(p + LAST_SEARCHED_NODE);
            let parent = e.mem.u32(node + NODE_PARENT);
            if parent == child {
                return 0;
            }
            e.mem.set_u32(child + NODE_PARENT, node);
            e.call(QUEUE_PUSH, &args![queue, child]);
            let child_value = e.call(NODE_VALUE, &args![child]).f64();
            let best = e.mem.u32(p + BEST_NODE_SO_FAR);
            let best_value = e.call(NODE_VALUE, &args![best]).f64();
            if child_value < best_value {
                e.mem.set_u32(p + BEST_NODE_SO_FAR, child);
            }
            index += 1;
        }
        if e.mem.u8(p + IN_TASKLET) != 0 {
            steps += 1;
            if steps == 0x32 {
                steps = 0;
                e.call(SLEEP, &args![0u32]);
            }
        }
        last = e.mem.u32(p + LAST_SEARCHED_NODE);
        let next = e.call(QUEUE_POP, &args![queue]).u32();
        e.mem.set_u32(p + LAST_SEARCHED_NODE, next);
    }
    e.mem.set_u32(p + LAST_SEARCHED_NODE, last);
    0
}

// Typed from 006b3cb0
/// Builds the path ending at `node`: counts the nodes up the parent chain, sizes `nodes` to that
/// count (`006a8890(count, 1)`) and `links` to one less (`006b4450(count - 1, 1)`), then walks
/// the chain again from the last index down: each node's 12-byte `NodeData` is copied into `nodes`
/// (`006a1440`) and, above index 0, its `ParentLink` into `links[index - 1]` (`006b3910`). False
/// for a null `node`, true otherwise.
pub fn build_path(e: &mut Engine, _this: Ptr, node: Ptr, nodes: Ptr, links: Ptr) -> bool {
    if node.addr() == 0 {
        return false;
    }
    let mut count = 0u32;
    let mut at = node;
    while at.addr() != 0 {
        count = count.wrapping_add(1);
        at = Ptr::new(e.mem.u32(at.addr() + NODE_PARENT));
    }
    e.call(SET_SIZE_NODES, &args![nodes, count, 1u32]);
    e.call(LINK_SET_SIZE, &args![links, count.wrapping_sub(1), 1u32]);
    let mut at = node;
    let mut index = count.wrapping_sub(1);
    while at.addr() != 0 {
        let data = at.addr() + 8;
        let slot = e.call(NODE_DATA_SLOT, &args![nodes, index]).u32();
        copy3(e, slot, data);
        if (index as i32) > 0 {
            let link = e.call(LINK_AT, &args![links, index.wrapping_sub(1)]).u32();
            e.call(LINK_COPY, &args![link, at.addr() + 0x14]);
        }
        at = Ptr::new(e.mem.u32(at.addr() + NODE_PARENT));
        index = index.wrapping_sub(1);
    }
    true
}

// Typed from 006b3d90
/// A new A* node from the node heap: 0x68 bytes from `006a1f90(0x68, heap)` (cdecl) and, when not
/// null, the node constructor `006b43f0`; null otherwise.
pub fn heap_new_node(e: &mut Engine, this: Ptr) -> u32 {
    let block = e.call(NODE_HEAP_ALLOC, &args![0x68u32, this]).u32();
    if block != 0 {
        e.call(NODE_CTOR, &args![block]).u32()
    } else {
        0
    }
}

// Typed from 006b3e10
/// Queues `node` in the `AStarQueue` (Xbox PDB): the bucket index comes from `006f4790(node)`; the
/// node goes before the first node of the bucket's list whose value (`006b9710`) is not below its
/// own (NaN included), linked through `pNextNode` / `ppPrevNode`.
#[allow(clippy::neg_cmp_op_on_partial_ord)] // NaN-aware as the exe: an unordered comparison takes its branch.
pub fn queue_push(e: &mut Engine, this: Ptr, node: Ptr) {
    let index = e.call(QUEUE_BUCKET, &args![this, node]).u32();
    let mut slot = this
        .addr()
        .wrapping_add(index.wrapping_mul(4))
        .wrapping_add(4);
    loop {
        let current = e.mem.u32(slot);
        if current == 0 {
            break;
        }
        let current_value = e.call(QUEUE_VALUE, &args![current]).f64();
        let node_value = e.call(QUEUE_VALUE, &args![node]).f64();
        // FCOMP; TEST AH,0x41: on only while the node's value is above.
        if !(current_value < node_value) {
            break;
        }
        slot = current + NODE_NEXT;
    }
    let current = e.mem.u32(slot);
    if current != 0 {
        e.mem
            .set_u32(current + NODE_PREV_SLOT, node.addr() + NODE_NEXT);
    }
    e.mem.set_u32(node.addr() + NODE_NEXT, current);
    e.mem.set_u32(node.addr() + NODE_PREV_SLOT, slot);
    e.mem.set_u32(slot, node.addr());
}

// Typed from 006b3fd0
/// The link array's new-element index (see [`index_of_new`]; grows with `006b4590`).
pub fn link_index_of_new(e: &mut Engine, this: Ptr) -> u32 {
    index_of_new(e, this, LINK_GROW)
}

// Typed from 006b4190
/// The `PathEdgeVert` array initialiser: the `006b3eb0` shape, with `006b40f0(buffer, size)`
/// constructing the elements.
pub fn edge_vert_init(e: &mut Engine, this: Ptr, reserved_hint: u32, size: u32) {
    init_array(e, this, reserved_hint, size, |e, buffer| {
        e.call(CONSTRUCT_EDGE_VERTS, &args![this, buffer, size]);
    });
}

// Typed from 006b4220
/// The `BSScrapArray<AStarNode<PathSmootherPOVNode,PathSmootherPOVLink>*,1024>` constructor: the
/// base constructor `006b4670`, the class's vtable, the thread's scrap heap
/// (`MemoryManager::GetThreadScrapHeap` `00aa42e0` on `00401020`'s manager) in `pScrapHeap`
/// (+0x10, Xbox PDB), then `006b3eb0(0, 0)`. Returns `this`.
pub fn scrap_array_ctor(e: &mut Engine, this: Ptr) -> Ptr {
    e.call(NODE_ARRAY_CTOR, &args![this]);
    e.mem.set_u32(this.addr(), ASTAR_NODE_SCRAP_ARRAY_VTABLE);
    let manager = e.call(MEMORY_MANAGER, &[]).u32();
    let heap = e.call(THREAD_SCRAP_HEAP, &args![manager]).u32();
    e.mem.set_u32(this.addr() + 0x10, heap);
    e.call(ARRAY_INIT, &args![this, 0u32, 0u32]);
    this
}

// Typed from 006b42a0
/// The `BSSimpleArray<AStarNode<PathSmootherPOVNode,PathSmootherPOVLink>*,1024>` destructor body
/// (vtable, `008454f0(1)`).
pub fn astar_node_array_dtor(e: &mut Engine, this: Ptr) {
    e.mem.set_u32(this.addr(), ASTAR_NODE_ARRAY_VTABLE);
    e.call(ARRAY_CLEAR, &args![this, 1u32]);
}

// Typed from 006b42c0
/// `BSSimpleArray<AStarNode<PathSmootherPOVNode,PathSmootherPOVLink>*,1024>::`scalar deleting
/// destructor'` (Xbox PDB): the destructor `006b42a0`, then frees the object when bit 0 of `flags`
/// is set; returns `this`.
pub fn node_array_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    e.call(NODE_ARRAY_DTOR, &args![this]);
    free_if_flagged(e, this, flags)
}

// Typed from 006b42f0
/// The `BSScrapArray` destructor body: its vtable, `008454f0(1)`, then the base destructor
/// `006b42a0`.
pub fn scrap_array_dtor(e: &mut Engine, this: Ptr) {
    e.mem.set_u32(this.addr(), ASTAR_NODE_SCRAP_ARRAY_VTABLE);
    e.call(ARRAY_CLEAR, &args![this, 1u32]);
    e.call(NODE_ARRAY_DTOR, &args![this]);
}

// Typed from 006b4350
/// Takes the head node of the first non-empty bucket of the `AStarQueue` (20 buckets from +4) out
/// of the queue: its next node (with `ppPrevNode` set to the bucket) becomes the head, and the
/// node's `ppPrevNode` / `pNextNode` are cleared. Null when every bucket is empty.
pub fn queue_pop(e: &mut Engine, this: Ptr) -> u32 {
    for index in 0..0x14u32 {
        let slot = this.addr() + 4 + index * 4;
        let head = e.mem.u32(slot);
        if head == 0 {
            continue;
        }
        let next = e.mem.u32(head + NODE_NEXT);
        if next != 0 {
            e.mem.set_u32(next + NODE_PREV_SLOT, slot);
            e.mem.set_u32(slot, next);
        } else {
            e.mem.set_u32(slot, 0);
        }
        e.mem.set_u32(head + NODE_PREV_SLOT, 0);
        e.mem.set_u32(head + NODE_NEXT, 0);
        return head;
    }
    0
}

// Typed from 006b43f0
/// The `AStarNode<PathSmootherPOVNode,PathSmootherPOVLink>` constructor: costs 0.0, the parent
/// link constructed (`006b1d80`), parent, queue links, key and bucket link 0 (`NodeData` is left
/// as it is). Returns `this`.
pub fn node_ctor(e: &mut Engine, this: Ptr) -> Ptr {
    let p = this.addr();
    e.mem.set_f32(p + NODE_COST, 0.0);
    e.mem.set_f32(p + NODE_HEURISTIC, 0.0);
    e.call(PARENT_LINK_CTOR, &args![p + 0x14]);
    e.mem.set_u32(p + NODE_PARENT, 0);
    e.mem.set_u32(p + NODE_PREV_SLOT, 0);
    e.mem.set_u32(p + NODE_NEXT, 0);
    e.mem.set_u32(p + NODE_KEY, 0);
    e.mem.set_u32(p + NODE_NEXT_IN_BUCKET, 0);
    this
}

// Typed from 006b4450
/// `SetSize` shape of the link array (0x40-byte elements). 0: `008454f0(shrink)`. Above the
/// reserve: the buffer from virtual slot +4 (no reserve yet) or `006b4590(count, size)`, the
/// reserve becomes `count`, the new elements are prepared (`006a2630`). Below the size: the
/// dropped elements go through `0072ba80`, and with `shrink` and `count` at most a quarter of the
/// reserve, `006b4590(count, count)` makes `count` the reserve. Otherwise the new elements are
/// prepared (`006a2630`). The size becomes `count`.
pub fn link_set_size(e: &mut Engine, this: Ptr, count: u32, shrink: u8) {
    let p = this.addr();
    let link_slot = |e: &mut Engine, index: u32| (index << 6).wrapping_add(e.mem.u32(p + 4));
    if count == 0 {
        e.call(ARRAY_CLEAR, &args![this, u32::from(shrink)]);
        return;
    }
    if count > e.mem.u32(p + 0xc) {
        if e.mem.u32(p + 0xc) == 0 {
            let buffer = e.vcall(p, 4, &args![count]).u32();
            e.mem.set_u32(p + 4, buffer);
        } else {
            let size = e.mem.u32(p + 8);
            e.call(LINK_GROW, &args![this, count, size]);
        }
        e.mem.set_u32(p + 0xc, count);
        let size = e.mem.u32(p + 8);
        let first = link_slot(e, size);
        e.call(LINK_PREPARE, &args![this, first, count.wrapping_sub(size)]);
    } else if count < e.mem.u32(p + 8) {
        let size = e.mem.u32(p + 8);
        let first = link_slot(e, count);
        e.call(DROP_ELEMENTS, &args![this, first, size.wrapping_sub(count)]);
        e.mem.set_u32(p + 8, count);
        if shrink != 0 && count <= e.mem.u32(p + 0xc) >> 2 {
            e.call(LINK_GROW, &args![this, count, count]);
            e.mem.set_u32(p + 0xc, count);
        }
        return;
    } else {
        let size = e.mem.u32(p + 8);
        let first = link_slot(e, size);
        e.call(LINK_PREPARE, &args![this, first, count.wrapping_sub(size)]);
    }
    e.mem.set_u32(p + 8, count);
}

// Typed from 006b4590
/// The link array's buffer change to `capacity` elements. Without a buffer: virtual slot +4
/// (`_Allocate`, Xbox PDB) and the reserve becomes `capacity`. When `size` equals the reserve:
/// virtual slot +0xc (`_Reallocate`) with the buffer and `capacity`. Otherwise a new buffer from
/// slot +4, the `size` elements moved into it (`004a9b50(new, old, size)`), the old buffer
/// released (`006a8500`), and the new one stored. The reserve is set by the callers in the last two
/// cases.
pub fn link_grow(e: &mut Engine, this: Ptr, capacity: u32, size: u32) {
    let p = this.addr();
    let buffer = e.mem.u32(p + 4);
    if buffer == 0 {
        let buffer = e.vcall(p, 4, &args![capacity]).u32();
        e.mem.set_u32(p + 4, buffer);
        e.mem.set_u32(p + 0xc, capacity);
    } else if size == e.mem.u32(p + 0xc) {
        let buffer = e.vcall(p, 0xc, &args![buffer, capacity]).u32();
        e.mem.set_u32(p + 4, buffer);
    } else {
        let fresh = e.vcall(p, 4, &args![capacity]).u32();
        let old = e.mem.u32(p + 4);
        e.call(MOVE_LINKS, &args![this, fresh, old, size]);
        e.call(RELEASE_BUFFER, &args![this]);
        e.mem.set_u32(p + 4, fresh);
    }
}

// Typed from 006b4640
/// `BSScrapArray<AStarNode<PathSmootherPOVNode,PathSmootherPOVLink>*,1024>::`scalar deleting
/// destructor'` (Xbox PDB): the destructor `006b42f0`, then frees the object when bit 0 of `flags`
/// is set; returns `this`.
pub fn scrap_array_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    e.call(SCRAP_ARRAY_DTOR, &args![this]);
    free_if_flagged(e, this, flags)
}

// Typed from 006b4670
/// The `BSSimpleArray<AStarNode<PathSmootherPOVNode,PathSmootherPOVLink>*,1024>` constructor
/// (vtable, `006b3eb0(0, 0)`). Returns `this`.
pub fn astar_node_array_ctor(e: &mut Engine, this: Ptr) -> Ptr {
    e.mem.set_u32(this.addr(), ASTAR_NODE_ARRAY_VTABLE);
    e.call(ARRAY_INIT, &args![this, 0u32, 0u32]);
    this
}
