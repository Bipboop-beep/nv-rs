//! The path-finding arrays' small helpers: the element constructors and deleting destructors, the
//! placement-`new` construct loops and the element moves of the `BSSimpleArray` buffers, and the
//! concrete arrays' constructors, sized initialisers, grows and next-slot pushes.

use super::layout::SimpleArray;
use super::search::{
    array_grow, construct_small_elements, free_data, init_array, init_nodes, next_of,
    small_element_new,
};
use super::{pov, FAMILY};
use crate::extra_data;
use engine_core::ptr::Ptr;
use engine_core::typed::leaf;
use engine_core::{args, typed_call, Engine};

/// `006e6da0` (`cdecl`: size, place): placement `new`, answers the place.
const PLACEMENT_NEW: u32 = 0x006e_6da0;
/// `memmove` (`00ec7230`, cdecl: destination, source, size).
const MEMMOVE: u32 = 0x00ec_7230;
/// `00438b90` (`ECX` = array): a byte; nonzero makes room.
const IS_FULL: u32 = 0x0043_8b90;
/// `009a3910` (`ECX` = array): the capacity to grow to.
const GROWN_CAPACITY: u32 = 0x009a_3910;
/// `005efa80` (`ECX` = array; capacity, count; `RET 8`): the grow of `006925b0`.
const GROW_5EFA80: u32 = 0x005e_fa80;
/// `00633c90` (`thiscall`): the member constructor of `006c8b30`.
const MEMBER_CTOR: u32 = 0x0063_3c90;
/// `006c8d00` (`thiscall`; element, flags): the 0x10-byte element's destructor body.
const ELEMENT_DESTRUCT_6C8D00: u32 = 0x006c_8d00;
/// `006dc440` (`thiscall`, `RET 8`): run with 0, 0 by `006d04e0`.
const ARRAY_RESET: u32 = 0x006d_c440;
/// `0069b940` (`thiscall`, `RET 8`): the empty initialisation of `006d0420`.
const ARRAY_B_INIT: u32 = 0x0069_b940;
/// `operator delete` (`00401030`, cdecl).
const OPERATOR_DELETE: u32 = 0x0040_1030;
/// The array vtable of `006d03a0` (`0106c9b8`), of `006d0420` (`0106b1cc`), and the
/// `BSSimpleArray<FastNavMeshTriHandle,1024>` destructor body's (`0106c9e0`).
const ARRAY_A_VTABLE: u32 = 0x0106_c9b8;
const ARRAY_B_VTABLE: u32 = 0x0106_b1cc;
const FAST_TRI_ARRAY_VTABLE: u32 = 0x0106_c9e0;
/// An array vtable's allocate slot.
const SLOT_ALLOCATE: u32 = 0x4;

/// Moves `count` elements of `stride` bytes from `source` to `destination`, one `memmove` each:
/// first to last when the destination is below the source, last to first (a signed index, so
/// nothing for a count above 0x8000_0000) when it is above, nothing when they are the same.
fn move_elements(e: &mut Engine, destination: u32, source: u32, count: u32, stride: u32) {
    if count == 0 {
        return;
    }
    if destination < source {
        let mut index = 0u32;
        while index < count {
            let offset = index.wrapping_mul(stride);
            e.call(
                MEMMOVE,
                &args![
                    destination.wrapping_add(offset),
                    source.wrapping_add(offset),
                    stride
                ],
            );
            index += 1;
        }
    } else if source < destination {
        let mut index = count.wrapping_sub(1) as i32;
        while index >= 0 {
            let offset = (index as u32).wrapping_mul(stride);
            e.call(
                MEMMOVE,
                &args![
                    destination.wrapping_add(offset),
                    source.wrapping_add(offset),
                    stride
                ],
            );
            index = index.wrapping_sub(1);
        }
    }
}

