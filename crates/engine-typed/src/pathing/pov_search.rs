//! The POV search's small members: the edge-reference word getters, the wrapping-add key
//! helper, the 0x24-byte element address and its forwarder, the first-triangle step, the
//! scrap-heap init, the byte-count helper, and two `BSSimpleArray` destructor bodies. Then
//! batch 28b: the node-list unlink, the 8-byte word compares and the array find/append, the
//! nine scalar deleting destructors, the element constructors and construct loops, the
//! `BSSimpleArray` sized initialisers, buffer reserves and the 0x3C-byte element move, the
//! node/vert-handle/scrap array constructors and destructor body, and the A* search loop.

use super::layout::NavMeshTriangle;
use super::{navmesh, FAMILY};
use engine_core::ptr::Ptr;
use engine_core::typed::leaf;
use engine_core::{args, typed_call, Engine};

/// The vtable of `BSSimpleArray<AStarNode<NavMeshPOVSearchNode, NavMeshPOVSearchLink>,1024>`
/// (`0106b44c`).
const NODE_ARRAY_VTABLE: u32 = 0x0106_b44c;
/// The vtable of `BSSimpleArray<FastNavMeshVertHandle,1024>` (`0106b460`).
const VERT_HANDLE_ARRAY_VTABLE: u32 = 0x0106_b460;
/// The vtable of `BSScrapArray<AStarNode<...>*,1024>` (`0106b438`).
const SCRAP_ARRAY_VTABLE: u32 = 0x0106_b438;

/// Callees.
const ARRAY_RELEASE: u32 = 0x0084_54f0;
const SCRAP_INIT: u32 = 0x00aa_5410;
const BYTES: u32 = 0x0042_f5d0;
const ARRAY_RESERVE: u32 = 0x0084_5460;
const COMPARE: u32 = 0x006d_4ca0;
const FREE_BUFFER: u32 = 0x006a_8500;
const MOVE_2480: u32 = 0x0069_2480;
const MEMMOVE: u32 = 0x00ec_7230;
const PLACEMENT_NEW: u32 = 0x006e_6da0;
const LINK_CTOR: u32 = 0x006b_1d80;
const POV_ARRAY_CTOR: u32 = 0x006a_14b0;
const ARRAY_INIT_3EB0: u32 = 0x006b_3eb0;
const ARRAY_INIT_C440: u32 = 0x006d_c440;
const SCRAP_HOLDER: u32 = 0x0040_1020;
const SCRAP_HEAP: u32 = 0x00aa_42e0;
const OPERATOR_DELETE: u32 = 0x0040_1030;
const QUEUE_POP: u32 = 0x006b_4350;
const QUEUE_PUSH: u32 = 0x006b_3e10;
const NODE_COST: u32 = 0x006b_9130;
const YIELD: u32 = 0x0040_fca0;

/// The batch's own functions, called by address so the differential runs log them.
const CONSTRUCT_POV_ARRAYS: u32 = 0x006a_2000;
const CONSTRUCT_WORDS: u32 = 0x006a_23a0;
const CONSTRUCT_40S: u32 = 0x006a_2630;
const CONSTRUCT_HANDLE_ARRAYS: u32 = 0x006a_26d0;
const ELEMENT_FFFF: u32 = 0x006a_2440;
const HANDLE_ARRAY_CTOR: u32 = 0x006a_2880;
const MOVE_3C: u32 = 0x006a_2270;
const NODE_ARRAY_CTOR: u32 = 0x006a_2850;
const SCRAP_ARRAY_CTOR: u32 = 0x006a_2500;
const SCRAP_ARRAY_DTOR: u32 = 0x006a_25d0;
const UNLINK: u32 = 0x006a_1fb0;

/// A `BSSimpleArray`'s buffer (+4); a 0x24-byte element's stride.
const BUFFER: u32 = 4;
const SIZE: u32 = 8;
const CAPACITY: u32 = 0xc;
const ELEMENT_24: u32 = 0x24;

/// An array vtable's allocate and reallocate slots.
const SLOT_ALLOCATE: u32 = 0x4;
const SLOT_REALLOCATE: u32 = 0xc;

