//! The `NavMeshInfoMap`'s three chained hash maps of the navmeshinfomap unit (the info map, the
//! worldspace map and the cell map, each a `NiTMap` template instantiation): their base
//! constructors, constructors, destructor bodies and scalar deleting destructors, the map
//! iterator's step, and the `GetAllNavMeshInfo` array's item constructor and rebuild.

use super::FAMILY;
use engine_core::ptr::Ptr;
use engine_core::typed::leaf;
use engine_core::{args, typed_call, Engine};

/// The vtable of `NiTPointerMap<unsigned int, NavMeshInfo*>` (RTTI `0106c134`).
const INFO_MAP_VTABLE: u32 = 0x0106_c134;
/// The vtable of the `NiTMap` of worldspace ids to cell-key maps (RTTI `0106c154`).
const WORLD_MAP_VTABLE: u32 = 0x0106_c154;
/// The vtable of the `NiTMap` of cell keys to `BSSimpleArray<NavMeshInfo*>*` (RTTI `0106c174`).
const CELL_MAP_VTABLE: u32 = 0x0106_c174;
/// The vtable of the `NiTMapBase` under the info map (RTTI `0106c194`).
const INFO_MAP_BASE_VTABLE: u32 = 0x0106_c194;
/// The vtable of the `NiTMapBase` under the worldspace map (RTTI `0106c1b4`).
const WORLD_MAP_BASE_VTABLE: u32 = 0x0106_c1b4;
/// The vtable of the `NiTMapBase` under the cell map (RTTI `0106c1d4`).
const CELL_MAP_BASE_VTABLE: u32 = 0x0106_c1d4;

/// Callees.
const TABLE_ALLOCATE: u32 = 0x00aa_1070;
const MEMSET: u32 = 0x0040_3d30;
const REMOVE_ALL: u32 = 0x0043_8af0;
const FREE_TABLE: u32 = 0x00aa_10f0;
const ALLOCATE: u32 = 0x0040_1000;
const OPERATOR_DELETE: u32 = 0x0040_1030;
const ITEM_ARRAY_CONSTRUCT: u32 = 0x006e_1070;
const ITEM_INIT: u32 = 0x006d_f200;
const NAV_MESH_COUNT: u32 = 0x0069_11c0;
const ARRAY_RELEASE: u32 = 0x0084_54f0;
const ARRAY_RESERVE: u32 = 0x0084_b5c0;
const NAV_MESH_VALUE: u32 = 0x0068_efb0;
const ARRAY_ADD: u32 = 0x007c_b2e0;

/// The virtual slot (byte offset) of the map that answers the bucket index of a key.
const SLOT_BUCKET_OF_KEY: u32 = 0x04;

/// The shared body of the three `NiTMapBase` constructors: stores `vtable`, the bucket count,
/// clears the entry count at +0xC, allocates the bucket array (`00aa1070`, count * 4 bytes)
/// into +8 and zero-fills it.
fn map_base_ctor(e: &mut Engine, this: Ptr, hash_size: u32, vtable: u32) -> Ptr {
    let base = this.addr();
    e.mem.set_u32(base, vtable);
    e.mem.set_u32(base + 4, hash_size);
    e.mem.set_u32(base + 0xc, 0);
    let bytes = e.mem.u32(base + 4).wrapping_mul(4);
    let buckets = e.call(TABLE_ALLOCATE, &args![bytes]).u32();
    e.mem.set_u32(base + 8, buckets);
    let bytes = e.mem.u32(base + 4).wrapping_mul(4);
    let buckets = e.mem.u32(base + 8);
    e.call(MEMSET, &args![buckets, 0u32, bytes]);
    this
}

/// The shared body of the three `NiTMapBase` destructors: stores `vtable`, empties the map
/// (`00438af0`) and frees the bucket array (`00aa10f0`).
fn map_base_dtor(e: &mut Engine, this: Ptr, vtable: u32) {
    e.mem.set_u32(this.addr(), vtable);
    e.call(REMOVE_ALL, &args![this]);
    let buckets = e.mem.u32(this.addr() + 8);
    e.call(FREE_TABLE, &args![buckets]);
}

