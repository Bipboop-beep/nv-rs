//! The frond engine's guide, guide-lod and texture `std::vector` code (the Xbox PDB source unit
//! `SpeedTree/frondengine`), native, eighth group: the checked insert of one guide, vertex,
//! guide-lod and texture, the guide erase-one and erase-range, `std::vector<SFrondGuide>::_Insert_n`,
//! the guide-lod tidy and the texture erase-range, tidy and reserve (`_Buy`), and the guide
//! iterators' difference.
//!
//! The vectors stay in guest memory where the game made them: the PC `std::vector` is 0x18 bytes
//! (the checked-iterator proxy at `+0`, the first, last and end pointers at `+0xc`, `+0x10`,
//! `+0x14`). `SFrondGuide` is 0x38 bytes and `SFrondTexture` 0x2C. The family runs on both thread
//! kinds; these functions do no floating-point maths, so the x87 is not involved.

use super::branch::{checked_iterator, vector_len};
use super::FAMILY;
use engine_core::ptr::Ptr;
use engine_core::{args, typed_call, Engine};

/// `std::vector` fields: the first element, the last element and the end of storage.
const FIRST: u32 = 0x0c;
const LAST: u32 = 0x10;
const END: u32 = 0x14;

/// `_invalid_parameter_noinfo`: where the checked `std::vector` code goes on a bad index.
const INVALID_PARAMETER: u32 = 0x00ec_7c56;
/// `operator delete`.
const OPERATOR_DELETE: u32 = 0x0040_1030;
/// `std::string::_Tidy` (`0044a730`): `(0, 0)` makes the string empty, `(1, 0)` destroys it.
const STRING_TIDY: u32 = 0x0044_a730;
/// The length error the `std::vector` code raises for a request above the maximum size (it does
/// not return) and the element allocator of the texture vector (`00b23b50`, `cdecl`, count then
/// 0).
const LENGTH_ERROR: u32 = 0x00b0_fb80;
const ALLOCATE_TEXTURES: u32 = 0x00b2_3b50;

/// The guide vector's helpers: move-down (`00b23760`), destroy a range (`00b1ebc0`), allocate
// (`00b23980`), relocate-copy (`00b26450`), fill (`00b24180`), copy the tail (`00b24030`),
// assign (`00b249d0`), move-up (`00b238e0`), copy-construct (`00b1ff50`) and the vertex vector's
// tidy (`00b1e970`).
const GUIDE_MOVE_DOWN: u32 = 0x00b2_3760;
const GUIDE_DESTROY_RANGE: u32 = 0x00b1_ebc0;
const GUIDE_ALLOCATE: u32 = 0x00b2_3980;
const GUIDE_RELOCATE_COPY: u32 = 0x00b2_6450;
const GUIDE_FILL: u32 = 0x00b2_4180;
const GUIDE_TAIL_COPY: u32 = 0x00b2_4030;
const GUIDE_ASSIGN: u32 = 0x00b2_49d0;
const GUIDE_MOVE_UP: u32 = 0x00b2_38e0;
const GUIDE_COPY_CONSTRUCT: u32 = 0x00b1_ff50;
const VERTEX_VECTOR_TIDY: u32 = 0x00b1_e970;

/// The maximum element counts of the guide and texture vectors (`0xFFFFFFFF / 0x38` and
/// `0xFFFFFFFF / 0x2C`).
const GUIDE_LIMIT: u32 = 0x0492_4924;
const TEXTURE_LIMIT: u32 = 0x05d1_745d;

/// The checked iterators' comparison (`00b16830`) and advance, the guide-lod vector's, the
/// texture vector's and the vertex vector's (`00b23460`), and the guide-lod destroy range
/// (`00b20c30`), texture move-down (`00b23830`) and the guide-lod, texture and vertex inserts
/// (`00b20ce0`, `00b21560`, `00b20360`).
const ITERATORS_DIFFER: u32 = 0x00b1_6830;
const ADVANCE_GUIDE_VERTEX: u32 = 0x00b2_3460;
const ADVANCE_GUIDE_LOD: u32 = 0x00b1_6890;
const ADVANCE_TEXTURE: u32 = 0x00b2_3520;
const GUIDE_LOD_DESTROY_RANGE: u32 = 0x00b2_0c30;
const TEXTURE_MOVE_DOWN: u32 = 0x00b2_3830;
const INSERT_GUIDE_LOD: u32 = 0x00b2_0ce0;
const INSERT_TEXTURE: u32 = 0x00b2_1560;
const INSERT_VERTEX: u32 = 0x00b2_0360;

