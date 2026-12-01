//! The `navmesh_loadsave` unit of `fallout shared/pathfinding`'s small members and template
//! instances: the mesh's altered
//! setter that copies the disabled flag into the navmesh info (`00694620`), the `u16` clamp
//! (`00694660`), the obstacle and point-of-view maps' `SetAt` and `GetNext` (`006946a0`,
//! `006947e0`, `00694c50`, `00694d30`), the five `BSSimpleArray::SetSize` instances of the
//! vertex, triangle, edge-extra-info, door-portal and obstacle arrays (`00694890`, `006949d0`,
//! `00694b10`, `006950f0`, `00695230`), the `BSSimpleArray<int>` constructor, destructor and
//! scalar deleting destructor (`00694de0`, `00694e10`, `006950a0`), and the six array copies
//! (`00694e30` to `00695040`).

use super::layout::{NavMesh, SimpleArray};
use super::{arrays, navmesh, pov, search, FAMILY};
use engine_core::ptr::Ptr;
use engine_core::typed::leaf;
use engine_core::{args, typed_call, Engine};

/// `BSSimpleArray<int, 1024>` vtable (RTTI `.?AV?$BSSimpleArray@H$0EAA@@`).
const INT_ARRAY_VTABLE: u32 = 0x0106_b0dc;
/// `004534f0` on the mesh's form: the altered flag.
const FORM_ALTERED: u32 = 0x0045_34f0;
/// `00693ef0`: sets the navmesh info's flag 0x10.
const INFO_SET_FLAG_10: u32 = 0x0069_3ef0;
/// `NiPointer<T>::Assign` (`006e5cc0`, thiscall).
const POINTER_ASSIGN: u32 = 0x006e_5cc0;
/// `NiPointer<T>` copy constructor (`00559a40`, thiscall).
const POINTER_COPY: u32 = 0x0055_9a40;
/// `operator delete` (`00401030`, cdecl).
const FREE: u32 = 0x0040_1030;
/// `BSSimpleArray<unsigned short, 1024>::SetSize` (`005eee80`).
const UNSIGNED_SHORT_SET_SIZE: u32 = 0x005e_ee80;
/// The 2-byte element accessor (`005eeda0`, thiscall(array, index)).
const ELEMENT_2: u32 = 0x005e_eda0;
/// An array vtable's allocate slot.
const SLOT_ALLOCATE: u32 = 0x4;
/// The map's bucket count (+4), bucket table (+8) and item count (+0xc).
const MAP_BUCKETS: u32 = 0x4;
const MAP_TABLE: u32 = 0x8;
const MAP_COUNT: u32 = 0xc;
/// A map item's key (+4); the obstacle map's value at +8, the point-of-view map's at +6.
const ITEM_KEY: u32 = 0x4;
const OBSTACLE_ITEM_VALUE: u32 = 0x8;
const POV_ITEM_VALUE: u32 = 0x6;

/// The callees of one `BSSimpleArray<T, 1024>::SetSize` instance.
struct SetSizeCallees {
    element_size: u32,
    clear: u32,
    reallocate: u32,
    construct: u32,
    destruct: u32,
}

/// Empties the array through the registered `clear` (`thiscall(this, free_buffer)`).
fn clear_array(e: &mut Engine, this: Ptr<SimpleArray>, clear: u32, shrink: bool) {
    if clear == 0x0084_54f0 {
        typed_call!(
            crate::dispatch::FAMILY,
            0x0084_54f0,
            crate::dispatch::refs::array_clear(e, this.cast(), u8::from(shrink))
        );
    } else {
        e.call(clear, &args![this, shrink]);
    }
}

/// Moves the array's buffer to `capacity` elements through the registered `reallocate`
/// (`thiscall(this, capacity, count)`).
fn reallocate_array(
    e: &mut Engine,
    this: Ptr<SimpleArray>,
    reallocate: u32,
    capacity: u32,
    count: u32,
) {
    if reallocate == 0x006d_c590 {
        typed_call!(
            FAMILY,
            0x006d_c590,
            arrays::grow_dc590(e, this, capacity, count)
        );
    } else if reallocate == 0x0042_fc00 {
        typed_call!(
            crate::extra_data::FAMILY,
            0x0042_fc00,
            crate::extra_data::arrays::reallocate_buffer(e, this.addr(), capacity, count)
        );
    } else {
        e.call(reallocate, &args![this, capacity, count]);
    }
}