// Typed from 006b7f20
/// The iterator step of a chained hash map (`this`: vtable, bucket count at +4, bucket array
/// at +8; an entry: next at +0, key at +4, value at +8; `thiscall`, `RET 0xc`). `iterator`
/// points to the current entry: its key and value are stored through `key` and `value`, then
/// the iterator moves to the entry's next, or, at the end of the chain, to the first entry of a
/// later non-empty bucket (the current key's bucket index comes from virtual slot +4 of the
/// map), or to null after the last bucket. The key is read from the entry again for the slot
/// call, as the exe does.
pub fn map_step(e: &mut Engine, this: Ptr, iterator: Ptr, key: Ptr, value: Ptr) {
    let entry = e.mem.u32(iterator.addr());
    let entry_key = e.mem.u32(entry.wrapping_add(4));
    e.mem.set_u32(key.addr(), entry_key);
    let entry_value = e.mem.u32(entry.wrapping_add(8));
    e.mem.set_u32(value.addr(), entry_value);
    let next = e.mem.u32(entry);
    if next != 0 {
        e.mem.set_u32(iterator.addr(), next);
        return;
    }
    let key_again = e.mem.u32(entry.wrapping_add(4));
    let bucket = e
        .vcall(this.addr(), SLOT_BUCKET_OF_KEY, &args![key_again])
        .u32();
    let mut index = bucket.wrapping_add(1);
    loop {
        if index >= e.mem.u32(this.addr().wrapping_add(4)) {
            e.mem.set_u32(iterator.addr(), 0);
            return;
        }
        let buckets = e.mem.u32(this.addr().wrapping_add(8));
        let first = e.mem.u32(buckets.wrapping_add(index.wrapping_mul(4)));
        if first != 0 {
            e.mem.set_u32(iterator.addr(), first);
            return;
        }
        index = index.wrapping_add(1);
    }
}

// Typed from 006b7eb0
/// The `NiTMapBase<NiTPointerAllocator<unsigned int>, unsigned int, NavMeshInfo*>` constructor
/// (RTTI of the vtable; `RET 4`). Answers `this`.
pub fn info_map_base_new(e: &mut Engine, this: Ptr, hash_size: u32) -> Ptr {
    map_base_ctor(e, this, hash_size, INFO_MAP_BASE_VTABLE)
}

// Typed from 006b8060
/// The `NiTMapBase` constructor under the worldspace map (RTTI of the vtable; `RET 4`).
/// Answers `this`.
pub fn world_map_base_new(e: &mut Engine, this: Ptr, hash_size: u32) -> Ptr {
    map_base_ctor(e, this, hash_size, WORLD_MAP_BASE_VTABLE)
}

// Typed from 006b8160
/// The `NiTMapBase` constructor under the cell map (RTTI of the vtable; `RET 4`). Answers
/// `this`.
pub fn cell_map_base_new(e: &mut Engine, this: Ptr, hash_size: u32) -> Ptr {
    map_base_ctor(e, this, hash_size, CELL_MAP_BASE_VTABLE)
}

// Typed from 006b7dc0
/// The `NiTMap` of worldspace ids to cell maps constructor (RTTI of the vtable; `RET 4`): the
/// base constructor with `hash_size`, then the class's vtable. Answers `this`.
pub fn world_map_new(e: &mut Engine, this: Ptr, hash_size: u32) -> Ptr {
    let _: Ptr = typed_call!(FAMILY, 0x006b_8060, world_map_base_new(e, this, hash_size));
    e.mem.set_u32(this.addr(), WORLD_MAP_VTABLE);
    this
}

// Typed from 006b7df0
/// The `NiTMap` of cell keys to info arrays constructor (RTTI of the vtable; `RET 4`): the base
/// constructor with `hash_size`, then the class's vtable. Answers `this`.
pub fn cell_map_new(e: &mut Engine, this: Ptr, hash_size: u32) -> Ptr {
    let _: Ptr = typed_call!(FAMILY, 0x006b_8160, cell_map_base_new(e, this, hash_size));
    e.mem.set_u32(this.addr(), CELL_MAP_VTABLE);
    this
}