/// The capacity of a `std::vector` whose elements are `size` bytes: zero without storage, else
/// `(end - first) / size` as the compiler's signed `IDIV`.
fn vector_capacity(e: &Engine, vector: u32, size: i32) -> u32 {
    if e.mem.u32(vector.wrapping_add(FIRST)) == 0 {
        0
    } else {
        (e.mem
            .u32(vector.wrapping_add(END))
            .wrapping_sub(e.mem.u32(vector.wrapping_add(FIRST))) as i32
            / size) as u32
    }
}

/// The iterator's two words (proxy at `+0`, position at `+4`).
fn iterator_words(e: &Engine, iterator: u32) -> (u32, u32) {
    (e.mem.u32(iterator), e.mem.u32(iterator.wrapping_add(4)))
}

/// The index of the iterator (`proxy`, `position`) in the vector at `this` whose elements are
/// `size` bytes: 0 for an empty vector, otherwise after the invalid-parameter call when the
/// iterator does not belong to the vector.
fn checked_index(e: &mut Engine, this: Ptr, proxy: u32, position: u32, size: i32) -> u32 {
    let base = this.addr();
    if vector_len(e, base, size) == 0 {
        0
    } else {
        let first = e.mem.u32(base.wrapping_add(FIRST));
        let iterator_proxy = checked_iterator(e, base, first);
        if proxy == 0 || proxy != iterator_proxy {
            e.call(INVALID_PARAMETER, &args![]);
        }
        ((position.wrapping_sub(first) as i32) / size) as u32
    }
}

/// Writes to `out` the iterator of the vector at `this` at `index`, advanced by `advance`.
fn write_advanced_iterator(e: &mut Engine, this: Ptr, out: Ptr, index: u32, advance: u32) -> Ptr {
    let base = this.addr();
    let first = e.mem.u32(base.wrapping_add(FIRST));
    let first_proxy = checked_iterator(e, base, first);
    e.with_stack(8, |e, iterator| {
        e.mem.set_u32(iterator.addr(), first_proxy);
        e.mem.set_u32(iterator.addr().wrapping_add(4), first);
        e.call(advance, &args![iterator, index]);
        let proxy_out = e.mem.u32(iterator.addr());
        let position_out = e.mem.u32(iterator.addr().wrapping_add(4));
        e.mem.set_u32(out.addr(), proxy_out);
        e.mem.set_u32(out.addr().wrapping_add(4), position_out);
    });
    out
}

// Typed from 00b1dc50
/// The checked insert of one guide before the iterator (`proxy`, `position`) (the engine map
/// gives it no name): inserts with `00b1ecf0` and writes to `out` the iterator at the same index
/// afterwards (advanced with `00b23460`). Returns `out`.
pub fn insert_guide(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    proxy: u32,
    position: u32,
    value: Ptr,
) -> Ptr {
    let index = checked_index(e, this, proxy, position, 0x38);
    typed_call!(
        FAMILY,
        0x00b1_ecf0,
        insert_n(e, this, proxy, position, 1, value)
    );
    write_advanced_iterator(e, this, out, index, ADVANCE_GUIDE_VERTEX)
}

// Typed from 00b1dd80
/// The erase of one element of the guide vector at the iterator position `position` (the engine
/// map gives it no name): moves the later elements down (`00b23760`), destroys the last element
/// (`00b1ebc0`), shortens the vector by one element and writes the iterator at the same position
/// to `out` (an invalid position takes the invalid-parameter path). Returns `out`.
pub fn erase_guide(e: &mut Engine, this: Ptr, out: Ptr, _unused_2: u32, position: u32) -> Ptr {
    let base = this.addr();
    let last = e.mem.u32(base.wrapping_add(LAST));
    e.call(
        GUIDE_MOVE_DOWN,
        &args![position.wrapping_add(0x38), last, position],
    );
    let last = e.mem.u32(base.wrapping_add(LAST));
    e.call(
        GUIDE_DESTROY_RANGE,
        &args![this, last.wrapping_sub(0x38), last],
    );
    let last = e.mem.u32(base.wrapping_add(LAST)).wrapping_sub(0x38);
    e.mem.set_u32(base.wrapping_add(LAST), last);
    e.mem.set_u32(out.addr(), 0);
    let proxy = checked_iterator(e, base, position);
    e.mem.set_u32(out.addr(), proxy);
    e.mem.set_u32(out.addr().wrapping_add(4), position);
    out
}