// Typed from 006c8b30
/// A 0x10-byte element's constructor (`thiscall(this) -> this`): `00633c90(this, 0)`, then
/// `0042fb00(this + 0xc)`.
pub fn element_ctor_8b30(e: &mut Engine, this: Ptr) -> Ptr {
    e.call(MEMBER_CTOR, &args![this, 0u32]);
    typed_call!(
        extra_data::FAMILY,
        0x0042_fb00,
        extra_data::arrays::navmesh_ptr_null(e, this.addr().wrapping_add(0xc))
    );
    this
}

// Typed from 006c8a90
/// Constructs `count` 0x10-byte elements from `elements` on: placement `new` at each slot and,
/// when it gives an address back, the element constructor `006c8b30` (`thiscall`, `RET 8`).
pub fn construct_8a90(e: &mut Engine, _this: Ptr, elements: u32, count: u32) {
    for index in 0..count {
        let slot = index.wrapping_shl(4).wrapping_add(elements);
        let placed = e.call(PLACEMENT_NEW, &args![0x10, slot]).u32();
        if placed != 0 {
            typed_call!(FAMILY, 0x006c_8b30, element_ctor_8b30(e, Ptr::new(placed)));
        }
    }
}

// Typed from 006c8b90
/// Destroys `count` 0x10-byte elements from `elements` on, each through the element destructor
/// `006c8d00` with flags 0 (`thiscall`, `RET 8`).
pub fn destruct_8b90(e: &mut Engine, _this: Ptr, elements: u32, count: u32) {
    for index in 0..count {
        let slot = index.wrapping_shl(4).wrapping_add(elements);
        e.call(ELEMENT_DESTRUCT_6C8D00, &args![slot, 0u32]);
    }
}

// Typed from 006c8bd0
/// Moves `count` 0x10-byte elements from `source` to `destination` in the safe direction
/// (`thiscall`, `RET 0xc`).
pub fn move_8bd0(e: &mut Engine, _this: Ptr, destination: u32, source: u32, count: u32) {
    move_elements(e, destination, source, count, 0x10);
}

// Typed from 006d03a0
/// An array constructor: the vtable `0106c9b8` and the empty initialisation `006b3f40(this, 0, 0)`
/// (`thiscall(this) -> this`).
pub fn array_a_new(e: &mut Engine, this: Ptr<SimpleArray>) -> Ptr<SimpleArray> {
    e.set(this, SimpleArray::vtable, ARRAY_A_VTABLE);
    typed_call!(FAMILY, 0x006b_3f40, init_nodes(e, this, 0, 0));
    this
}

// Typed from 006d0420
/// An array constructor: the vtable `0106b1cc` and the empty initialisation `0069b940(this, 0, 0)`
/// (`thiscall(this) -> this`).
pub fn array_b_new(e: &mut Engine, this: Ptr<SimpleArray>) -> Ptr<SimpleArray> {
    e.set(this, SimpleArray::vtable, ARRAY_B_VTABLE);
    e.call(ARRAY_B_INIT, &args![this, 0u32, 0u32]);
    this
}

// Typed from 006d0450
/// Takes the next slot of the array (`thiscall(array) -> u32`): when the array must grow
/// (`00438b90`), a first buffer of 4 from the allocate slot when it has no capacity, otherwise
/// the grown capacity (`009a3910`) through `006e12c0` with the size; then the size (+8) goes up by
/// one and the old size is the answer.
pub fn next_slot_0450(e: &mut Engine, this: Ptr<SimpleArray>) -> u32 {
    if e.call(IS_FULL, &args![this]).bool() {
        if e.get(this, SimpleArray::capacity) == 0 {
            let n = 4u32;
            let buffer = e.vcall(this.addr(), SLOT_ALLOCATE, &args![n]).u32();
            e.set(this, SimpleArray::data, buffer);
            e.set(this, SimpleArray::capacity, n);
        } else {
            let n = e.call(GROWN_CAPACITY, &args![this]).u32();
            let count = e.get(this, SimpleArray::size);
            typed_call!(FAMILY, 0x006e_12c0, array_grow(e, this, n, count));
            e.set(this, SimpleArray::capacity, n);
        }
    }
    let size = e.get(this, SimpleArray::size).wrapping_add(1);
    e.set(this, SimpleArray::size, size);
    e.get(this, SimpleArray::size).wrapping_sub(1)
}

