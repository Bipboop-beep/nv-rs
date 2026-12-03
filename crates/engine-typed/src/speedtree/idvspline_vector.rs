//! SpeedTree's `std::vector<CVec>` (and the `std::vector<float>` helpers beside it) of the Xbox PDB
//! unit `SpeedTree/idvspline`, native: the destructor, `push_back`, `resize`, the one-element and
//! `n`-element inserts, `_Tidy`, the range copy-constructs and `_Uninit_fill_n`.
//!
//! **Threads.** Tree geometry is built on the loaders' task threads and on main (see [`super`]):
//! [`engine_core::typed::Threads::Both`]. This code does no floating-point maths.
//!
//! The PC `std::vector` is 0x18 bytes: the iterator-debugging proxy at `+0`, the first, last and
//! end pointers at `+0xc`, `+0x10`, `+0x14`.

use super::branch::{INVALID_PARAMETER, OPERATOR_DELETE};
use super::FAMILY;
use engine_core::ptr::Ptr;
use engine_core::{args, typed_call, Engine};

/// A `std::vector`'s first, last and end pointers.
const FIRST: u32 = 0x0c;
const LAST: u32 = 0x10;
const END: u32 = 0x14;

/// The vector's capacity-growth helper (`00b0fb80`): the `length_error` throw for a too long
/// vector.
const VECTOR_LENGTH_ERROR: u32 = 0x00b0_fb80;
/// The vector allocator's `allocate(count, hint)` (`00b23aa0`).
const VECTOR_ALLOCATE: u32 = 0x00b2_3aa0;
/// The vector iterator's `operator+=` (`00b16890`).
const ITERATOR_ADVANCE: u32 = 0x00b1_6890;
/// The vector's `erase(first, last)` of `CVec`s (`00b1ffd0`).
const VECTOR_CVEC_ERASE: u32 = 0x00b1_ffd0;
/// `CVec`'s empty destructor (`00aa7830`).
const TRIVIAL_DESTRUCTOR: u32 = 0x00aa_7830;
/// `std::_Uninit_copy(first, last, dest, allocator, tag, tag)` (`00b25a90`).
const UNINIT_COPY: u32 = 0x00b2_5a90;
/// `std::copy_backward(first, last, dest_last)` (`00b16a10`).
const COPY_BACKWARD: u32 = 0x00b1_6a10;

/// The largest element count of a `vector<CVec>` (the allocator's maximum for 0x18-byte elements).
const CVEC_MAX_COUNT: u32 = 0x0aaa_aaaa;
/// The scalar-deleting-destructor flag the exe folds to 0 where an inlined destructor could free
/// its object.
const DESTRUCTOR_FREES: bool = false;

/// The element count of the vector at `vector`: `(last - first) / 0x18`, by the signed division
/// the exe does.
fn element_count(e: &Engine, vector: u32) -> i32 {
    let first = e.mem.u32(vector.wrapping_add(FIRST));
    let last = e.mem.u32(vector.wrapping_add(LAST));
    (last.wrapping_sub(first) as i32) / 0x18
}

/// The debug iterator check: the invalid-parameter handler runs when the vector is null or
/// `position` is outside `[first, last]`.
fn check_position(e: &mut Engine, vector: u32, position: u32) {
    let first = e.mem.u32(vector.wrapping_add(FIRST));
    let last = e.mem.u32(vector.wrapping_add(LAST));
    if vector == 0 || first > position || position > last {
        e.call(INVALID_PARAMETER, &args![]);
    }
}

/// Copies the six words of a `CVec` from `from` to `to`.
fn copy_cvec(e: &mut Engine, from: u32, to: u32) {
    for i in 0..6 {
        let word = e.mem.u32(from.wrapping_add(4 * i));
        e.mem.set_u32(to.wrapping_add(4 * i), word);
    }
}

/// A `CVec` passed by value: its six words.
#[derive(Clone, Copy)]
pub struct CVecArg(pub(crate) [u32; 6]);