// Typed from 00b1e840
/// The checked insert of one vertex before the iterator (`proxy`, `position`) of a vector with
/// 0x38-byte elements (the engine map gives it no name): inserts with `00b20360` and writes to
/// `out` the iterator at the same index afterwards (advanced with `00b23460`). Returns `out`.
pub fn insert_vertex(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    proxy: u32,
    position: u32,
    value: Ptr,
) -> Ptr {
    let index = checked_index(e, this, proxy, position, 0x38);
    e.call(INSERT_VERTEX, &args![this, proxy, position, 1u32, value]);
    write_advanced_iterator(e, this, out, index, ADVANCE_GUIDE_VERTEX)
}

// Typed from 00b1ea20
/// The erase of the range [`first_position`, `last_position`) of the guide vector (the engine
/// map gives it no name; the proxy arguments are not read): the iterators of both positions
/// are built with the vector's own proxy and, when they differ (`00b16830`), the elements
/// after the range are moved down (`00b23760`), the vacated tail destroyed (`00b1ebc0`) and the
/// vector shortened. `out` receives the iterator at `first_position`. Returns `out`.
pub fn erase_guide_range(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    _unused_2: u32,
    first_position: u32,
    _unused_4: u32,
    last_position: u32,
) -> Ptr {
    let base = this.addr();
    let first_proxy = checked_iterator(e, base, first_position);
    let last_proxy = checked_iterator(e, base, last_position);
    e.with_stack(0x10, |e, frame| {
        let first = frame.addr();
        let last = frame.addr() + 8;
        e.mem.set_u32(first, first_proxy);
        e.mem.set_u32(first.wrapping_add(4), first_position);
        e.mem.set_u32(last, last_proxy);
        e.mem.set_u32(last.wrapping_add(4), last_position);
        if e.call(ITERATORS_DIFFER, &args![first, last]).bool() {
            let end = e.mem.u32(base.wrapping_add(LAST));
            let new_end = e
                .call(GUIDE_MOVE_DOWN, &args![last_position, end, first_position])
                .u32();
            let end = e.mem.u32(base.wrapping_add(LAST));
            e.call(GUIDE_DESTROY_RANGE, &args![this, new_end, end]);
            e.mem.set_u32(base.wrapping_add(LAST), new_end);
        }
        let (proxy, position) = iterator_words(e, first);
        e.mem.set_u32(out.addr(), proxy);
        e.mem.set_u32(out.addr().wrapping_add(4), position);
    });
    out
}