// Typed from 006b8030
/// The destructor body of the `NiTMapBase` under the info map (RTTI of the vtable).
pub fn info_map_base_dtor(e: &mut Engine, this: Ptr) {
    map_base_dtor(e, this, INFO_MAP_BASE_VTABLE);
}

// Typed from 006b8130
/// The destructor body of the `NiTMapBase` under the worldspace map (RTTI of the vtable).
pub fn world_map_base_dtor(e: &mut Engine, this: Ptr) {
    map_base_dtor(e, this, WORLD_MAP_BASE_VTABLE);
}

// Typed from 006b8250
/// The destructor body of the `NiTMapBase` under the cell map (RTTI of the vtable).
pub fn cell_map_base_dtor(e: &mut Engine, this: Ptr) {
    map_base_dtor(e, this, CELL_MAP_BASE_VTABLE);
}

// Typed from 006b7fd0
/// The `NiTPointerMap<unsigned int, NavMeshInfo*>` destructor body: stores the class's vtable,
/// empties the map (`00438af0`), then the base destructor (`006b8030`).
pub fn info_map_dtor(e: &mut Engine, this: Ptr) {
    e.mem.set_u32(this.addr(), INFO_MAP_VTABLE);
    e.call(REMOVE_ALL, &args![this]);
    typed_call!(FAMILY, 0x006b_8030, info_map_base_dtor(e, this));
}

// Typed from 006b80d0
/// The destructor body of the worldspace `NiTMap`: stores the class's vtable, empties the map,
/// then the base destructor `006b8130`.
pub fn world_map_dtor(e: &mut Engine, this: Ptr) {
    e.mem.set_u32(this.addr(), WORLD_MAP_VTABLE);
    e.call(REMOVE_ALL, &args![this]);
    typed_call!(FAMILY, 0x006b_8130, world_map_base_dtor(e, this));
}

// Typed from 006b81f0
/// The destructor body of the cell `NiTMap`: stores the class's vtable, empties the map, then
/// the base destructor `006b8250`.
pub fn cell_map_dtor(e: &mut Engine, this: Ptr) {
    e.mem.set_u32(this.addr(), CELL_MAP_VTABLE);
    e.call(REMOVE_ALL, &args![this]);
    typed_call!(FAMILY, 0x006b_8250, cell_map_base_dtor(e, this));
}

// Typed from 006b7e20
/// The `NiTPointerMap<unsigned int, NavMeshInfo*>` scalar deleting destructor (`RET 4`): the
/// destructor body `006b7fd0`, then `00401030(this)` when bit 0 of `flags` is set. Answers
/// `this`.
pub fn info_map_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    typed_call!(FAMILY, 0x006b_7fd0, info_map_dtor(e, this));
    if flags & 1 != 0 {
        e.call(OPERATOR_DELETE, &args![this]);
    }
    this
}

// Typed from 006b7e50
/// The scalar deleting destructor of the worldspace `NiTMap` (`RET 4`): the destructor body
/// `006b80d0`, then `00401030(this)` when bit 0 of `flags` is set. Answers `this`.
pub fn world_map_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    typed_call!(FAMILY, 0x006b_80d0, world_map_dtor(e, this));
    if flags & 1 != 0 {
        e.call(OPERATOR_DELETE, &args![this]);
    }
    this
}

// Typed from 006b7e80
/// The scalar deleting destructor of the cell `NiTMap` (`RET 4`): the destructor body
/// `006b81f0`, then `00401030(this)` when bit 0 of `flags` is set. Answers `this`.
pub fn cell_map_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    typed_call!(FAMILY, 0x006b_81f0, cell_map_dtor(e, this));
    if flags & 1 != 0 {
        e.call(OPERATOR_DELETE, &args![this]);
    }
    this
}

// Typed from 006b8280
/// The `NiTMapBase<..>` under the info map's scalar deleting destructor (`RET 4`): the
/// destructor body `006b8030`, then `00401030(this)` when bit 0 of `flags` is set. Answers
/// `this`.
pub fn info_map_base_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    typed_call!(FAMILY, 0x006b_8030, info_map_base_dtor(e, this));
    if flags & 1 != 0 {
        e.call(OPERATOR_DELETE, &args![this]);
    }
    this
}