/// Constructs `count` elements from `first` on through the registered `construct`
/// (`thiscall(this, first, count)`).
fn construct_range(e: &mut Engine, this: Ptr<SimpleArray>, construct: u32, first: u32, count: u32) {
    if construct == 0x0069_2320 {
        typed_call!(
            FAMILY,
            0x0069_2320,
            arrays::construct_2320(e, this.cast(), first, count)
        );
    } else if construct == 0x0069_27d0 {
        typed_call!(
            FAMILY,
            0x0069_27d0,
            search::construct_small_elements(e, this.cast(), first, count)
        );
    } else {
        e.call(construct, &args![this, first, count]);
    }
}

/// `BSSimpleArray<T, 1024>::SetSize`: sets the number of elements to `count`. Zero clears
/// (freeing the buffer with `shrink`); more than the capacity allocates (virtual slot `+4`) or
/// reallocates to exactly `count` and constructs the new elements; fewer than now destroys the
/// dropped ones (and, with `shrink`, reallocates when `count` is at most a quarter of the
/// capacity); otherwise constructs the new elements.
fn simple_array_set_size(
    e: &mut Engine,
    this: Ptr<SimpleArray>,
    count: u32,
    shrink: bool,
    callees: &SetSizeCallees,
) {
    let n = callees.element_size;
    if count == 0 {
        clear_array(e, this, callees.clear, shrink);
        return;
    }
    let reserved = e.get(this, SimpleArray::capacity);
    if count > reserved {
        if reserved == 0 {
            let buffer = e.vcall(this.addr(), SLOT_ALLOCATE, &args![count]).u32();
            e.set(this, SimpleArray::data, buffer);
        } else {
            let size = e.get(this, SimpleArray::size);
            reallocate_array(e, this, callees.reallocate, count, size);
        }
        e.set(this, SimpleArray::capacity, count);
        let size = e.get(this, SimpleArray::size);
        let buffer = e.get(this, SimpleArray::data);
        let first = buffer.wrapping_add(size.wrapping_mul(n));
        construct_range(e, this, callees.construct, first, count.wrapping_sub(size));
        e.set(this, SimpleArray::size, count);
    } else if count < e.get(this, SimpleArray::size) {
        let size = e.get(this, SimpleArray::size);
        let buffer = e.get(this, SimpleArray::data);
        let first = buffer.wrapping_add(count.wrapping_mul(n));
        e.call(
            callees.destruct,
            &args![this, first, size.wrapping_sub(count)],
        );
        e.set(this, SimpleArray::size, count);
        if shrink && count <= e.get(this, SimpleArray::capacity) >> 2 {
            reallocate_array(e, this, callees.reallocate, count, count);
            e.set(this, SimpleArray::capacity, count);
        }
    } else {
        let size = e.get(this, SimpleArray::size);
        let buffer = e.get(this, SimpleArray::data);
        let first = buffer.wrapping_add(size.wrapping_mul(n));
        construct_range(e, this, callees.construct, first, count.wrapping_sub(size));
        e.set(this, SimpleArray::size, count);
    }
}

/// Moves the map position at `position` to the item after `item` (the next in its bucket, else
/// the first item of a later bucket, else 0), as the `GetNext` functions of the two maps do.
fn map_advance(e: &mut Engine, this: u32, position: Ptr, item: u32) {
    let next = e.mem.u32(item);
    if next != 0 {
        e.mem.set_u32(position.addr(), next);
        return;
    }
    let key = u32::from(e.mem.u16(item + ITEM_KEY));
    let mut bucket = e.vcall(this, 0x04, &args![key]).u32();
    loop {
        bucket = bucket.wrapping_add(1);
        if bucket >= e.mem.u32(this + MAP_BUCKETS) {
            e.mem.set_u32(position.addr(), 0);
            return;
        }
        let table = e.mem.u32(this + MAP_TABLE);
        let head = e.mem.u32(table.wrapping_add(bucket.wrapping_mul(4)));
        if head != 0 {
            e.mem.set_u32(position.addr(), head);
            return;
        }
    }
}

/// Links a new item at the head of bucket `bucket` and counts it.
fn map_link_item(e: &mut Engine, this: u32, bucket: u32, item: u32) {
    let table = e.mem.u32(this + MAP_TABLE);
    let head = e.mem.u32(table.wrapping_add(bucket.wrapping_mul(4)));
    e.mem.set_u32(item, head);
    let table = e.mem.u32(this + MAP_TABLE);
    e.mem
        .set_u32(table.wrapping_add(bucket.wrapping_mul(4)), item);
    e.mem.set_u32(
        this + MAP_COUNT,
        e.mem.u32(this + MAP_COUNT).wrapping_add(1),
    );
}