// Typed from 006d0510
/// An element's scalar deleting destructor (`thiscall(this, flags) -> this`): the destructor body
/// `006e22d0`, then `00401030` when bit 0 of `flags` is set.
pub fn element_delete_0510(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    typed_call!(FAMILY, 0x006e_22d0, super::requests::destruct_22d0(e, this));
    if flags & 1 != 0 {
        e.call(OPERATOR_DELETE, &args![this]);
    }
    this
}

// Typed from 006d04e0
/// The `BSSimpleArray<FastNavMeshTriHandle,1024>` destructor body (`thiscall(this) -> this`): the
/// class's vtable `0106c9e0`, then `006dc440(this, 0, 0)`.
pub fn array_dtor_04e0(e: &mut Engine, this: Ptr<SimpleArray>) -> Ptr<SimpleArray> {
    e.set(this, SimpleArray::vtable, FAST_TRI_ARRAY_VTABLE);
    e.call(ARRAY_RESET, &args![this, 0u32, 0u32]);
    this
}

// Typed from 006d0540
/// Moves `count` 0x30-byte elements from `source` to `destination` in the safe direction
/// (`thiscall`, `RET 0xc`).
pub fn move_0540(e: &mut Engine, _this: Ptr, destination: u32, source: u32, count: u32) {
    move_elements(e, destination, source, count, 0x30);
}

// Typed from 006d05e0
/// Constructs `count` 0x18-byte elements at `first` (`thiscall`, `RET 8`): each through placement
/// `new` (`006e6da0` with 0x18) and, when that gives memory, `006a0480`.
pub fn construct_05e0(e: &mut Engine, _this: Ptr, first: u32, count: u32) {
    for index in 0..count {
        let place = e
            .call(
                PLACEMENT_NEW,
                &args![0x18, index.wrapping_mul(0x18).wrapping_add(first)],
            )
            .u32();
        if place != 0 {
            typed_call!(FAMILY, 0x006a_0480, pov::vertex_new(e, Ptr::new(place)));
        }
    }
}

// Typed from 006d0680
/// Gives the array of 0x18-byte elements (buffer `+4`, capacity `+0xc`) a buffer of `capacity`
/// (`thiscall(this, capacity, count)`): without a buffer, the allocate slot with the capacity,
/// which is also stored; when `count` equals the capacity, slot 0xc with the old buffer and the
/// capacity; else a new buffer from the allocate slot, the `count` elements moved (`006d0730`),
/// `006a8500` on the array and the new buffer kept.
pub fn grow_0680(e: &mut Engine, this: Ptr<SimpleArray>, capacity: u32, count: u32) {
    let base = this.addr();
    if e.get(this, SimpleArray::data) == 0 {
        let buffer = e.vcall(base, SLOT_ALLOCATE, &args![capacity]).u32();
        e.set(this, SimpleArray::data, buffer);
        e.set(this, SimpleArray::capacity, capacity);
    } else if count == e.get(this, SimpleArray::capacity) {
        let old = e.get(this, SimpleArray::data);
        let buffer = e.vcall(base, 0xc, &args![old, capacity]).u32();
        e.set(this, SimpleArray::data, buffer);
    } else {
        let buffer = e.vcall(base, SLOT_ALLOCATE, &args![capacity]).u32();
        let old = e.get(this, SimpleArray::data);
        typed_call!(
            FAMILY,
            0x006d_0730,
            move_0730(e, this.cast(), buffer, old, count)
        );
        typed_call!(FAMILY, 0x006a_8500, free_data(e, this));
        e.set(this, SimpleArray::data, buffer);
    }
}

// Typed from 006d0730
/// Moves `count` 0x18-byte elements from `source` to `destination` in the safe direction
/// (`thiscall`, `RET 0xc`).
pub fn move_0730(e: &mut Engine, _this: Ptr, destination: u32, source: u32, count: u32) {
    move_elements(e, destination, source, count, 0x18);
}