/// The A* search's members: the queue, the best node so far, the last searched node, the
/// tasklet flag, and a node's parent and list links.
const QUEUE: u32 = 0x1ff4;
const BEST_NODE: u32 = 0x2048;
const LAST_NODE: u32 = 0x204c;
const IN_TASKLET: u32 = 0x2054;
const PARENT: u32 = 0x54;
const LINK_BACK: u32 = 0x58;
const LINK_NEXT: u32 = 0x5c;

// Typed from 0069ef40
/// The low 14 bits of the 16-bit word at `this`.
pub fn low_14(e: &mut Engine, this: Ptr) -> u32 {
    u32::from(e.mem.u16(this.addr())) & 0x3fff
}

// Typed from 0069ef60
/// The top two bits of the 16-bit word at `this` (0 to 3).
pub fn top_2(e: &mut Engine, this: Ptr) -> u32 {
    (u32::from(e.mem.u16(this.addr())) & 0xc000) >> 0xe
}

// Typed from 0069f900
/// `a + b` (wrapping); `this` unread.
pub fn wrapping_add(_e: &mut Engine, _this: Ptr, a: u32, b: u32) -> u32 {
    a.wrapping_add(b)
}

// Typed from 006a1490
/// The address of element `index` of a `BSSimpleArray` of 0x24-byte elements (buffer at +4).
pub fn element_24(e: &mut Engine, this: Ptr, index: u32) -> u32 {
    index
        .wrapping_mul(ELEMENT_24)
        .wrapping_add(e.mem.u32(this.addr() + BUFFER))
}

// Typed from 006a1400
/// Forwards to `006a1490`.
pub fn element_24_forward(e: &mut Engine, this: Ptr, index: u32) -> u32 {
    let r: u32 = typed_call!(FAMILY, 0x006a_1490, element_24(e, this, index));
    r
}

// Typed from 006a1420
/// `00558dd0(this, 0)`, its result returned.
pub fn first_triangle(e: &mut Engine, this: Ptr) -> u32 {
    let t: Ptr<NavMeshTriangle> =
        typed_call!(FAMILY, 0x0055_8dd0, navmesh::triangle_at(e, this.cast(), 0));
    t.addr()
}

// Typed from 006a1f70
/// `00aa5410(this, 0xD000)`; answers `this`.
pub fn scrap_init(e: &mut Engine, this: Ptr) -> Ptr {
    e.call(SCRAP_INIT, &args![this, 0xd000u32]);
    this
}

// Typed from 006a28b0
/// `0042f5d0(first, count * 8)`; `this` unread.
pub fn byte_span(e: &mut Engine, _this: Ptr, first: u32, count: u32) -> u32 {
    e.call(BYTES, &args![first, count << 3]).u32()
}

// Typed from 006a2580
/// The node array's destructor body (by the vtable it sets): vtable `0106b44c`, then the release
/// (`008454f0(this, 1)`).
pub fn node_array_dtor(e: &mut Engine, this: Ptr) {
    e.mem.set_u32(this.addr(), NODE_ARRAY_VTABLE);
    e.call(ARRAY_RELEASE, &args![this, 1u32]);
}

// Typed from 006a2900
/// The vert-handle array's destructor body (by the vtable it sets): vtable `0106b460`, then the
/// release (`008454f0(this, 1)`).
pub fn vert_handle_array_dtor(e: &mut Engine, this: Ptr) {
    e.mem.set_u32(this.addr(), VERT_HANDLE_ARRAY_VTABLE);
    e.call(ARRAY_RELEASE, &args![this, 1u32]);
}

// ---- Batch 28b ----

// Typed from 006a1fb0
/// Unlinks `node` from its list: when its back link (+0x58) is set, the word at that address gets
/// the node's next (+0x5C); when the next is set, that node's back link gets this node's back;
/// then both are cleared. `this` unread.
pub fn unlink(e: &mut Engine, _this: Ptr, node: Ptr) {
    let base = node.addr();
    let back = e.mem.u32(base + LINK_BACK);
    if back != 0 {
        let next = e.mem.u32(base + LINK_NEXT);
        e.mem.set_u32(back, next);
    }
    let next = e.mem.u32(base + LINK_NEXT);
    if next != 0 {
        let back = e.mem.u32(base + LINK_BACK);
        e.mem.set_u32(next + LINK_BACK, back);
    }
    e.mem.set_u32(base + LINK_BACK, 0);
    e.mem.set_u32(base + LINK_NEXT, 0);
}