// Typed from 00b1ecf0
/// The insertion of `count` copies of the guide at `value` before the position `position` of
/// the guide vector (`std::vector<SFrondGuide>::_Insert_n`; the engine map gives it no name;
/// the first argument, a proxy, is not read). A count of zero does nothing; a result above the
/// maximum size (`0x4924924` elements) raises the length error (`00b0fb80`). Without room the
/// vector grows to one and a half times its capacity (at least the new size, `00b23980`): the
/// elements before the position are copied to the new storage (`00b26450`), the copies of the
/// value constructed (`00b24180`) and the later elements copied after them (`00b24030`), the old
/// elements destroyed (`00b1ebc0`) and its storage freed. With room, a temporary copy of the
/// value is made (`00b1ff50`); when fewer elements follow the position than are inserted the
/// tail moves up (`00b26450`), copies of the value are constructed past the old end
/// (`00b24180`) and the rest of the range assigned (`00b249d0`); otherwise the last `count`
/// elements are constructed past the end (`00b24030`), the others moved up (`00b238e0`) and the
/// range assigned.
pub fn insert_n(e: &mut Engine, this: Ptr, _unused_1: u32, position: u32, count: u32, value: Ptr) {
    let t = this.addr();
    let mut capacity = vector_capacity(e, t, 0x38);
    if count == 0 {
        return;
    }
    // The maximum element count: `0xFFFFFFFF / 0x38` (at least one).
    let limit = GUIDE_LIMIT.max(1);
    let size = vector_len(e, t, 0x38);
    if limit.wrapping_sub(size) < count {
        e.call(LENGTH_ERROR, &args![]);
        return;
    }
    let required = vector_len(e, t, 0x38).wrapping_add(count);
    if capacity < required {
        let limit = GUIDE_LIMIT.max(1);
        capacity = if limit.wrapping_sub(capacity >> 1) < capacity {
            0
        } else {
            (capacity >> 1).wrapping_add(capacity)
        };
        let required = vector_len(e, t, 0x38).wrapping_add(count);
        if capacity < required {
            capacity = required;
        }
        let storage = e.call(GUIDE_ALLOCATE, &args![capacity, 0u32]).u32();
        let first = e.mem.u32(t.wrapping_add(FIRST));
        let copied = e
            .call(GUIDE_RELOCATE_COPY, &args![first, position, storage, t + 8])
            .u32();
        e.call(GUIDE_FILL, &args![copied, count, value, t + 8, 0u32, 0u32]);
        let filled = count.wrapping_mul(0x38).wrapping_add(copied);
        let last = e.mem.u32(t.wrapping_add(LAST));
        e.call(GUIDE_TAIL_COPY, &args![position, last, filled, t + 8]);
        let new_size = vector_len(e, t, 0x38).wrapping_add(count);
        if e.mem.u32(t.wrapping_add(FIRST)) != 0 {
            let first = e.mem.u32(t.wrapping_add(FIRST));
            let last = e.mem.u32(t.wrapping_add(LAST));
            e.call(GUIDE_DESTROY_RANGE, &args![this, first, last]);
            e.call(OPERATOR_DELETE, &args![first]);
        }
        e.mem.set_u32(
            t.wrapping_add(END),
            capacity.wrapping_mul(0x38).wrapping_add(storage),
        );
        e.mem.set_u32(
            t.wrapping_add(LAST),
            new_size.wrapping_mul(0x38).wrapping_add(storage),
        );
        e.mem.set_u32(t.wrapping_add(FIRST), storage);
        return;
    }
    let after = (e.mem.u32(t.wrapping_add(LAST)).wrapping_sub(position) as i32 / 0x38) as u32;
    e.with_stack(0x38, |e, temporary| {
        let temp = temporary.addr();
        e.call(GUIDE_COPY_CONSTRUCT, &args![temp, value]);
        if after < count {
            // Fewer elements follow the position than are inserted.
            let last = e.mem.u32(t.wrapping_add(LAST));
            e.call(
                GUIDE_RELOCATE_COPY,
                &args![
                    position,
                    last,
                    count.wrapping_mul(0x38).wrapping_add(position),
                    t + 8
                ],
            );
            let last = e.mem.u32(t.wrapping_add(LAST));
            let surplus = count.wrapping_sub((last.wrapping_sub(position) as i32 / 0x38) as u32);
            e.call(GUIDE_FILL, &args![last, surplus, temp, t + 8, 0u32, 0u32]);
            let end = count
                .wrapping_mul(0x38)
                .wrapping_add(e.mem.u32(t.wrapping_add(LAST)));
            e.mem.set_u32(t.wrapping_add(LAST), end);
            let stop = e
                .mem
                .u32(t.wrapping_add(LAST))
                .wrapping_sub(count.wrapping_mul(0x38));
            let mut element = position;
            while element != stop {
                e.call(GUIDE_ASSIGN, &args![element, temp]);
                element = element.wrapping_add(0x38);
            }
            e.call(VERTEX_VECTOR_TIDY, &args![temp]);
            typed_call!(
                FAMILY,
                0x00b3_9460,
                super::idvspline_vector::vector_proxy_delete(e, Ptr::new(temp))
            );
        } else {
            let last = e.mem.u32(t.wrapping_add(LAST));
            let tail = last.wrapping_sub(count.wrapping_mul(0x38));
            let end = e
                .call(GUIDE_TAIL_COPY, &args![tail, last, last, t + 8])
                .u32();
            e.mem.set_u32(t.wrapping_add(LAST), end);
            e.call(GUIDE_MOVE_UP, &args![position, tail, last]);
            let stop = count.wrapping_mul(0x38).wrapping_add(position);
            let mut element = position;
            while element != stop {
                e.call(GUIDE_ASSIGN, &args![element, temp]);
                element = element.wrapping_add(0x38);
            }
            e.call(VERTEX_VECTOR_TIDY, &args![temp]);
            let proxy = e.mem.u32(temp);
            e.call(OPERATOR_DELETE, &args![proxy]);
        }
    });
}