// Typed from 006d07d0
/// Moves `count` bytes from `source` to `destination` in the safe direction, one 1-byte `memmove`
/// each (`thiscall`, `RET 0xc`).
pub fn move_07d0(e: &mut Engine, _this: Ptr, destination: u32, source: u32, count: u32) {
    move_elements(e, destination, source, count, 1);
}

// Typed from 00692320
/// Constructs `count` 0xc-byte elements at `storage` (`thiscall`, `RET 8`): each through placement
/// `new` (`006e6da0` with 0xc) and, when that gives memory, `006923c0`.
pub fn construct_2320(e: &mut Engine, _unused: Ptr, storage: u32, count: u32) {
    let mut index = 0u32;
    while index < count {
        let memory = e
            .call(
                PLACEMENT_NEW,
                &args![0xc, index.wrapping_mul(0xc).wrapping_add(storage)],
            )
            .u32();
        if memory != 0 {
            typed_call!(FAMILY, 0x0069_23c0, element_ctor_23c0(e, Ptr::new(memory)));
        }
        index += 1;
    }
}

// Typed from 006923c0
/// Constructs a 0xc-byte element (`thiscall(this) -> this`): `00692870` on its +4, then the word
/// at +0 is -1.
pub fn element_ctor_23c0(e: &mut Engine, this: Ptr) -> Ptr {
    typed_call!(
        FAMILY,
        0x0069_2870,
        small_element_new(e, Ptr::new(this.addr().wrapping_add(4)))
    );
    e.mem.set_u32(this.addr(), 0xffff_ffff);
    this
}

// Typed from 006923f0
/// Initialises the array (`thiscall(this, capacity, count)`; `RET 8`): storage for the larger of
/// the two, then `count` 0xc-byte elements constructed by `00692320`.
pub fn init_23f0(e: &mut Engine, this: Ptr<SimpleArray>, capacity: u32, count: u32) {
    init_array(e, this, capacity, count, |e, data, count| {
        typed_call!(
            FAMILY,
            0x0069_2320,
            construct_2320(e, this.cast(), data, count)
        );
    });
}

// Typed from 00692480
/// Moves `count` 8-byte elements from `source` to `destination` in the safe direction
/// (`thiscall`, `RET 0xc`).
pub fn move_2480(e: &mut Engine, _this: Ptr, destination: u32, source: u32, count: u32) {
    move_elements(e, destination, source, count, 8);
}

// Typed from 00692520
/// Initialises the array (`thiscall(this, capacity, count)`; `RET 8`): storage for the larger of
/// the two, then `006927d0` with the storage and the count.
pub fn init_2520(e: &mut Engine, this: Ptr<SimpleArray>, capacity: u32, count: u32) {
    init_array(e, this, capacity, count, |e, data, count| {
        typed_call!(
            FAMILY,
            0x0069_27d0,
            construct_small_elements(e, this.cast(), data, count)
        );
    });
}

// Typed from 006925b0
/// Makes room for one more element and returns its index (the old count): when `00438b90` reports
/// true, an empty array gets storage for 4 (the allocate slot) and capacity 4, any other grows to
/// `009a3910`'s capacity (`005efa80` with the capacity and the count); then the count (+8) goes up
/// by one (`thiscall(array) -> u32`).
pub fn push_25b0(e: &mut Engine, this: Ptr<SimpleArray>) -> u32 {
    next_of(e, this, GROW_5EFA80)
}

// Typed from 00692710
/// Runs `006815c0` on `this` and on `this + 0xc` (`thiscall(this) -> this`).
pub fn element_ctor_2710(e: &mut Engine, this: Ptr) -> Ptr {
    typed_call!(leaf::FAMILY, 0x0068_15c0, leaf::same_word(e, this));
    typed_call!(
        leaf::FAMILY,
        0x0068_15c0,
        leaf::same_word(e, this.addr().wrapping_add(0xc))
    );
    this
}