// Typed from 006a1b20
/// Whether the two words at `this` equal those at `other`.
pub fn words_equal(e: &mut Engine, this: Ptr, other: Ptr) -> bool {
    e.mem.u32(other.addr()) == e.mem.u32(this.addr())
        && e.mem.u32(other.addr() + 4) == e.mem.u32(this.addr() + 4)
}

// Typed from 006a1b00
/// `006a1b20(first, second)` (cdecl, two words).
pub fn words_equal_forward(e: &mut Engine, first: Ptr, second: Ptr) -> bool {
    e.call(0x006a_1b20, &args![first, second]).bool()
}

// Typed from 006a1b80
/// `006d4ca0(first, second)` (cdecl, two words), its EAX returned.
pub fn compare_words(e: &mut Engine, first: u32, second: u32) -> u32 {
    e.call(COMPARE, &args![first, second]).u32()
}

// Typed from 006a1aa0
/// The index of the first element from `start` of a `BSSimpleArray` of 8-byte elements for which
/// the cdecl `compare(element, key)` returns a non-zero byte (elements are only tested while the
/// buffer is set), or -1.
pub fn find_from(e: &mut Engine, this: Ptr, key: u32, start: u32, compare: u32) -> u32 {
    let base = this.addr();
    let mut index = start;
    while index < e.mem.u32(base + SIZE) {
        let buffer = e.mem.u32(base + BUFFER);
        if buffer != 0 {
            let element = buffer.wrapping_add(index.wrapping_mul(8));
            if e.call(compare, &args![element, key]).u8() != 0 {
                return index;
            }
        }
        index = index.wrapping_add(1);
    }
    0xffff_ffff
}

// Typed from 006a1a50
/// Appends the 8-byte value at `value` to a `BSSimpleArray` of 8-byte elements: reserves an index
/// (`00845460`), constructs the element (`006a23a0` with one) and copies both words. Returns the
/// index.
pub fn append_value(e: &mut Engine, this: Ptr, value: Ptr) -> u32 {
    let base = this.addr();
    let index = e.call(ARRAY_RESERVE, &args![this]).u32();
    let place = e.mem.u32(base + BUFFER).wrapping_add(index.wrapping_mul(8));
    e.call(CONSTRUCT_WORDS, &args![this, place, 1u32]);
    let low = e.mem.u32(value.addr());
    let high = e.mem.u32(value.addr() + 4);
    let element = e.mem.u32(base + BUFFER).wrapping_add(index.wrapping_mul(8));
    e.mem.set_u32(element, low);
    e.mem.set_u32(element + 4, high);
    index
}

/// A scalar deleting destructor's body: the destructor at `destroy` on `this` (by address, so a
/// native body runs), then `operator delete` when bit 0 of `flags` is set; returns `this`.
fn scalar_deleting(e: &mut Engine, this: Ptr, flags: u32, destroy: u32) -> Ptr {
    e.call(destroy, &args![this]);
    if flags & 1 != 0 {
        e.call(OPERATOR_DELETE, &args![this]);
    }
    this
}

// Typed from 006a1ba0
/// `BSSimpleArray<NavMeshPOV*,1024>::scalar deleting destructor`: `006a14e0`, then `operator
/// delete` when bit 0 of `flags` is set.
pub fn pov_array_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    scalar_deleting(e, this, flags, 0x006a_14e0)
}

// Typed from 006a1bd0
/// `AStarSearch<NavMeshPOVSearchNode,NavMeshPOVSearchLink>::scalar deleting destructor`:
/// `006a15b0`, then `operator delete` when bit 0 of `flags` is set.
pub fn search_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    scalar_deleting(e, this, flags, 0x006a_15b0)
}

// Typed from 006a1c00
/// `BSSimpleArray<BSSimpleArray<NavMeshPOV*,1024>,1024>::scalar deleting destructor`: `006a1700`,
/// then `operator delete` when bit 0 of `flags` is set.
pub fn pov_list_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    scalar_deleting(e, this, flags, 0x006a_1700)
}