impl engine_core::abi::Arg for CVecArg {
    const WORDS: usize = 6;
    fn take(words: &[u32], i: &mut usize) -> Self {
        let mut value = [0u32; 6];
        for word in value.iter_mut() {
            *word = u32::take(words, i);
        }
        CVecArg(value)
    }
    fn put(self, out: &mut Vec<u32>) {
        out.extend_from_slice(&self.0);
    }
}

// Typed from 00b39090
/// `std::vector<CVec>::~vector`: tidies the vector, then frees its container proxy.
pub fn cvec_vector_destruct(e: &mut Engine, this: Ptr) {
    typed_call!(FAMILY, 0x00b3_97f0, cvec_vector_tidy(e, this));
    let proxy = e.mem.u32(this.addr());
    e.call(OPERATOR_DELETE, &args![proxy]);
}

// Typed from 00b39100
/// `std::vector<CVec>::push_back(const CVec&)`: with room left (size below the capacity; a vector
/// without a buffer has capacity 0) the value is filled in at the end and the end advanced;
/// otherwise the insert at the end reallocates.
pub fn cvec_vector_push_back(e: &mut Engine, this: Ptr, value: Ptr) {
    let vector = this.addr();
    let size = element_count(e, vector) as u32;
    let capacity = if e.mem.u32(vector.wrapping_add(FIRST)) == 0 {
        0
    } else {
        let first = e.mem.u32(vector.wrapping_add(FIRST));
        let end = e.mem.u32(vector.wrapping_add(END));
        ((end.wrapping_sub(first) as i32) / 0x18) as u32
    };
    if size < capacity {
        let end = e.mem.u32(vector.wrapping_add(LAST));
        typed_call!(
            FAMILY,
            0x00b3_b5f0,
            cvec_uninit_fill_n(e, end, 1u32, value, vector.wrapping_add(8), 0u32, 0u32)
        );
        e.mem
            .set_u32(vector.wrapping_add(LAST), end.wrapping_add(0x18));
    } else {
        let end = e.mem.u32(vector.wrapping_add(LAST));
        check_position(e, vector, end);
        let proxy = e.mem.u32(vector);
        // The exe's frame (`SUB ESP,0x60` under `EBP`): the returned iterator at +0x48.
        e.with_stack(0x60, |e, frame| {
            let out = frame.addr() + 0x48;
            typed_call!(
                FAMILY,
                0x00b3_96c0,
                cvec_vector_insert_one(e, this, Ptr::new(out), proxy, end, value)
            );
        });
    }
}

// Typed from 00b39460
/// Frees the container proxy at the start of the object.
pub fn vector_proxy_delete(e: &mut Engine, this: Ptr) {
    let proxy = e.mem.u32(this.addr());
    e.call(OPERATOR_DELETE, &args![proxy]);
}

// Typed from 00b39490
/// `std::vector<CVec>::resize(new_size, value)` (`value` by value, destroyed at the end): grows
/// with copies of `value` (insert at the end) or erases the elements from `new_size` on. The sizes
/// are compared as unsigned numbers.
pub fn cvec_vector_resize(e: &mut Engine, this: Ptr, new_size: u32, value: CVecArg) {
    // The exe's frame: 0xc8 bytes below `EBP`, then the saved `EBP`, the return address,
    // `new_size` (+0xd0) and the by-value `CVec` (+0xd4). The advanced iterator is at +0x68 and
    // the erase result at +0x7c.
    e.with_stack(0xec, |e, frame| {
        let frame = frame.addr();
        let vector = this.addr();
        e.mem.set_u32(frame + 0xd0, new_size);
        let copy = frame + 0xd4;
        for (i, word) in (0u32..).zip(value.0.iter()) {
            e.mem.set_u32(copy + 4 * i, *word);
        }
        if (element_count(e, vector) as u32) < new_size {
            let last = e.mem.u32(vector.wrapping_add(LAST));
            check_position(e, vector, last);
            let proxy = e.mem.u32(vector);
            let missing = new_size.wrapping_sub(element_count(e, vector) as u32);
            typed_call!(
                FAMILY,
                0x00b3_a0d0,
                cvec_vector_insert_n(e, this, proxy, last, missing, Ptr::new(copy))
            );
        } else if new_size < element_count(e, vector) as u32 {
            let last = e.mem.u32(vector.wrapping_add(LAST));
            check_position(e, vector, last);
            let last_proxy = e.mem.u32(vector);
            let first = e.mem.u32(vector.wrapping_add(FIRST));
            check_position(e, vector, first);
            let first_proxy = e.mem.u32(vector);
            let iterator = frame + 0x68;
            e.mem.set_u32(iterator, first_proxy);
            e.mem.set_u32(iterator + 4, first);
            e.call(ITERATOR_ADVANCE, &args![iterator, new_size]);
            let erase_proxy = e.mem.u32(iterator);
            let erase_position = e.mem.u32(iterator + 4);
            let result = frame + 0x7c;
            e.call(
                VECTOR_CVEC_ERASE,
                &args![this, result, erase_proxy, erase_position, last_proxy, last],
            );
        }
        e.call(TRIVIAL_DESTRUCTOR, &args![copy]);
    });
}