// Typed from 00692640
/// Constructs `count` 0x28-byte elements at `storage` (`thiscall`, `RET 8`): each through placement
/// `new` (`006e6da0` with 0x28) and, when that gives memory, `006926e0`.
pub fn construct_2640(e: &mut Engine, _unused: Ptr, storage: u32, count: u32) {
    let mut index = 0u32;
    while index < count {
        let memory = e
            .call(
                PLACEMENT_NEW,
                &args![0x28, index.wrapping_mul(0x28).wrapping_add(storage)],
            )
            .u32();
        if memory != 0 {
            typed_call!(FAMILY, 0x0069_26e0, element_ctor_26e0(e, Ptr::new(memory)));
        }
        index += 1;
    }
}

// Typed from 006926e0
/// Constructs a 0x28-byte element (`thiscall(this) -> this`): `00692710` on it, then the 16-bit
/// word at +0x24 is 0xFFFF.
pub fn element_ctor_26e0(e: &mut Engine, this: Ptr) -> Ptr {
    typed_call!(FAMILY, 0x0069_2710, element_ctor_2710(e, this));
    e.mem.set_u16(this.addr().wrapping_add(0x24), 0xffff);
    this
}

/// The 0x54-byte element constructor of `006dbe40` (`006d3200`).
const ELEMENT_CTOR_6D3200: u32 = 0x006d_3200;
/// The 0x54-byte element destructor of `006dbee0` (`006dc4d0`).
const ELEMENT_DESTRUCT_6DC4D0: u32 = 0x006d_c4d0;

// Typed from 006dbde0
/// Destroys the elements of the 0x54-byte array ([`destruct_bde0`]) and sets its size to 0; with
/// `free_buffer` nonzero it also frees the buffer (`006a8500`) and clears the buffer pointer and
/// the capacity. An array without a buffer is left alone (`thiscall(this, free_buffer)`).
pub fn clear_54(e: &mut Engine, this: Ptr<SimpleArray>, free_buffer: u8) {
    let buffer = e.get(this, SimpleArray::data);
    if buffer == 0 {
        return;
    }
    let size = e.get(this, SimpleArray::size);
    typed_call!(
        FAMILY,
        0x006d_bee0,
        destruct_bde0(e, this.cast(), buffer, size)
    );
    if free_buffer != 0 {
        typed_call!(FAMILY, 0x006a_8500, free_data(e, this));
        e.set(this, SimpleArray::data, 0);
        e.set(this, SimpleArray::capacity, 0);
    }
    e.set(this, SimpleArray::size, 0);
}

// Typed from 006dbe40
/// Constructs `count` 0x54-byte elements in place from `elements` on: placement `new` at each slot
/// and, when it gives an address back, the element constructor `006d3200` (`thiscall`, `RET 8`).
pub fn construct_bde0(e: &mut Engine, _this: Ptr, elements: u32, count: u32) {
    for index in 0..count {
        let slot = index.wrapping_mul(0x54).wrapping_add(elements);
        let placed = e.call(PLACEMENT_NEW, &args![0x54, slot]).u32();
        if placed != 0 {
            e.call(ELEMENT_CTOR_6D3200, &args![placed]);
        }
    }
}

// Typed from 006dbee0
/// Destroys `count` 0x54-byte elements from `elements` on, each through the element destructor
/// `006dc4d0` with flags 0 (`thiscall`, `RET 8`).
pub fn destruct_bde0(e: &mut Engine, _this: Ptr, elements: u32, count: u32) {
    for index in 0..count {
        let slot = index.wrapping_mul(0x54).wrapping_add(elements);
        e.call(ELEMENT_DESTRUCT_6DC4D0, &args![slot, 0u32]);
    }
}

// Typed from 006dbf20
/// Moves `count` 0x54-byte elements from `source` to `destination` in the safe direction
/// (`thiscall`, `RET 0xc`).
pub fn move_bf20(e: &mut Engine, _this: Ptr, destination: u32, source: u32, count: u32) {
    move_elements(e, destination, source, count, 0x54);
}