// Typed from 006a1c30
/// `BSSimpleArray<NavMeshPOVSearchNode,1024>::scalar deleting destructor`: `006a1890`, then
/// `operator delete` when bit 0 of `flags` is set.
pub fn search_node_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    scalar_deleting(e, this, flags, 0x006a_1890)
}

// Typed from 006a1c60
/// `BSSimpleArray<NavMeshPOVSearchLink,1024>::scalar deleting destructor`: `006a18e0`, then
/// `operator delete` when bit 0 of `flags` is set.
pub fn search_link_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    scalar_deleting(e, this, flags, 0x006a_18e0)
}

// Typed from 006a1c90
/// `BSSimpleArray<BSSimpleArray<FastNavMeshVertHandle,1024>,1024>::scalar deleting destructor`:
/// `006a19e0`, then `operator delete` when bit 0 of `flags` is set.
pub fn handle_list_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    scalar_deleting(e, this, flags, 0x006a_19e0)
}

// Typed from 006a1cc0
/// `BSSimpleArray<RemoveIndex,1024>::scalar deleting destructor`: `006a1a30`, then `operator
/// delete` when bit 0 of `flags` is set.
pub fn remove_index_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    scalar_deleting(e, this, flags, 0x006a_1a30)
}

// Typed from 006a25a0
/// `BSSimpleArray<AStarNode<...>*,1024>::scalar deleting destructor`: `006a2580`, then `operator
/// delete` when bit 0 of `flags` is set.
pub fn node_array_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    scalar_deleting(e, this, flags, 0x006a_2580)
}

// Typed from 006a2820
/// `BSScrapArray<AStarNode<...>*,1024>::scalar deleting destructor`: `006a25d0`, then `operator
/// delete` when bit 0 of `flags` is set.
pub fn scrap_array_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    scalar_deleting(e, this, flags, SCRAP_ARRAY_DTOR)
}

// Typed from 006a28d0
/// `BSSimpleArray<FastNavMeshVertHandle,1024>::scalar deleting destructor`: `006a2900`, then
/// `operator delete` when bit 0 of `flags` is set.
pub fn vert_handle_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    scalar_deleting(e, this, flags, 0x006a_2900)
}

// Typed from 006a2440
/// A constructor setting both words of the 8-byte element to -1. Returns `this`.
pub fn element_ffff(e: &mut Engine, this: Ptr) -> Ptr {
    e.mem.set_u32(this.addr(), 0xffff_ffff);
    e.mem.set_u32(this.addr() + 4, 0xffff_ffff);
    this
}

/// The shared body of the element-constructing loops `006a2000`, `006a23a0` and `006a26d0`: for
/// each of `count` elements of `size` bytes from `first`, placement `new`
/// (`006e6da0(size, place)`) and, when that gives a place, the constructor at `construct` on it.
fn construct_elements(e: &mut Engine, first: u32, count: u32, size: u32, construct: u32) {
    let mut index = 0u32;
    while index < count {
        let place = index.wrapping_mul(size).wrapping_add(first);
        let element = e.call(PLACEMENT_NEW, &args![size, place]).u32();
        if element != 0 {
            e.call(construct, &args![element]);
        }
        index = index.wrapping_add(1);
    }
}

// Typed from 006a2000
/// Constructs `count` `BSSimpleArray<NavMeshPOV*,1024>` elements (0x10 bytes, `006a14b0`) from
/// `first`, each after placement `new`. `this` unread.
pub fn construct_pov_arrays(e: &mut Engine, _this: Ptr, first: u32, count: u32) {
    construct_elements(e, first, count, 0x10, POV_ARRAY_CTOR);
}

// Typed from 006a23a0
/// Constructs `count` 8-byte elements (`006a2440`) from `first`, each after placement `new`.
/// `this` unread.
pub fn construct_words(e: &mut Engine, _this: Ptr, first: u32, count: u32) {
    construct_elements(e, first, count, 8, ELEMENT_FFFF);
}

// Typed from 006a2630
/// Constructs `count` 0x40-byte elements from `first`: placement `new` (`006e6da0(0x40, place)`)
/// and, when that gives a place, `006b1d80` on it. `this` unread.
pub fn construct_40s(e: &mut Engine, _this: Ptr, first: u32, count: u32) {
    construct_elements(e, first, count, 0x40, LINK_CTOR);
}