// Typed from 00b396c0
/// `std::vector<CVec>::insert(position, value)`: remembers the offset of `position` from the
/// first element (0 for an empty vector; the iterators are checked), inserts one copy of `value`
/// there (which may reallocate) and writes the iterator for the same offset in the new buffer to
/// `out`. Returns `out`.
pub fn cvec_vector_insert_one(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    proxy: u32,
    position: u32,
    value: Ptr,
) -> Ptr {
    let vector = this.addr();
    let offset = if element_count(e, vector) == 0 {
        0
    } else {
        let first = e.mem.u32(vector.wrapping_add(FIRST));
        check_position(e, vector, first);
        let own_proxy = e.mem.u32(vector);
        if proxy == 0 || proxy != own_proxy {
            e.call(INVALID_PARAMETER, &args![]);
        }
        (position.wrapping_sub(first) as i32) / 0x18
    };
    typed_call!(
        FAMILY,
        0x00b3_a0d0,
        cvec_vector_insert_n(e, this, proxy, position, 1u32, value)
    );
    let first = e.mem.u32(vector.wrapping_add(FIRST));
    check_position(e, vector, first);
    // The exe's frame (`SUB ESP,0x34` under `EBP`): the iterator at +0x10.
    e.with_stack(0x34, |e, frame| {
        let iterator = frame.addr() + 0x10;
        e.mem.set_u32(iterator, e.mem.u32(vector));
        e.mem.set_u32(iterator + 4, first);
        e.call(ITERATOR_ADVANCE, &args![iterator, offset]);
        let proxy = e.mem.u32(iterator);
        let position = e.mem.u32(iterator + 4);
        e.mem.set_u32(out.addr(), proxy);
        e.mem.set_u32(out.addr() + 4, position);
    });
    out
}

// Typed from 00b397f0
/// `std::vector<CVec>::_Tidy`: when there is a buffer, runs the (empty) element destructor over
/// `first..last` and frees the buffer; then clears the three pointers.
pub fn cvec_vector_tidy(e: &mut Engine, this: Ptr) {
    let vector = this.addr();
    if e.mem.u32(vector.wrapping_add(FIRST)) != 0 {
        let last = e.mem.u32(vector.wrapping_add(LAST));
        let mut element = e.mem.u32(vector.wrapping_add(FIRST));
        while element != last {
            e.call(TRIVIAL_DESTRUCTOR, &args![element]);
            if DESTRUCTOR_FREES {
                e.call(OPERATOR_DELETE, &args![element]);
            }
            element = element.wrapping_add(0x18);
        }
        let buffer = e.mem.u32(vector.wrapping_add(FIRST));
        e.call(OPERATOR_DELETE, &args![buffer]);
    }
    e.mem.set_u32(vector.wrapping_add(FIRST), 0);
    e.mem.set_u32(vector.wrapping_add(LAST), 0);
    e.mem.set_u32(vector.wrapping_add(END), 0);
}