// Typed from 006dbfc0
/// Makes room for `capacity` 0x54-byte elements: without a buffer, the allocate slot with the
/// capacity (also stored); with a buffer and `kept` equal to the capacity, slot 0xc with the old
/// buffer and the capacity; else a new buffer from the allocate slot, the `kept` elements moved
/// (`006dbf20`), `006a8500` on the array and the new buffer kept (`thiscall(this, capacity, kept)`).
pub fn grow_bfc0(e: &mut Engine, this: Ptr<SimpleArray>, capacity: u32, kept: u32) {
    let base = this.addr();
    if e.get(this, SimpleArray::data) == 0 {
        let buffer = e.vcall(base, SLOT_ALLOCATE, &args![capacity]).u32();
        e.set(this, SimpleArray::data, buffer);
        e.set(this, SimpleArray::capacity, capacity);
    } else if kept == e.get(this, SimpleArray::capacity) {
        let old = e.get(this, SimpleArray::data);
        let buffer = e.vcall(base, 0xc, &args![old, capacity]).u32();
        e.set(this, SimpleArray::data, buffer);
    } else {
        let buffer = e.vcall(base, SLOT_ALLOCATE, &args![capacity]).u32();
        let old = e.get(this, SimpleArray::data);
        typed_call!(
            FAMILY,
            0x006d_bf20,
            move_bf20(e, this.cast(), buffer, old, kept)
        );
        typed_call!(FAMILY, 0x006a_8500, free_data(e, this));
        e.set(this, SimpleArray::data, buffer);
    }
}

/// The obstacle vertex and edge array vtables (`0106c324`, `0106c34c`).
const OBSTACLE_VERTEX_ARRAY_VTABLE: u32 = 0x0106_c324;
const OBSTACLE_EDGE_ARRAY_VTABLE: u32 = 0x0106_c34c;

// Typed from 006bfe70
/// A `BSSimpleArray` initialisation (`thiscall(this, reserve, size)`): buffer, size and reserve
/// cleared; with a non-zero reserve (raised to `size` when that is larger) the buffer comes from
/// the allocate slot and the reserve is kept; with a non-zero size the elements are filled
/// (`006bfdd0`) and the size kept.
pub fn init_1c(e: &mut Engine, this: Ptr<SimpleArray>, reserve: u32, size: u32) {
    init_array(e, this, reserve, size, |e, data, size| {
        typed_call!(
            FAMILY,
            0x006b_fdd0,
            construct_1c(e, this.cast(), data, size)
        );
    });
}

// Typed from 006bff00
/// `BSSimpleArray<NavMeshObstacleVertex *, 1024>`'s destructor body (`thiscall(this) -> this`): the
/// class's vtable `0106c324`, then `006b3eb0(this, 0, 0)`.
pub fn obstacle_vertex_array_dtor(e: &mut Engine, this: Ptr<SimpleArray>) -> Ptr<SimpleArray> {
    e.set(this, SimpleArray::vtable, OBSTACLE_VERTEX_ARRAY_VTABLE);
    typed_call!(
        FAMILY,
        0x006b_3eb0,
        super::search::init_vertices(e, this, 0, 0)
    );
    this
}

// Typed from 006bff30
/// `BSSimpleArray<NavMeshObstacleEdge *, 1024>`'s destructor body (`thiscall(this) -> this`): the
/// class's vtable `0106c34c`, then `006b3eb0(this, 0, 0)`.
pub fn obstacle_edge_array_dtor(e: &mut Engine, this: Ptr<SimpleArray>) -> Ptr<SimpleArray> {
    e.set(this, SimpleArray::vtable, OBSTACLE_EDGE_ARRAY_VTABLE);
    typed_call!(
        FAMILY,
        0x006b_3eb0,
        super::search::init_vertices(e, this, 0, 0)
    );
    this
}