// Typed from 006a26d0
/// Constructs `count` `BSSimpleArray<FastNavMeshVertHandle,1024>` elements (0x10 bytes,
/// `006a2880`) from `first`, each after placement `new`. `this` unread.
pub fn construct_handle_arrays(e: &mut Engine, _this: Ptr, first: u32, count: u32) {
    construct_elements(e, first, count, 0x10, HANDLE_ARRAY_CTOR);
}

/// The shared body of the `BSSimpleArray` initialisations `006a2130`, `006a20a0`, `006a2310` and
/// `006a2470`: clears buffer, size and capacity; the reserve is raised to `size` when smaller
/// (unsigned); a non-zero reserve allocates through vtable slot +4 and sets the capacity; a
/// non-zero size constructs the elements (at `construct`) and sets the size.
fn array_initialize(e: &mut Engine, this: Ptr, reserve: u32, size: u32, construct: u32) {
    let base = this.addr();
    e.mem.set_u32(base + BUFFER, 0);
    e.mem.set_u32(base + SIZE, 0);
    e.mem.set_u32(base + CAPACITY, 0);
    let mut reserve = reserve;
    if size > reserve {
        reserve = size;
    }
    if reserve > 0 {
        let buffer = e.vcall(base, SLOT_ALLOCATE, &args![reserve]).u32();
        e.mem.set_u32(base + BUFFER, buffer);
        e.mem.set_u32(base + CAPACITY, reserve);
    }
    if size > 0 {
        let buffer = e.mem.u32(base + BUFFER);
        e.call(construct, &args![this, buffer, size]);
        e.mem.set_u32(base + SIZE, size);
    }
}

// Typed from 006a2130
/// The initialisation of a `BSSimpleArray` of 0x40-byte elements (elements by `006a2630`).
pub fn init_40s(e: &mut Engine, this: Ptr, reserve: u32, size: u32) {
    array_initialize(e, this, reserve, size, CONSTRUCT_40S);
}

// Typed from 006a20a0
/// The initialisation of a `BSSimpleArray` of `BSSimpleArray<NavMeshPOV*,1024>` elements (elements
/// by `006a2000`).
pub fn init_pov_arrays(e: &mut Engine, this: Ptr, reserve: u32, size: u32) {
    array_initialize(e, this, reserve, size, CONSTRUCT_POV_ARRAYS);
}

// Typed from 006a2310
/// The initialisation of a `BSSimpleArray` of `BSSimpleArray<FastNavMeshVertHandle,1024>`
/// elements (elements by `006a26d0`).
pub fn init_handle_lists(e: &mut Engine, this: Ptr, reserve: u32, size: u32) {
    array_initialize(e, this, reserve, size, CONSTRUCT_HANDLE_ARRAYS);
}

// Typed from 006a2470
/// The initialisation of a `BSSimpleArray` of 8-byte elements (elements by `006a23a0`).
pub fn init_words(e: &mut Engine, this: Ptr, reserve: u32, size: u32) {
    array_initialize(e, this, reserve, size, CONSTRUCT_WORDS);
}

// Typed from 006a2270
/// Moves `count` 0x3C-byte elements from `source` to `destination` one `memmove` each: forwards
/// when the destination is below the source, backwards (a signed index from `count - 1` down to
/// 0) when above; nothing when equal or for a zero count. `this` unread.
pub fn move_3c(e: &mut Engine, _this: Ptr, destination: u32, source: u32, count: u32) {
    if count == 0 {
        return;
    }
    if destination < source {
        let mut index = 0u32;
        while index < count {
            let to = index.wrapping_mul(0x3c).wrapping_add(destination);
            let from = index.wrapping_mul(0x3c).wrapping_add(source);
            e.call(MEMMOVE, &args![to, from, 0x3cu32]);
            index = index.wrapping_add(1);
        }
    } else if destination > source {
        let mut index = count.wrapping_sub(1) as i32;
        while index >= 0 {
            let to = (index as u32).wrapping_mul(0x3c).wrapping_add(destination);
            let from = (index as u32).wrapping_mul(0x3c).wrapping_add(source);
            e.call(MEMMOVE, &args![to, from, 0x3cu32]);
            index = index.wrapping_sub(1);
        }
    }
}