/// The shape of the array copies: `destination` gets the source's size through `set_size_to`,
/// then each element `index` of the source (`buffer`) is passed to `copy_each`.
fn copy_array(
    e: &mut Engine,
    this: Ptr<SimpleArray>,
    destination: Ptr<SimpleArray>,
    mut set_size_to: impl FnMut(&mut Engine, Ptr<SimpleArray>, u32),
    mut copy_each: impl FnMut(&mut Engine, u32, u32),
) {
    let count = e.get(this, SimpleArray::size);
    set_size_to(e, destination, count);
    let mut index = 0u32;
    while index < e.get(this, SimpleArray::size) {
        let buffer = e.get(this, SimpleArray::data);
        copy_each(e, index, buffer);
        index += 1;
    }
}

// Typed from 00694620
/// The `NavMesh` method: `004534f0(value)` on the form, then, with a `NavMeshInfo` at +0x104,
/// sets its flag `0x10` to the mesh's flag 0x800 (`00440da0` of the form's flags at +8).
pub fn mesh_set_altered(e: &mut Engine, this: Ptr<NavMesh>, value: u32) {
    let mesh = this.addr();
    e.call(FORM_ALTERED, &args![mesh, value]);
    let info = e.get(this, NavMesh::info);
    if info != 0 {
        let flag = typed_call!(leaf::FAMILY, 0x0044_0da0, leaf::form_flag_800(e, mesh));
        let info = e.get(this, NavMesh::info);
        e.call(INFO_SET_FLAG_10, &args![Ptr::<()>::new(info), flag]);
    }
}

// Typed from 00694660
/// Clamps the `u16` at `value` to `minimum..=maximum` (the maximum is tested first).
pub fn clamp_u16(e: &mut Engine, value: Ptr, minimum: u16, maximum: u16) {
    let current = e.mem.u16(value.addr());
    if current > maximum {
        e.mem.set_u16(value.addr(), maximum);
    } else if current < minimum {
        e.mem.set_u16(value.addr(), minimum);
    }
}

// Typed from 006946a0
/// `NiTMapBase<unsigned short, NiPointer<ObstacleData>>::SetAt`: `value` is an `NiPointer`
/// passed by value, which the function destroys (`0045cec0` of the stack slot). The bucket of
/// `key` is found through virtual slot `+0x04`, the chain searched with slot `+0x08`; a matching
/// item gets the value assigned (`006e5cc0`); otherwise a new item (slot `+0x14`) gets the key
/// and a copy of the value (slot `+0x0c`, taking the copy by value, `00559a40`), is linked at
/// the head of the bucket and counted.
pub fn obstacle_map_set_at(e: &mut Engine, this: Ptr, key: u16, value: u32) {
    let map = this.addr();
    e.with_stack(4, |e, value_slot| {
        let value_slot = value_slot.addr();
        e.mem.set_u32(value_slot, value);
        let bucket = e.vcall(map, 0x04, &args![u32::from(key)]).u32();
        let table = e.mem.u32(map + MAP_TABLE);
        let mut item = e.mem.u32(table.wrapping_add(bucket.wrapping_mul(4)));
        while item != 0 {
            let item_key = u32::from(e.mem.u16(item + ITEM_KEY));
            if e.vcall(map, 0x08, &args![u32::from(key), item_key]).bool() {
                e.call(
                    POINTER_ASSIGN,
                    &args![item + OBSTACLE_ITEM_VALUE, value_slot],
                );
                typed_call!(
                    crate::dispatch::FAMILY,
                    0x0045_cec0,
                    crate::dispatch::refs::release_held(e, Ptr::new(value_slot))
                );
                return;
            }
            item = e.mem.u32(item);
        }
        let item = e.vcall(map, 0x14, &args![]).u32();
        e.with_stack(4, |e, copy| {
            e.call(POINTER_COPY, &args![copy, value_slot]);
            let copied = e.mem.u32(copy.addr());
            e.vcall(map, 0x0c, &args![item, u32::from(key), copied]);
        });
        map_link_item(e, map, bucket, item);
        typed_call!(
            crate::dispatch::FAMILY,
            0x0045_cec0,
            crate::dispatch::refs::release_held(e, Ptr::new(value_slot))
        );
    });
}