// Typed from 00b1f460
/// The checked insert of one guide vector before the iterator (`proxy`, `position`) of the
/// guide-lod vector (0x18-byte elements; the engine map gives it no name): inserts with
/// `00b20ce0` and writes to `out` the iterator at the same index afterwards (advanced with
/// `00b16890`). Returns `out`.
pub fn insert_guide_lod(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    proxy: u32,
    position: u32,
    value: Ptr,
) -> Ptr {
    let index = checked_index(e, this, proxy, position, 0x18);
    e.call(INSERT_GUIDE_LOD, &args![this, proxy, position, 1u32, value]);
    write_advanced_iterator(e, this, out, index, ADVANCE_GUIDE_LOD)
}

// Typed from 00b1f650
/// Tidies the guide-lod vector (0x18-byte elements; the engine map gives it no name): when it
/// has storage, destroys the elements (`00b20c30`: first, last) and frees the storage, then
/// zeroes the first, last and end pointers.
pub fn tidy_guide_lod(e: &mut Engine, this: Ptr) {
    let base = this.addr();
    if e.mem.u32(base.wrapping_add(FIRST)) != 0 {
        let first = e.mem.u32(base.wrapping_add(FIRST));
        let last = e.mem.u32(base.wrapping_add(LAST));
        e.call(GUIDE_LOD_DESTROY_RANGE, &args![this, first, last]);
        let storage = e.mem.u32(base.wrapping_add(FIRST));
        e.call(OPERATOR_DELETE, &args![storage]);
    }
    e.mem.set_u32(base.wrapping_add(FIRST), 0);
    e.mem.set_u32(base.wrapping_add(LAST), 0);
    e.mem.set_u32(base.wrapping_add(END), 0);
}

// Typed from 00b1f6d0
/// The checked insert of one texture before the iterator (`proxy`, `position`) of the texture
/// vector (0x2C-byte elements; the engine map gives it no name): inserts with `00b21560` and
/// writes to `out` the iterator at the same index afterwards (advanced with `00b23520`).
/// Returns `out`.
pub fn insert_texture(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    proxy: u32,
    position: u32,
    value: Ptr,
) -> Ptr {
    let index = checked_index(e, this, proxy, position, 0x2C);
    e.call(INSERT_TEXTURE, &args![this, proxy, position, 1u32, value]);
    write_advanced_iterator(e, this, out, index, ADVANCE_TEXTURE)
}

// Typed from 00b1f800
/// The erase of the range [`first_position`, `last_position`) of the texture vector (the engine
/// map gives it no name; the proxy arguments are not read): the iterators of both positions
/// are built with the vector's own proxy and, when they differ (`00b16830`), the elements after
/// the range are moved down (`00b23830`), the vacated tail's strings destroyed (`_Tidy(1, 0)`)
/// and the vector shortened. `out` receives the iterator at `first_position`. Returns `out`.
pub fn erase_texture_range(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    _unused_2: u32,
    first_position: u32,
    _unused_4: u32,
    last_position: u32,
) -> Ptr {
    let base = this.addr();
    let first_proxy = checked_iterator(e, base, first_position);
    let last_proxy = checked_iterator(e, base, last_position);
    e.with_stack(0x10, |e, frame| {
        let first = frame.addr();
        let last = frame.addr() + 8;
        e.mem.set_u32(first, first_proxy);
        e.mem.set_u32(first.wrapping_add(4), first_position);
        e.mem.set_u32(last, last_proxy);
        e.mem.set_u32(last.wrapping_add(4), last_position);
        if e.call(ITERATORS_DIFFER, &args![first, last]).bool() {
            let end = e.mem.u32(base.wrapping_add(LAST));
            let new_end = e
                .call(
                    TEXTURE_MOVE_DOWN,
                    &args![last_position, end, first_position],
                )
                .u32();
            let old_end = e.mem.u32(base.wrapping_add(LAST));
            let mut element = new_end;
            while element != old_end {
                e.call(STRING_TIDY, &args![element, 1u32, 0u32]);
                // `XOR EDX,EDX; AND EDX,1`: the delete flag is the constant 0.
                element = element.wrapping_add(0x2C);
            }
            e.mem.set_u32(base.wrapping_add(LAST), new_end);
        }
        let (proxy, position) = iterator_words(e, first);
        e.mem.set_u32(out.addr(), proxy);
        e.mem.set_u32(out.addr().wrapping_add(4), position);
    });
    out
}