// Typed from 00b3a0d0
/// `std::vector<CVec>::_Insert_n(where, count, value)`. Nothing happens for a count of 0; a count
/// above the room left reports a length error. Without room for the new size the buffer is
/// replaced by one of at least 1.5 times the capacity: the head is copied, `count` copies of
/// `value` are filled in, the tail is copied and the old buffer freed. With room, the tail moves
/// up by `count` elements: when the tail is shorter than `count` the gap beyond the old end is
/// filled with copies of `value` first, and the elements from `where` to the old end are then
/// overwritten with `value`.
pub fn cvec_vector_insert_n(
    e: &mut Engine,
    this: Ptr,
    _proxy: u32,
    position: u32,
    count: u32,
    value: Ptr,
) {
    let vector = this.addr();
    let first = e.mem.u32(vector.wrapping_add(FIRST));
    let capacity = if first == 0 {
        0
    } else {
        ((e.mem.u32(vector.wrapping_add(END)).wrapping_sub(first)) as i32 / 0x18) as u32
    };
    if count == 0 {
        return;
    }
    let size = element_count(e, vector) as u32;
    if CVEC_MAX_COUNT.wrapping_sub(size) < count {
        e.call(VECTOR_LENGTH_ERROR, &args![]);
        return;
    }
    let needed = size.wrapping_add(count);
    if capacity < needed {
        let half = capacity >> 1;
        let mut new_capacity = if CVEC_MAX_COUNT.wrapping_sub(half) < capacity {
            0
        } else {
            capacity.wrapping_add(half)
        };
        if new_capacity < needed {
            new_capacity = needed;
        }
        let buffer = e.call(VECTOR_ALLOCATE, &args![new_capacity, 0u32]).u32();
        let first = e.mem.u32(vector.wrapping_add(FIRST));
        let head_end = typed_call!(
            FAMILY,
            0x00b3_b5a0,
            cvec_range_copy(e, first, position, buffer, vector.wrapping_add(8))
        );
        typed_call!(
            FAMILY,
            0x00b3_b5f0,
            cvec_uninit_fill_n(
                e,
                head_end,
                count,
                value,
                vector.wrapping_add(8),
                0u32,
                0u32
            )
        );
        let tail_start = head_end.wrapping_add(count.wrapping_mul(0x18));
        let last = e.mem.u32(vector.wrapping_add(LAST));
        typed_call!(
            FAMILY,
            0x00b3_b5a0,
            cvec_range_copy(e, position, last, tail_start, vector.wrapping_add(8))
        );
        let new_size = (element_count(e, vector) as u32).wrapping_add(count);
        if e.mem.u32(vector.wrapping_add(FIRST)) != 0 {
            let last = e.mem.u32(vector.wrapping_add(LAST));
            let mut element = e.mem.u32(vector.wrapping_add(FIRST));
            while element != last {
                e.call(TRIVIAL_DESTRUCTOR, &args![element]);
                if DESTRUCTOR_FREES {
                    e.call(OPERATOR_DELETE, &args![element]);
                }
                element = element.wrapping_add(0x18);
            }
            let old_buffer = e.mem.u32(vector.wrapping_add(FIRST));
            e.call(OPERATOR_DELETE, &args![old_buffer]);
        }
        e.mem.set_u32(
            vector.wrapping_add(END),
            new_capacity.wrapping_mul(0x18).wrapping_add(buffer),
        );
        e.mem.set_u32(
            vector.wrapping_add(LAST),
            new_size.wrapping_mul(0x18).wrapping_add(buffer),
        );
        e.mem.set_u32(vector.wrapping_add(FIRST), buffer);
        return;
    }
    let last = e.mem.u32(vector.wrapping_add(LAST));
    let tail = (last.wrapping_sub(position) as i32 / 0x18) as u32;
    // The exe's frame: 0x258 bytes. The copy of `value` is at +0x224 when the tail is shorter
    // than `count`, else at +0x208.
    e.with_stack(0x258, |e, frame| {
        let local = frame.addr() + if tail < count { 0x224 } else { 0x208 };
        copy_cvec(e, value.addr(), local);
        let span = count.wrapping_mul(0x18);
        if tail < count {
            typed_call!(
                FAMILY,
                0x00b3_b6f0,
                cvec_range_copy_alias(
                    e,
                    position,
                    last,
                    position.wrapping_add(span),
                    vector.wrapping_add(8)
                )
            );
            let tail =
                (e.mem.u32(vector.wrapping_add(LAST)).wrapping_sub(position) as i32 / 0x18) as u32;
            let missing = count.wrapping_sub(tail);
            let old_last = e.mem.u32(vector.wrapping_add(LAST));
            typed_call!(
                FAMILY,
                0x00b3_b5f0,
                cvec_uninit_fill_n(
                    e,
                    old_last,
                    missing,
                    Ptr::new(local),
                    vector.wrapping_add(8),
                    0u32,
                    0u32
                )
            );
            let grown = span.wrapping_add(e.mem.u32(vector.wrapping_add(LAST)));
            e.mem.set_u32(vector.wrapping_add(LAST), grown);
            let end = e.mem.u32(vector.wrapping_add(LAST)).wrapping_sub(span);
            let mut element = position;
            while element != end {
                copy_cvec(e, local, element);
                element = element.wrapping_add(0x18);
            }
        } else {
            let moved_from = last.wrapping_sub(span);
            let current_last = e.mem.u32(vector.wrapping_add(LAST));
            let new_last = typed_call!(
                FAMILY,
                0x00b3_b6f0,
                cvec_range_copy_alias(e, moved_from, last, current_last, vector.wrapping_add(8))
            );
            e.mem.set_u32(vector.wrapping_add(LAST), new_last);
            e.call(COPY_BACKWARD, &args![position, moved_from, last]);
            let end = span.wrapping_add(position);
            let mut element = position;
            while element != end {
                copy_cvec(e, local, element);
                element = element.wrapping_add(0x18);
            }
        }
        e.call(TRIVIAL_DESTRUCTOR, &args![local]);
    });
}