// Typed from 006947e0
/// `NiTMapBase<unsigned short, NiPointer<ObstacleData>>::GetNext`: stores the item at
/// `*position`'s key at `key` and assigns its value to the `NiPointer` at `value`
/// (`006e5cc0`), then moves `*position` to the next item.
pub fn obstacle_map_get_next(e: &mut Engine, this: Ptr, position: Ptr, key: Ptr, value: Ptr) {
    let item = e.mem.u32(position.addr());
    let item_key = e.mem.u16(item + ITEM_KEY);
    e.mem.set_u16(key.addr(), item_key);
    e.call(POINTER_ASSIGN, &args![value, item + OBSTACLE_ITEM_VALUE]);
    map_advance(e, this.addr(), position, item);
}

// Typed from 00694890
/// `BSSimpleArray<T, 1024>::SetSize` of the vertex array (12-byte elements; cleared by
/// `008454f0`, reallocated by `006dc590`, constructed by `0069b9d0`, destroyed by `0072ba80`);
/// see [`simple_array_set_size`].
pub fn vertex_array_set_size(e: &mut Engine, this: Ptr<SimpleArray>, count: u32, shrink: bool) {
    simple_array_set_size(
        e,
        this,
        count,
        shrink,
        &SetSizeCallees {
            element_size: 12,
            clear: 0x0084_54f0,
            reallocate: 0x006d_c590,
            construct: 0x0069_b9d0,
            destruct: 0x0072_ba80,
        },
    );
}

// Typed from 006949d0
/// `BSSimpleArray<T, 1024>::SetSize` of the triangle array (16-byte elements; cleared by
/// `008454f0`, reallocated by `009f6540`, constructed by `00644490`, destroyed by `0072ba80`);
/// see [`simple_array_set_size`].
pub fn triangle_array_set_size(e: &mut Engine, this: Ptr<SimpleArray>, count: u32, shrink: bool) {
    simple_array_set_size(
        e,
        this,
        count,
        shrink,
        &SetSizeCallees {
            element_size: 16,
            clear: 0x0084_54f0,
            reallocate: 0x009f_6540,
            construct: 0x0064_4490,
            destruct: 0x0072_ba80,
        },
    );
}

// Typed from 00694b10
/// `BSSimpleArray<T, 1024>::SetSize` of the extra edge info array (12-byte elements; cleared by
/// `008454f0`, reallocated by `006dc590`, constructed by `00692320`, destroyed by `0072ba80`);
/// see [`simple_array_set_size`].
pub fn edge_info_array_set_size(e: &mut Engine, this: Ptr<SimpleArray>, count: u32, shrink: bool) {
    simple_array_set_size(
        e,
        this,
        count,
        shrink,
        &SetSizeCallees {
            element_size: 12,
            clear: 0x0084_54f0,
            reallocate: 0x006d_c590,
            construct: 0x0069_2320,
            destruct: 0x0072_ba80,
        },
    );
}

// Typed from 00694c50
/// `NiTMapBase::SetAt` of the point-of-view map (4-byte value at +6 of each item): assigns
/// `value` to the item with `key` (bucket from slot `+0x04`, chain compared with slot `+0x08`),
/// or adds a new item (slots `+0x14` and `+0x0c`) at the head of the bucket and counts it.
pub fn pov_map_set_at(e: &mut Engine, this: Ptr, key: u16, value: u32) {
    let map = this.addr();
    let bucket = e.vcall(map, 0x04, &args![u32::from(key)]).u32();
    let table = e.mem.u32(map + MAP_TABLE);
    let mut item = e.mem.u32(table.wrapping_add(bucket.wrapping_mul(4)));
    while item != 0 {
        let item_key = u32::from(e.mem.u16(item + ITEM_KEY));
        if e.vcall(map, 0x08, &args![u32::from(key), item_key]).bool() {
            e.mem.set_u32(item + POV_ITEM_VALUE, value);
            return;
        }
        item = e.mem.u32(item);
    }
    let item = e.vcall(map, 0x14, &args![]).u32();
    e.vcall(map, 0x0c, &args![item, u32::from(key), value]);
    map_link_item(e, map, bucket, item);
}