// Typed from 00b1f920
/// The storage reservation of the texture vector (the engine map gives it no name; `_Buy`):
/// clears the first, last and end pointers; a count of zero returns false; a count above the
/// maximum (`0x5D1745D` elements) raises the length error (`00b0fb80`); otherwise it allocates
/// `count` elements (`00b23b50`) and sets first, last and end (`count * 0x2C` further).
/// Returns true unless the count was zero.
pub fn reserve_textures(e: &mut Engine, this: Ptr, count: u32) -> bool {
    let base = this.addr();
    e.mem.set_u32(base.wrapping_add(FIRST), 0);
    e.mem.set_u32(base.wrapping_add(LAST), 0);
    e.mem.set_u32(base.wrapping_add(END), 0);
    if count == 0 {
        return false;
    }
    // The maximum element count, `0xFFFFFFFF / 0x2C` (at least one).
    let limit = TEXTURE_LIMIT.max(1);
    if limit < count {
        e.call(LENGTH_ERROR, &args![]);
        return true;
    }
    let storage = e.call(ALLOCATE_TEXTURES, &args![count, 0u32]).u32();
    e.mem.set_u32(base.wrapping_add(FIRST), storage);
    e.mem.set_u32(base.wrapping_add(LAST), storage);
    e.mem.set_u32(
        base.wrapping_add(END),
        count.wrapping_mul(0x2C).wrapping_add(storage),
    );
    true
}

// Typed from 00b1f9e0
/// Tidies the texture vector (the engine map gives it no name): when it has storage, destroys
/// the file-name string of each element (`_Tidy(1, 0)`) and frees the storage, then zeroes the
/// first, last and end pointers.
pub fn tidy_textures(e: &mut Engine, this: Ptr) {
    let base = this.addr();
    if e.mem.u32(base.wrapping_add(FIRST)) != 0 {
        let first = e.mem.u32(base.wrapping_add(FIRST));
        let last = e.mem.u32(base.wrapping_add(LAST));
        let mut element = first;
        while element != last {
            e.call(STRING_TIDY, &args![element, 1u32, 0u32]);
            // `XOR EAX,EAX; AND EAX,1`: the delete flag is the constant 0.
            element = element.wrapping_add(0x2C);
        }
        let storage = e.mem.u32(base.wrapping_add(FIRST));
        e.call(OPERATOR_DELETE, &args![storage]);
    }
    e.mem.set_u32(base.wrapping_add(FIRST), 0);
    e.mem.set_u32(base.wrapping_add(LAST), 0);
    e.mem.set_u32(base.wrapping_add(END), 0);
}

// Typed from 00b1ff00
/// The difference of two checked iterators of the guide vector (the engine map gives it no
/// name; `this` and `other` are the iterators, proxy at `+0`, position at `+4`): both must have
/// the same non-null proxy (otherwise the invalid-parameter path); the result is the position
/// difference over 0x38.
pub fn iterator_difference(e: &mut Engine, this: Ptr, other: Ptr) -> i32 {
    let proxy = e.mem.u32(this.addr());
    if proxy == 0 || proxy != e.mem.u32(other.addr()) {
        e.call(INVALID_PARAMETER, &args![]);
    }
    let bytes = e
        .mem
        .u32(this.addr().wrapping_add(4))
        .wrapping_sub(e.mem.u32(other.addr().wrapping_add(4))) as i32;
    bytes / 0x38
}