// Typed from 00b3b5a0
/// The `CVec` range copy-construct: forwards `first`, `last`, `dest` and the allocator to
/// `_Uninit_copy` with the two allocator tag bytes (0 here). Returns the end of the copy.
pub fn cvec_range_copy(e: &mut Engine, first: u32, last: u32, dest: u32, allocator: u32) -> u32 {
    e.call(
        UNINIT_COPY,
        &args![first, last, dest, allocator, 0u32, 0u32],
    )
    .u32()
}

// Typed from 00b3b5f0
/// `std::_Uninit_fill_n` for `CVec`: copy-constructs `count` copies of `*value` at `dest`, 0x18
/// bytes apart; a null destination is skipped. The allocator and the two tag bytes are not read.
pub fn cvec_uninit_fill_n(
    e: &mut Engine,
    dest: u32,
    count: u32,
    value: Ptr,
    _allocator: u32,
    _first_tag: u32,
    _second_tag: u32,
) {
    let mut dest = dest;
    let mut count = count;
    while count != 0 {
        if dest != 0 {
            copy_cvec(e, value.addr(), dest);
        }
        count = count.wrapping_sub(1);
        dest = dest.wrapping_add(0x18);
    }
}

// Typed from 00b3b6f0
/// The same range copy-construct as `00b3b5a0`, built from a deeper chain of forwarding helpers:
/// forwards `first`, `last`, `dest` and the allocator to `_Uninit_copy` and returns its result.
pub fn cvec_range_copy_alias(
    e: &mut Engine,
    first: u32,
    last: u32,
    dest: u32,
    allocator: u32,
) -> u32 {
    e.call(
        UNINIT_COPY,
        &args![first, last, dest, allocator, 0u32, 0u32],
    )
    .u32()
}