// Typed from 00694d30
/// `NiTMapBase::GetNext` of the point-of-view map: stores the key and the 4-byte value of the
/// item at `*position` at `key` and `value`, then moves `*position` to the next item.
pub fn pov_map_get_next(e: &mut Engine, this: Ptr, position: Ptr, key: Ptr, value: Ptr) {
    let item = e.mem.u32(position.addr());
    let item_key = e.mem.u16(item + ITEM_KEY);
    e.mem.set_u16(key.addr(), item_key);
    let item_value = e.mem.u32(item + POV_ITEM_VALUE);
    e.mem.set_u32(value.addr(), item_value);
    map_advance(e, this.addr(), position, item);
}

// Typed from 00694de0
/// `BSSimpleArray<int, 1024>` constructor: the vtable, then the empty initialisation
/// `006b3eb0(this, 0, 0)`. Returns `this`.
pub fn int_array_new(e: &mut Engine, this: Ptr<SimpleArray>) -> Ptr<SimpleArray> {
    e.set(this, SimpleArray::vtable, INT_ARRAY_VTABLE);
    typed_call!(FAMILY, 0x006b_3eb0, search::init_vertices(e, this, 0, 0));
    this
}

// Typed from 00694e10
/// `BSSimpleArray<int, 1024>` destructor: the vtable, then the clear that frees the buffer
/// (`008454f0(this, 1)`).
pub fn int_array_dtor(e: &mut Engine, this: Ptr<SimpleArray>) {
    e.set(this, SimpleArray::vtable, INT_ARRAY_VTABLE);
    typed_call!(
        crate::dispatch::FAMILY,
        0x0084_54f0,
        crate::dispatch::refs::array_clear(e, this.cast(), 1)
    );
}

// Typed from 00694e30
/// Copies the vertex array into `destination` (12-byte elements, word by word, through
/// `006a1440`), after sizing `destination` (`00694890`).
pub fn copy_vertices(e: &mut Engine, this: Ptr<SimpleArray>, destination: Ptr<SimpleArray>) {
    copy_array(
        e,
        this,
        destination,
        |e, dest, count| {
            typed_call!(
                FAMILY,
                0x0069_4890,
                vertex_array_set_size(e, dest, count, true)
            )
        },
        |e, index, buffer| {
            let source = buffer.wrapping_add(index.wrapping_mul(12));
            let target = typed_call!(
                FAMILY,
                0x006a_1440,
                navmesh::entry_12(e, destination, index)
            );
            for offset in [0u32, 4, 8] {
                let value = e.mem.u32(source + offset);
                e.mem.set_u32(target + offset, value);
            }
        },
    );
}

// Typed from 00694ea0
/// Copies the triangle array into `destination` (16-byte elements, word by word, through
/// `00558dd0`), after sizing `destination` (`006949d0`).
pub fn copy_triangles(e: &mut Engine, this: Ptr<SimpleArray>, destination: Ptr<SimpleArray>) {
    copy_array(
        e,
        this,
        destination,
        |e, dest, count| {
            typed_call!(
                FAMILY,
                0x0069_49d0,
                triangle_array_set_size(e, dest, count, true)
            )
        },
        |e, index, buffer| {
            let source = buffer.wrapping_add(index.wrapping_shl(4));
            let target = typed_call!(
                FAMILY,
                0x0055_8dd0,
                navmesh::triangle_at(e, destination, index)
            );
            for offset in [0u32, 4, 8, 0xc] {
                let value = e.mem.u32(source + offset);
                e.mem.set_u32(target.addr() + offset, value);
            }
        },
    );
}

// Typed from 00694f20
/// Copies the extra edge info array into `destination` (12-byte elements, each assigned by
/// `00691c60` through `006a1440`), after sizing `destination` (`00694b10`).
pub fn copy_edge_infos(e: &mut Engine, this: Ptr<SimpleArray>, destination: Ptr<SimpleArray>) {
    copy_array(
        e,
        this,
        destination,
        |e, dest, count| {
            typed_call!(
                FAMILY,
                0x0069_4b10,
                edge_info_array_set_size(e, dest, count, true)
            )
        },
        |e, index, buffer| {
            let source = buffer.wrapping_add(index.wrapping_mul(12));
            let target = typed_call!(
                FAMILY,
                0x006a_1440,
                navmesh::entry_12(e, destination, index)
            );
            typed_call!(
                FAMILY,
                0x0069_1c60,
                search::copy_entry_12(e, Ptr::new(target), Ptr::new(source))
            );
        },
    );
}