/// The shared body of `006a21c0` and `006a2770` (a `BSSimpleArray`'s buffer change to `capacity`,
/// keeping `count` elements, the mover at `mover` moving them to a new buffer).
fn reserve(e: &mut Engine, this: Ptr, capacity: u32, count: u32, mover: u32) {
    let base = this.addr();
    if e.mem.u32(base + BUFFER) != 0 {
        if count == e.mem.u32(base + CAPACITY) {
            let old = e.mem.u32(base + BUFFER);
            let buffer = e.vcall(base, SLOT_REALLOCATE, &args![old, capacity]).u32();
            e.mem.set_u32(base + BUFFER, buffer);
        } else {
            let buffer = e.vcall(base, SLOT_ALLOCATE, &args![capacity]).u32();
            let old = e.mem.u32(base + BUFFER);
            e.call(mover, &args![this, buffer, old, count]);
            e.call(FREE_BUFFER, &args![this]);
            e.mem.set_u32(base + BUFFER, buffer);
        }
    } else {
        let buffer = e.vcall(base, SLOT_ALLOCATE, &args![capacity]).u32();
        e.mem.set_u32(base + BUFFER, buffer);
        e.mem.set_u32(base + CAPACITY, capacity);
    }
}

// Typed from 006a21c0
/// Changes the buffer of a `BSSimpleArray` of 0x3C-byte elements to `capacity` (the elements
/// moved by `006a2270`).
pub fn reserve_3c(e: &mut Engine, this: Ptr, capacity: u32, count: u32) {
    reserve(e, this, capacity, count, MOVE_3C);
}

// Typed from 006a2770
/// As `006a21c0`, with the elements moved by `00692480`.
pub fn reserve_moved(e: &mut Engine, this: Ptr, capacity: u32, count: u32) {
    reserve(e, this, capacity, count, MOVE_2480);
}

// Typed from 006a2850
/// The constructor of `BSSimpleArray<AStarNode<NavMeshPOVSearchNode,NavMeshPOVSearchLink>*,1024>`
/// (by the vtable it stores): the vtable, then `006b3eb0(this, 0, 0)`. Returns `this`.
pub fn node_array_ctor(e: &mut Engine, this: Ptr) -> Ptr {
    e.mem.set_u32(this.addr(), NODE_ARRAY_VTABLE);
    e.call(ARRAY_INIT_3EB0, &args![this, 0u32, 0u32]);
    this
}

// Typed from 006a2880
/// The constructor of `BSSimpleArray<FastNavMeshVertHandle,1024>` (by the vtable it stores): the
/// vtable, then `006dc440(this, 0, 0)`. Returns `this`.
pub fn vert_handle_array_ctor(e: &mut Engine, this: Ptr) -> Ptr {
    e.mem.set_u32(this.addr(), VERT_HANDLE_ARRAY_VTABLE);
    e.call(ARRAY_INIT_C440, &args![this, 0u32, 0u32]);
    this
}

// Typed from 006a2500
/// The constructor of the `BSScrapArray` of `AStarNode` pointers (by the vtable it stores): the
/// `BSSimpleArray` base (`006a2850`), its own vtable, the scrap heap at +0x10 (`00aa42e0` on the
/// holder `00401020` returns), then `006b3eb0(this, 0, 0)`. Returns `this`.
pub fn scrap_array_ctor(e: &mut Engine, this: Ptr) -> Ptr {
    e.call(NODE_ARRAY_CTOR, &args![this]);
    e.mem.set_u32(this.addr(), SCRAP_ARRAY_VTABLE);
    let holder = e.call(SCRAP_HOLDER, &args![]).u32();
    let heap = e.call(SCRAP_HEAP, &args![holder]).u32();
    e.mem.set_u32(this.addr() + 0x10, heap);
    e.call(ARRAY_INIT_3EB0, &args![this, 0u32, 0u32]);
    this
}