// Typed from 006bfd40
/// Makes room for one more 0x1c-byte element and returns its index (the old size)
/// (`thiscall(this) -> u32`): when `00438b90` reports true, an empty reserve gets a buffer of 4
/// (the allocate slot) and reserve 4, any other grows to `009a3910`'s capacity (`006bff60` with the
/// capacity and the size); then the size goes up by one and the old size is the answer.
pub fn push_bfd40(e: &mut Engine, this: Ptr<SimpleArray>) -> u32 {
    if e.call(IS_FULL, &args![this]).bool() {
        if e.get(this, SimpleArray::capacity) == 0 {
            let n = 4u32;
            let buffer = e.vcall(this.addr(), SLOT_ALLOCATE, &args![n]).u32();
            e.set(this, SimpleArray::data, buffer);
            e.set(this, SimpleArray::capacity, n);
        } else {
            let n = e.call(GROWN_CAPACITY, &args![this]).u32();
            let size = e.get(this, SimpleArray::size);
            typed_call!(FAMILY, 0x006b_ff60, grow_bff60(e, this, n, size));
            e.set(this, SimpleArray::capacity, n);
        }
    }
    let size = e.get(this, SimpleArray::size).wrapping_add(1);
    e.set(this, SimpleArray::size, size);
    e.get(this, SimpleArray::size).wrapping_sub(1)
}

// Typed from 006bfdd0
/// Constructs `count` 0x1c-byte elements at `buffer` (`thiscall`, `RET 8`): each through placement
/// `new` (`006e6da0` with 0x1c) and, when that gives memory, `006bc8b0`.
pub fn construct_1c(e: &mut Engine, _unused: Ptr, buffer: u32, count: u32) {
    let mut index = 0u32;
    while index < count {
        let memory = e
            .call(
                PLACEMENT_NEW,
                &args![0x1c, index.wrapping_mul(0x1c).wrapping_add(buffer)],
            )
            .u32();
        if memory != 0 {
            typed_call!(
                FAMILY,
                0x006b_c8b0,
                pov::queue_pair_new(e, Ptr::new(memory))
            );
        }
        index += 1;
    }
}

// Typed from 006bff60
/// Gives the `BSSimpleArray` a buffer of `capacity` elements (`thiscall(this, capacity, size)`):
/// without a buffer, the allocate slot with the capacity (also stored as the reserve); when
/// `size` equals the reserve, slot 0xc with the old buffer and the capacity; else a new buffer
/// from the allocate slot, the `size` elements moved (`006c0010`), `006a8500` on the array and the
/// new buffer kept.
pub fn grow_bff60(e: &mut Engine, this: Ptr<SimpleArray>, capacity: u32, size: u32) {
    let base = this.addr();
    if e.get(this, SimpleArray::data) == 0 {
        let buffer = e.vcall(base, SLOT_ALLOCATE, &args![capacity]).u32();
        e.set(this, SimpleArray::data, buffer);
        e.set(this, SimpleArray::capacity, capacity);
    } else if size == e.get(this, SimpleArray::capacity) {
        let old = e.get(this, SimpleArray::data);
        let buffer = e.vcall(base, 0xc, &args![old, capacity]).u32();
        e.set(this, SimpleArray::data, buffer);
    } else {
        let buffer = e.vcall(base, SLOT_ALLOCATE, &args![capacity]).u32();
        let old = e.get(this, SimpleArray::data);
        typed_call!(
            FAMILY,
            0x006c_0010,
            move_c0010(e, this.cast(), buffer, old, size)
        );
        typed_call!(FAMILY, 0x006a_8500, free_data(e, this));
        e.set(this, SimpleArray::data, buffer);
    }
}

// Typed from 006c0010
/// Moves `count` 0x1c-byte elements from `source` to `destination` in the safe direction
/// (`thiscall`, `RET 0xc`).
pub fn move_c0010(e: &mut Engine, _this: Ptr, destination: u32, source: u32, count: u32) {
    move_elements(e, destination, source, count, 0x1c);
}