// Typed from 00694f80
/// Copies a `BSSimpleArray<unsigned short>` into `destination` (through `005eeda0`), after
/// sizing `destination` (`005eee80`).
pub fn copy_unsigned_shorts(e: &mut Engine, this: Ptr<SimpleArray>, destination: Ptr<SimpleArray>) {
    copy_array(
        e,
        this,
        destination,
        |e, dest, count| {
            e.call(UNSIGNED_SHORT_SET_SIZE, &args![dest, count, true]);
        },
        |e, index, buffer| {
            let target = e.call(ELEMENT_2, &args![destination, index]).u32();
            let value = e.mem.u16(buffer.wrapping_add(index.wrapping_mul(2)));
            e.mem.set_u16(target, value);
        },
    );
}

// Typed from 00694fe0
/// Copies the obstacle array (`NiPointer`s) into `destination`, each assigned through
/// `006e5cc0` (`00877a30` for the element), after sizing `destination` (`00695230`).
pub fn copy_obstacles(e: &mut Engine, this: Ptr<SimpleArray>, destination: Ptr<SimpleArray>) {
    copy_array(
        e,
        this,
        destination,
        |e, dest, count| {
            typed_call!(
                FAMILY,
                0x0069_5230,
                obstacle_array_set_size(e, dest, count, true)
            )
        },
        |e, index, buffer| {
            let source = buffer.wrapping_add(index.wrapping_mul(4));
            let target = typed_call!(
                leaf::FAMILY,
                0x0087_7a30,
                leaf::array_element(e, destination, index)
            );
            e.call(POINTER_ASSIGN, &args![target, source]);
        },
    );
}

// Typed from 00695040
/// Copies an 8-byte element array (the closed doors) into `destination`, each assigned by
/// `0069a690` (`006950d0` for the element), after sizing `destination` (`006950f0`).
pub fn copy_closed_doors(e: &mut Engine, this: Ptr<SimpleArray>, destination: Ptr<SimpleArray>) {
    copy_array(
        e,
        this,
        destination,
        |e, dest, count| {
            typed_call!(
                FAMILY,
                0x0069_50f0,
                door_portal_array_set_size(e, dest, count, true)
            )
        },
        |e, index, buffer| {
            let source = buffer.wrapping_add(index.wrapping_mul(8));
            let target = typed_call!(FAMILY, 0x0069_50d0, search::entry_8(e, destination, index));
            typed_call!(
                FAMILY,
                0x0069_a690,
                pov::triangle_ref_copy(e, Ptr::new(target), Ptr::new(source))
            );
        },
    );
}

// Typed from 006950a0
/// `BSSimpleArray<int, 1024>::scalar deleting destructor`: [`int_array_dtor`], then frees the
/// object with `00401030` when bit 0 of `flags` is set. Returns `this`.
pub fn int_array_scalar_deleting_dtor(
    e: &mut Engine,
    this: Ptr<SimpleArray>,
    flags: u32,
) -> Ptr<SimpleArray> {
    typed_call!(FAMILY, 0x0069_4e10, int_array_dtor(e, this));
    if flags & 1 != 0 {
        e.call(FREE, &args![this]);
    }
    this
}

// Typed from 006950f0
/// `BSSimpleArray<NavMeshTriangleDoorPortal, 1024>::SetSize` (8-byte elements; cleared by
/// `008454f0`, reallocated by `006a2770`, constructed by `006927d0`, destroyed by `0072ba80`);
/// see [`simple_array_set_size`].
pub fn door_portal_array_set_size(
    e: &mut Engine,
    this: Ptr<SimpleArray>,
    count: u32,
    shrink: bool,
) {
    simple_array_set_size(
        e,
        this,
        count,
        shrink,
        &SetSizeCallees {
            element_size: 8,
            clear: 0x0084_54f0,
            reallocate: 0x006a_2770,
            construct: 0x0069_27d0,
            destruct: 0x0072_ba80,
        },
    );
}

// Typed from 00695230
/// `BSSimpleArray<T, 1024>::SetSize` of the obstacle array (`NiPointer`s, 4 bytes; cleared by
/// `006c6200`, reallocated by `0042fc00`, constructed by `00822780`, destroyed by `00822820`);
/// see [`simple_array_set_size`].
pub fn obstacle_array_set_size(e: &mut Engine, this: Ptr<SimpleArray>, count: u32, shrink: bool) {
    simple_array_set_size(
        e,
        this,
        count,
        shrink,
        &SetSizeCallees {
            element_size: 4,
            clear: 0x006c_6200,
            reallocate: 0x0042_fc00,
            construct: 0x0082_2780,
            destruct: 0x0082_2820,
        },
    );
}