// Typed from 006a25d0
/// The destructor body of the `BSScrapArray` of `AStarNode` pointers (by the vtable it stores):
/// its vtable, `008454f0(this, 1)`, then the `BSSimpleArray` base destructor body (`006a2580`).
pub fn scrap_array_dtor(e: &mut Engine, this: Ptr) {
    e.mem.set_u32(this.addr(), SCRAP_ARRAY_VTABLE);
    e.call(ARRAY_RELEASE, &args![this, 1u32]);
    e.call(0x006a_2580, &args![this]);
}

// Typed from 006a1cf0
/// The A* search loop of `AStarSearch<NavMeshPOVSearchNode,NavMeshPOVSearchLink>`. Takes nodes
/// from the queue (`006b4350`) into `pLastSearchedNode` until it is empty; a goal node (vtable
/// slot +8) becomes `BestNodeSoFar` and is returned. For the others the connections (vtable
/// slot +4, into a local `BSScrapArray`, emptied by `008454f0(array, 0)` first) are unlinked
/// (`006a1fb0`), parented to the current node and queued (`006b3e10`); a connection that is the
/// current node's parent ends the search with 0, and one cheaper than `BestNodeSoFar`
/// (`006b9130`, strictly, ordered) becomes it. On a tasklet every 50th node runs `0040fca0(0)`.
/// An empty queue restores the last node and returns 0.
pub fn search_loop(e: &mut Engine, this: Ptr) -> u32 {
    let base = this.addr();
    let queue = base + QUEUE;
    e.with_stack(0x14, |e, array| {
        e.call(SCRAP_ARRAY_CTOR, &args![array]);
        let mut previous = e.mem.u32(base + LAST_NODE);
        let next = e.call(QUEUE_POP, &args![queue]).u32();
        e.mem.set_u32(base + LAST_NODE, next);
        if e.mem.u32(base + LAST_NODE) == 0 {
            e.call(SCRAP_ARRAY_DTOR, &args![array]);
            return 0;
        }
        let current = e.mem.u32(base + LAST_NODE);
        e.mem.set_u32(base + BEST_NODE, current);
        let mut ticks = 0u32;
        while e.mem.u32(base + LAST_NODE) != 0 {
            let current = e.mem.u32(base + LAST_NODE);
            if e.vcall(base, 8, &args![current]).u8() != 0 {
                let current = e.mem.u32(base + LAST_NODE);
                e.mem.set_u32(base + BEST_NODE, current);
                let found = e.mem.u32(base + LAST_NODE);
                e.call(SCRAP_ARRAY_DTOR, &args![array]);
                return found;
            }
            e.call(ARRAY_RELEASE, &args![array, 0u32]);
            let current = e.mem.u32(base + LAST_NODE);
            e.vcall(base, 4, &args![current, array]);
            let mut index = 0u32;
            while index < typed_call!(leaf::FAMILY, 0x0044_ddc0, leaf::word_at_8(e, array)) {
                let slot = typed_call!(
                    leaf::FAMILY,
                    0x0087_7a30,
                    leaf::array_element(e, array, index)
                );
                let node = e.mem.u32(slot);
                e.call(UNLINK, &args![queue, node]);
                let current = e.mem.u32(base + LAST_NODE);
                if e.mem.u32(current + PARENT) == node {
                    e.call(SCRAP_ARRAY_DTOR, &args![array]);
                    return 0;
                }
                let current = e.mem.u32(base + LAST_NODE);
                e.mem.set_u32(node + PARENT, current);
                e.call(QUEUE_PUSH, &args![queue, node]);
                let cost = e.call(NODE_COST, &args![node]).f64();
                let best = e.mem.u32(base + BEST_NODE);
                let best_cost = e.call(NODE_COST, &args![best]).f64();
                if best_cost > cost {
                    e.mem.set_u32(base + BEST_NODE, node);
                }
                index = index.wrapping_add(1);
            }
            if e.mem.u8(base + IN_TASKLET) != 0 {
                ticks = ticks.wrapping_add(1);
                if ticks == 0x32 {
                    ticks = 0;
                    e.call(YIELD, &args![0u32]);
                }
            }
            previous = e.mem.u32(base + LAST_NODE);
            let next = e.call(QUEUE_POP, &args![queue]).u32();
            e.mem.set_u32(base + LAST_NODE, next);
        }
        e.mem.set_u32(base + LAST_NODE, previous);
        e.call(SCRAP_ARRAY_DTOR, &args![array]);
        0
    })
}