// Typed from 006b82b0
/// The `NiTMapBase` under the worldspace map's scalar deleting destructor (`RET 4`): the
/// destructor body `006b8130`, then `00401030(this)` when bit 0 of `flags` is set. Answers
/// `this`.
pub fn world_map_base_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    typed_call!(FAMILY, 0x006b_8130, world_map_base_dtor(e, this));
    if flags & 1 != 0 {
        e.call(OPERATOR_DELETE, &args![this]);
    }
    this
}

// Typed from 006b82e0
/// The `NiTMapBase` under the cell map's scalar deleting destructor (`RET 4`): the destructor
/// body `006b8250`, then `00401030(this)` when bit 0 of `flags` is set. Answers `this`.
pub fn cell_map_base_scalar_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    typed_call!(FAMILY, 0x006b_8250, cell_map_base_dtor(e, this));
    if flags & 1 != 0 {
        e.call(OPERATOR_DELETE, &args![this]);
    }
    this
}

// Typed from 006dfcb0
/// Constructs the 0x1C-byte item `006dfba0` makes (`RET 8`): the array at +4 (`006e1070`), then
/// `006df200(first, second)` (the byte at +0 cleared, the words at +0x14 and +0x18). Answers
/// `this`.
pub fn info_item_new(e: &mut Engine, this: Ptr, first: u32, second: u32) -> Ptr {
    e.call(ITEM_ARRAY_CONSTRUCT, &args![this.addr().wrapping_add(4)]);
    e.call(ITEM_INIT, &args![this, first, second]);
    this
}

// Typed from 006dfba0
/// The engine map's `NavMeshInfoMap::GetAllNavMeshInfo` (the body is an array method; `RET 4`):
/// `navmesh` points to the word holding a navmesh. The count is `006911c0` of that navmesh;
/// when the word at +0x10 is null or the size (`0044ddc0`) differs from the count, the array is
/// emptied (`008454f0(0)`), reserved to the count (`0084b5c0`) and gets one new 0x1C-byte item
/// per index (`00401000`; `006dfcb0` with the navmesh's word `0068efb0` and the index; null when
/// the allocation fails), appended (`007cb2e0` with the address of a slot holding it); then the
/// word at +0x10 becomes the navmesh's word `0068efb0`.
pub fn info_array_rebuild(e: &mut Engine, this: Ptr, navmesh: Ptr) {
    let nav_mesh = typed_call!(leaf::FAMILY, 0x0055_9450, leaf::word_at_0(e, navmesh));
    let count = e.call(NAV_MESH_COUNT, &args![nav_mesh]).u32();
    if e.mem.u32(this.addr().wrapping_add(0x10)) != 0
        && typed_call!(leaf::FAMILY, 0x0044_ddc0, leaf::word_at_8(e, this)) == count
    {
        return;
    }
    e.call(ARRAY_RELEASE, &args![this, 0u32]);
    e.call(ARRAY_RESERVE, &args![this, count]);
    // The slot the new item is appended from (EBP-0x18).
    e.with_stack(4, |e, slot| {
        let mut index: u32 = 0;
        while index < count {
            let block = e.call(ALLOCATE, &args![0x1cu32]).u32();
            let item = if block != 0 {
                let nav_mesh = typed_call!(leaf::FAMILY, 0x0055_9450, leaf::word_at_0(e, navmesh));
                let word = e.call(NAV_MESH_VALUE, &args![nav_mesh]).u32();
                typed_call!(
                    FAMILY,
                    0x006d_fcb0,
                    info_item_new(e, Ptr::new(block), word, index)
                )
                .addr()
            } else {
                0
            };
            e.mem.set_u32(slot.addr(), item);
            e.call(ARRAY_ADD, &args![this, slot]);
            index = index.wrapping_add(1);
        }
    });
    let nav_mesh = typed_call!(leaf::FAMILY, 0x0055_9450, leaf::word_at_0(e, navmesh));
    let word = e.call(NAV_MESH_VALUE, &args![nav_mesh]).u32();
    e.mem.set_u32(this.addr().wrapping_add(0x10), word);
}
