//! SpeedTree's checked-iterator (VC9 debug) `std::vector` instantiations for 16-bit elements
//! (`std::vector<unsigned short>`, the strips of `CIndexedGeometry`) and 32-bit elements
//! (`std::vector<word>`), of the Xbox PDB unit `SpeedTree/run_00b32410`, native: the push,
//! clear, insert, erase, resize, buy, tidy, destructor, copy constructor, assignment, swap,
//! iterator advance and the fill/copy helpers beside them.
//!
//! **Threads.** Tree geometry is built on the loaders' task threads and on main (see [`super`]):
//! [`engine_core::typed::Threads::Both`]. This code does no floating-point maths.
//!
//! The PC `std::vector` is 0x18 bytes: the iterator-debugging proxy at `+0`, the first, last and
//! end pointers at `+0xc`, `+0x10`, `+0x14`.

use super::branch::{
    checked_iterator, vector_len, INVALID_PARAMETER, OPERATOR_DELETE, OPERATOR_NEW,
};
use super::FAMILY;
use engine_core::ptr::Ptr;
use engine_core::{args, typed_call, Engine};

/// A `std::vector`'s first, last and end pointers.
const FIRST: u32 = 0x0c;
const LAST: u32 = 0x10;
const END: u32 = 0x14;

/// `00b0fb80`: the `std::vector` length error (throws; does not return).
const LENGTH_ERROR: u32 = 0x00b0_fb80;
/// `00ec7ce3`: `memmove_s(destination, capacity, source, count)` (`cdecl`).
const MEMMOVE_S: u32 = 0x00ec_7ce3;
/// `0044d670`: the proxy allocator `allocate(1, 0)` (`cdecl`).
const ALLOCATE_PROXY: u32 = 0x0044_d670;
/// `00b16830`: whether two checked iterators differ (`thiscall`, `this` = the first iterator
/// pair, the second pair's address).
const ITERATORS_DIFFER: u32 = 0x00b1_6830;
/// `00b2e330`: advances an iterator of a 32-bit element vector by a count (`thiscall`).
const ADVANCE_WORD_ITERATOR: u32 = 0x00b2_e330;
/// `00ac1000`: the same advance, as the one-element insert calls it (`thiscall`).
const ADVANCE_WORD_ITERATOR_INSERT: u32 = 0x00ac_1000;
/// `00b16070`: the insertion of `count` copies into a 32-bit element vector (`thiscall`: the
/// vector, the iterator's proxy and position, the count, the address of the value).
const WORD_INSERT_N: u32 = 0x00b1_6070;
/// `00abc320`: the same insertion as the one-element insert calls it.
const WORD_INSERT_N_ONE: u32 = 0x00ab_c320;
/// `00b42e50`: the copy of `[first, last)` to `dest`, returning the end (`cdecl`), of a 32-bit
/// element vector.
const WORD_COPY: u32 = 0x00b4_2e50;
/// `00b24960`: the checked uninitialised copy of a 32-bit element vector (`cdecl`, six words).
const WORD_UNINIT_COPY_CHECKED: u32 = 0x00b2_4960;
/// `00b17e90`, `00b17f50`, `00b177e0`: the 32-bit element vector's buy, tidy and uninitialised
/// copy.
const WORD_BUY: u32 = 0x00b1_7e90;
const WORD_TIDY: u32 = 0x00b1_7f50;
const WORD_UNINIT_COPY: u32 = 0x00b1_77e0;
/// `00b32350`: `clear` of a 32-bit element vector.
const WORD_CLEAR: u32 = 0x00b3_2350;
/// `00b20ba0`: the container proxy constructor (`thiscall`, `this` = the vector, one word, the
/// empty allocator).
const PROXY_CONSTRUCT: u32 = 0x00b2_0ba0;
/// `00ec78f1` (the exception base constructor), the `std::bad_alloc` vtable and its throw
/// information, and `_CxxThrowException` (`00ec7894`).
const EXCEPTION_FROM_MESSAGE: u32 = 0x00ec_78f1;
const BAD_ALLOC_VTABLE: u32 = 0x0101_76f8;
const BAD_ALLOC_THROW_INFO: u32 = 0x0114_0ef8;
const CXX_THROW_EXCEPTION: u32 = 0x00ec_7894;

/// The most 16-bit elements a vector can hold (`0x7fffffff`, `max_size`).
const SHORT_LIMIT: u32 = 0x7fff_ffff;

/// Which element vector an operation works on: 16-bit or 32-bit elements.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Elem {
    Short,
    Word,
}

impl Elem {
    /// The element size in bytes.
    fn size(self) -> i32 {
        match self {
            Elem::Short => 2,
            Elem::Word => 4,
        }
    }

    /// The element size as the arithmetic shift the compiler uses for a power of two.
    fn shift(self) -> u32 {
        match self {
            Elem::Short => 1,
            Elem::Word => 2,
        }
    }
}

/// The first element pointer (`+0x0C`).
fn first_of(e: &Engine, vector: u32) -> u32 {
    e.mem.u32(vector.wrapping_add(FIRST))
}

/// The last element pointer (`+0x10`).
fn last_of(e: &Engine, vector: u32) -> u32 {
    e.mem.u32(vector.wrapping_add(LAST))
}

/// `(*(vector + field) - first) / size` as the compiler's signed shift or `IDIV`.
fn span(e: &Engine, vector: u32, field: u32, size: i32) -> u32 {
    let bytes = e
        .mem
        .u32(vector.wrapping_add(field))
        .wrapping_sub(first_of(e, vector)) as i32;
    if size.count_ones() == 1 {
        (bytes >> size.trailing_zeros()) as u32
    } else {
        (bytes / size) as u32
    }
}

/// The capacity of a vector: zero without storage, else `(end - first) / size`.
fn capacity_of(e: &Engine, vector: u32, size: i32) -> u32 {
    if first_of(e, vector) == 0 {
        0
    } else {
        span(e, vector, END, size)
    }
}

/// Zeroes the first, last and end pointers.
fn clear_pointers(e: &mut Engine, vector: u32) {
    e.mem.set_u32(vector.wrapping_add(FIRST), 0);
    e.mem.set_u32(vector.wrapping_add(LAST), 0);
    e.mem.set_u32(vector.wrapping_add(END), 0);
}

/// The `std::bad_alloc` throw of the allocators: the exception is built from a pointer to a
/// null message, gets the `bad_alloc` vtable and is thrown (`_CxxThrowException`). Does not
/// return.
fn throw_bad_alloc(e: &mut Engine) -> ! {
    e.with_stack(4, |e, message| {
        e.mem.set_u32(message.addr(), 0);
        e.with_stack(0xc, |e, exception| {
            e.call(EXCEPTION_FROM_MESSAGE, &args![exception, message]);
            e.mem.set_u32(exception.addr(), BAD_ALLOC_VTABLE);
            e.call(CXX_THROW_EXCEPTION, &args![exception, BAD_ALLOC_THROW_INFO]);
        });
    });
    unreachable!("__CxxThrowException does not return (00ec7894)")
}

/// The allocator of `count` elements of `size` bytes: zero takes no allocation, a count whose
/// size does not fit in 32 bits throws `std::bad_alloc`; otherwise `operator new(count * size)`.
fn allocate_elements(e: &mut Engine, count: u32, size: u32) -> u32 {
    if count != 0 && 0xffff_ffffu32 / count < size {
        throw_bad_alloc(e);
    }
    e.call(OPERATOR_NEW, &args![count.wrapping_mul(size)]).u32()
}

/// The copy of a range with `memmove_s` (`destination`, its capacity, the source, the size).
fn move_bytes(e: &mut Engine, destination: u32, source: u32, bytes: u32) {
    e.call(MEMMOVE_S, &args![destination, bytes, source, bytes]);
}

/// Allocates the container proxy and points its first word back at the vector (the pointer
/// stays null when the allocation fails) and stores it in the vector's `+0`.
fn construct_proxy(e: &mut Engine, this: Ptr) {
    let block = e.call(ALLOCATE_PROXY, &args![1u32, 0u32]).u32();
    let proxy = if block != 0 {
        e.mem.set_u32(block, this.addr());
        block
    } else {
        0
    };
    e.mem.set_u32(this.addr(), proxy);
}

/// The checked erase of `[first, last)` in a vector whose elements are `size` bytes: the
/// iterators at both positions are checked; when they differ, the elements after the range are
/// moved down with the copy of `elem` (`last`, the end, `first`; answers the new end) and the end
/// is set to the new end. The iterator at `first` is written to `out`, which is returned.
fn erase_range(e: &mut Engine, this: Ptr, out: Ptr, first: u32, last: u32, elem: Elem) -> Ptr {
    let v = this.addr();
    let first_iterator = [checked_iterator(e, v, first), first];
    let last_iterator = [checked_iterator(e, v, last), last];
    let differ = e.with_stack(0x10, |e, pairs| {
        let first_pair = pairs.addr();
        let last_pair = pairs.addr().wrapping_add(8);
        e.mem.set_u32(first_pair, first_iterator[0]);
        e.mem.set_u32(first_pair.wrapping_add(4), first_iterator[1]);
        e.mem.set_u32(last_pair, last_iterator[0]);
        e.mem.set_u32(last_pair.wrapping_add(4), last_iterator[1]);
        e.call(ITERATORS_DIFFER, &args![first_pair, last_pair])
            .bool()
    });
    if differ {
        let end = last_of(e, v);
        let new_end = match elem {
            Elem::Short => typed_call!(FAMILY, 0x00b3_5c30, fn_00b35c30(e, last, end, first)),
            Elem::Word => e.call(WORD_COPY, &args![last, end, first]).u32(),
        };
        e.mem.set_u32(v.wrapping_add(LAST), new_end);
    }
    e.mem.set_u32(out.addr(), first_iterator[0]);
    e.mem.set_u32(out.addr().wrapping_add(4), first_iterator[1]);
    out
}

/// How an element vector is resized: the element size and the insert (`this`, the end
/// iterator's proxy and position, the count, the address of the value), the iterator advance
/// (the iterator, the count) and the erase (`this`, `out`, four iterator words) it calls.
fn resize_elements(e: &mut Engine, elem: Elem, this: Ptr, new_size: u32, value: u32) {
    let v = this.addr();
    let size = elem.size();
    e.with_stack(4, |e, slot| {
        e.mem.set_u32(slot.addr(), value);
        if vector_len(e, v, size) < new_size {
            let last = last_of(e, v);
            let proxy = checked_iterator(e, v, last);
            let count = new_size.wrapping_sub(vector_len(e, v, size));
            match elem {
                Elem::Short => {
                    typed_call!(
                        FAMILY,
                        0x00b3_4e10,
                        fn_00b34e10(e, this, proxy, last, count, slot.addr())
                    );
                }
                Elem::Word => {
                    e.call(WORD_INSERT_N, &args![this, proxy, last, count, slot]);
                }
            }
        } else if new_size < vector_len(e, v, size) {
            let last = last_of(e, v);
            let last_proxy = checked_iterator(e, v, last);
            let first = first_of(e, v);
            let first_proxy = checked_iterator(e, v, first);
            let advanced = e.with_stack(8, |e, pair| {
                e.mem.set_u32(pair.addr(), first_proxy);
                e.mem.set_u32(pair.addr().wrapping_add(4), first);
                match elem {
                    Elem::Short => {
                        typed_call!(FAMILY, 0x00b3_59d0, fn_00b359d0(e, pair, new_size));
                    }
                    Elem::Word => {
                        e.call(ADVANCE_WORD_ITERATOR, &args![pair, new_size]);
                    }
                }
                (
                    e.mem.u32(pair.addr()),
                    e.mem.u32(pair.addr().wrapping_add(4)),
                )
            });
            e.with_stack(8, |e, out| match elem {
                Elem::Short => {
                    typed_call!(
                        FAMILY,
                        0x00b3_3af0,
                        fn_00b33af0(e, this, out, advanced.0, advanced.1, last_proxy, last)
                    );
                }
                Elem::Word => {
                    typed_call!(
                        FAMILY,
                        0x00b3_35c0,
                        fn_00b335c0(e, this, out, advanced.0, advanced.1, last_proxy, last)
                    );
                }
            });
        }
    });
}

/// The copy constructor of an element vector: constructs the proxy (`00b20ba0`), buys the
/// storage for the other vector's element count (`00b34cd0` for 16-bit, `00b17e90` for 32-bit)
/// and, when it answers true, copies the other vector's elements to it (the iterators at the
/// first and last element as proxy and position words, the destination and the allocator at
/// `this + 8`; answers the end) and sets the end there. Returns `this`.
fn copy_construct_elements(e: &mut Engine, this: Ptr, other: Ptr, elem: Elem) -> Ptr {
    let v = this.addr();
    let o = other.addr();
    e.call(PROXY_CONSTRUCT, &args![this, this]);
    let count = (last_of(e, o).wrapping_sub(first_of(e, o)) as i32 >> elem.shift()) as u32;
    let bought = match elem {
        Elem::Short => typed_call!(FAMILY, 0x00b3_4cd0, fn_00b34cd0(e, this, count)),
        Elem::Word => e.call(WORD_BUY, &args![this, count]).bool(),
    };
    if bought {
        let last = last_of(e, o);
        let last_proxy = checked_iterator(e, o, last);
        let first = first_of(e, o);
        let first_proxy = checked_iterator(e, o, first);
        let destination = first_of(e, v);
        let end = match elem {
            Elem::Short => typed_call!(
                FAMILY,
                0x00b3_62c0,
                fn_00b362c0(
                    e,
                    first_proxy,
                    first,
                    last_proxy,
                    last,
                    destination,
                    v.wrapping_add(8)
                )
            ),
            Elem::Word => e
                .call(
                    WORD_UNINIT_COPY_CHECKED,
                    &args![
                        first_proxy,
                        first,
                        last_proxy,
                        last,
                        destination,
                        v.wrapping_add(8)
                    ],
                )
                .u32(),
        };
        e.mem.set_u32(v.wrapping_add(LAST), end);
    }
    this
}

/// The assignment of an element vector (`operator=`): nothing for itself; an empty source
/// clears the destination; a source longer than the destination either needs more room than
/// the capacity (the old storage is freed, the buy makes the new and the uninitialised copy
/// copies the source into it) or copies the first part over the existing elements and
/// constructs the rest after them; a source no longer than the destination copies over the
/// start and sets the end. Returns `this`.
fn assign_elements(e: &mut Engine, this: Ptr, other: Ptr, elem: Elem) -> Ptr {
    let v = this.addr();
    let o = other.addr();
    if v != o {
        let shift = elem.shift();
        let other_size = (last_of(e, o).wrapping_sub(first_of(e, o)) as i32 >> shift) as u32;
        let size = (last_of(e, v).wrapping_sub(first_of(e, v)) as i32 >> shift) as u32;
        if other_size == 0 {
            match elem {
                Elem::Short => {
                    typed_call!(FAMILY, 0x00b3_2540, fn_00b32540(e, this));
                }
                Elem::Word => {
                    e.call(WORD_CLEAR, &args![this]);
                }
            }
        } else if size < other_size {
            let capacity = if first_of(e, v) == 0 {
                0
            } else {
                (e.mem.u32(v.wrapping_add(END)).wrapping_sub(first_of(e, v)) as i32 >> shift) as u32
            };
            if capacity < other_size {
                if first_of(e, v) != 0 {
                    let block = first_of(e, v);
                    e.call(OPERATOR_DELETE, &args![block]);
                }
                let bought = match elem {
                    Elem::Short => {
                        typed_call!(FAMILY, 0x00b3_4cd0, fn_00b34cd0(e, this, other_size))
                    }
                    Elem::Word => e.call(WORD_BUY, &args![this, other_size]).bool(),
                };
                if bought {
                    let end = match elem {
                        Elem::Short => typed_call!(
                            FAMILY,
                            0x00b3_6ef0,
                            fn_00b36ef0(
                                e,
                                first_of(e, o),
                                last_of(e, o),
                                first_of(e, v),
                                v.wrapping_add(8)
                            )
                        ),
                        Elem::Word => e
                            .call(
                                WORD_UNINIT_COPY,
                                &args![
                                    first_of(e, o),
                                    last_of(e, o),
                                    first_of(e, v),
                                    v.wrapping_add(8)
                                ],
                            )
                            .u32(),
                    };
                    e.mem.set_u32(v.wrapping_add(LAST), end);
                }
            } else {
                let middle = first_of(e, o).wrapping_add(
                    (((last_of(e, v).wrapping_sub(first_of(e, v))) as i32 >> shift) as u32)
                        << shift,
                );
                match elem {
                    Elem::Short => {
                        typed_call!(
                            FAMILY,
                            0x00b3_5c30,
                            fn_00b35c30(e, first_of(e, o), middle, first_of(e, v))
                        );
                    }
                    Elem::Word => {
                        e.call(WORD_COPY, &args![first_of(e, o), middle, first_of(e, v)]);
                    }
                }
                let end = match elem {
                    Elem::Short => typed_call!(
                        FAMILY,
                        0x00b3_6ef0,
                        fn_00b36ef0(e, middle, last_of(e, o), last_of(e, v), v.wrapping_add(8))
                    ),
                    Elem::Word => e
                        .call(
                            WORD_UNINIT_COPY,
                            &args![middle, last_of(e, o), last_of(e, v), v.wrapping_add(8)],
                        )
                        .u32(),
                };
                e.mem.set_u32(v.wrapping_add(LAST), end);
            }
        } else {
            match elem {
                Elem::Short => {
                    typed_call!(
                        FAMILY,
                        0x00b3_5c30,
                        fn_00b35c30(e, first_of(e, o), last_of(e, o), first_of(e, v))
                    );
                }
                Elem::Word => {
                    e.call(
                        WORD_COPY,
                        &args![first_of(e, o), last_of(e, o), first_of(e, v)],
                    );
                }
            }
            let end = first_of(e, v).wrapping_add(other_size << shift);
            e.mem.set_u32(v.wrapping_add(LAST), end);
        }
    }
    this
}

/// Whether the vectors' allocators compare equal, which the compiler folded to a constant
/// (`MOV ECX,1; TEST ECX,ECX`): the elements' storage is then exchanged. The other branch (the
/// elements copied through a temporary) never runs, but it is translated.
const ALLOCATORS_EQUAL: bool = true;

/// Swaps the words at `first` and `second` when they are different addresses.
fn swap_words(e: &mut Engine, first: u32, second: u32) {
    if first != second {
        let a = e.mem.u32(first);
        let b = e.mem.u32(second);
        e.mem.set_u32(first, b);
        e.mem.set_u32(second, a);
    }
}

/// The swap of two element vectors: nothing for the same vector. With equal allocators the
/// proxies are swapped (and then the first words of the two proxy blocks, the owners they
/// record), then the first, last and end pointers. Otherwise the elements are exchanged through
/// a temporary: the same two proxy swaps, a copy of `this` is made, `this` is assigned `other`
/// and `other` the copy, and the temporary is tidied and its proxy freed.
fn swap_elements(e: &mut Engine, this: Ptr, other: Ptr, elem: Elem) {
    let v = this.addr();
    let o = other.addr();
    if v == o {
        return;
    }
    swap_words(e, v, o);
    let theirs = e.mem.u32(o);
    let ours = e.mem.u32(v);
    swap_words(e, ours, theirs);
    if ALLOCATORS_EQUAL {
        for offset in [0x0c, 0x10, 0x14] {
            swap_words(e, v.wrapping_add(offset), o.wrapping_add(offset));
        }
    } else {
        e.with_stack(0x18, |e, temp| {
            match elem {
                Elem::Short => {
                    typed_call!(FAMILY, 0x00b3_57d0, fn_00b357d0(e, temp, this));
                }
                Elem::Word => {
                    typed_call!(FAMILY, 0x00b3_55d0, fn_00b355d0(e, temp, this));
                }
            }
            match elem {
                Elem::Short => {
                    typed_call!(FAMILY, 0x00b3_6600, fn_00b36600(e, this, other));
                }
                Elem::Word => {
                    typed_call!(FAMILY, 0x00b3_6330, fn_00b36330(e, this, other));
                }
            }
            match elem {
                Elem::Short => {
                    typed_call!(FAMILY, 0x00b3_6600, fn_00b36600(e, other, temp));
                }
                Elem::Word => {
                    typed_call!(FAMILY, 0x00b3_6330, fn_00b36330(e, other, temp));
                }
            }
            match elem {
                Elem::Short => typed_call!(FAMILY, 0x00b3_4d90, fn_00b34d90(e, temp)),
                Elem::Word => {
                    e.call(WORD_TIDY, &args![temp]);
                }
            }
            let proxy = e.mem.u32(temp.addr());
            e.call(OPERATOR_DELETE, &args![proxy]);
        });
    }
}

// Typed from 00b32410
/// `std::vector<unsigned short>::push_back`: with spare capacity (fewer elements than the
/// capacity) the element at `value` is stored at the end (`00b36b80`, a count of one) and the
/// end advanced by one element; otherwise the checked insert at the end iterator (`00b339d0`)
/// grows the vector.
pub fn fn_00b32410(e: &mut Engine, this: Ptr, value: u32) {
    let v = this.addr();
    let size = vector_len(e, v, 2);
    let capacity = capacity_of(e, v, 2);
    if size < capacity {
        let end = last_of(e, v);
        typed_call!(FAMILY, 0x00b3_6b80, fn_00b36b80(e, end, 1, value));
        e.mem.set_u32(v.wrapping_add(LAST), end.wrapping_add(2));
    } else {
        let end = last_of(e, v);
        let proxy = checked_iterator(e, v, end);
        e.with_stack(8, |e, out| {
            typed_call!(
                FAMILY,
                0x00b3_39d0,
                fn_00b339d0(e, this, out, proxy, end, value)
            );
        });
    }
}

// Typed from 00b32540
/// `std::vector<unsigned short>::clear`: erases the whole range with `00b33af0`, from the
/// checked iterator at the first element to the one at the last (the last is checked first).
pub fn fn_00b32540(e: &mut Engine, this: Ptr) {
    let v = this.addr();
    let last = last_of(e, v);
    let last_proxy = checked_iterator(e, v, last);
    let first = first_of(e, v);
    let first_proxy = checked_iterator(e, v, first);
    e.with_stack(8, |e, out| {
        typed_call!(
            FAMILY,
            0x00b3_3af0,
            fn_00b33af0(e, this, out, first_proxy, first, last_proxy, last)
        );
    });
}

// Typed from 00b32600
/// The constructor of a 32-bit element vector of `count` copies of the element at `value`:
/// buys the storage (`00b17e90`) and, when it answers true, fills it (`00b35ca0`) and sets the
/// end after the filled elements.
pub fn fn_00b32600(e: &mut Engine, this: Ptr, count: u32, value: u32) {
    let v = this.addr();
    if e.call(WORD_BUY, &args![this, count]).bool() {
        let first = first_of(e, v);
        typed_call!(
            FAMILY,
            0x00b3_5ca0,
            fn_00b35ca0(e, first, count, value, v.wrapping_add(8))
        );
        e.mem.set_u32(
            v.wrapping_add(LAST),
            first.wrapping_add(count.wrapping_mul(4)),
        );
    }
}

// Typed from 00b33240
/// The checked insert of one 32-bit element before the iterator (`proxy`, `position`)
/// (`PUSH_COLOR_SLOW` of `CIndexedGeometry`): remembers the index of the position (0 for an
/// empty vector, otherwise after checking that the iterator belongs to the vector), inserts
/// with `00abc320` (`this`, proxy, position, 1, value), then writes to `out` the iterator
/// (proxy, first element) advanced by that index (`00ac1000`). Returns `out`.
pub fn fn_00b33240(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    proxy: u32,
    position: u32,
    value: u32,
) -> Ptr {
    let v = this.addr();
    let index = if vector_len(e, v, 4) == 0 {
        0
    } else {
        let first = first_of(e, v);
        let iterator_proxy = checked_iterator(e, v, first);
        if proxy == 0 || proxy != iterator_proxy {
            e.call(INVALID_PARAMETER, &args![]);
        }
        (position.wrapping_sub(first) as i32 >> 2) as u32
    };
    e.call(
        WORD_INSERT_N_ONE,
        &args![this, proxy, position, 1u32, value],
    );
    let first = first_of(e, v);
    let first_proxy = checked_iterator(e, v, first);
    e.with_stack(8, |e, iterator| {
        e.mem.set_u32(iterator.addr(), first_proxy);
        e.mem.set_u32(iterator.addr().wrapping_add(4), first);
        e.call(ADVANCE_WORD_ITERATOR_INSERT, &args![iterator, index]);
        let proxy_out = e.mem.u32(iterator.addr());
        let position_out = e.mem.u32(iterator.addr().wrapping_add(4));
        e.mem.set_u32(out.addr(), proxy_out);
        e.mem.set_u32(out.addr().wrapping_add(4), position_out);
    });
    out
}

// Typed from 00b33370
/// The destructor of a 32-bit element vector: tidies it (`00b17f50`) and frees its proxy block.
pub fn fn_00b33370(e: &mut Engine, this: Ptr) {
    e.call(WORD_TIDY, &args![this]);
    let proxy = e.mem.u32(this.addr());
    e.call(OPERATOR_DELETE, &args![proxy]);
}

// Typed from 00b333e0
/// `resize(new_size, value)` of a 32-bit element vector (`GROW_INT_VECTOR` of
/// `CIndexedGeometry`): insert `00b16070`, advance `00b2e330`, erase `00b335c0`.
pub fn fn_00b333e0(e: &mut Engine, this: Ptr, new_size: u32, value: u32) {
    resize_elements(e, Elem::Word, this, new_size, value);
}

// Typed from 00b335c0
/// The checked erase of `[first, last)` from a 32-bit element vector (the iterators' proxy
/// words, at words 2 and 4, are not read): when the iterators differ, the elements after the
/// range are copied down (`00b42e50`: last, the end, first; answers the new end) and the end set
/// there. The iterator at `first` is written to `out`, which is returned.
pub fn fn_00b335c0(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    _unused_2: u32,
    first: u32,
    _unused_4: u32,
    last: u32,
) -> Ptr {
    erase_range(e, this, out, first, last, Elem::Word)
}

// Typed from 00b336a0
/// The default constructor of a 16-bit element vector (`CONSTRUCT_SHORT_VECTOR` of
/// `CIndexedGeometry`): the container proxy, then the buy of zero elements (`00b34cd0`).
/// Returns `this`.
pub fn fn_00b336a0(e: &mut Engine, this: Ptr) -> Ptr {
    construct_proxy(e, this);
    typed_call!(FAMILY, 0x00b3_4cd0, fn_00b34cd0(e, this, 0));
    this
}

// Typed from 00b33780
/// The destructor of a 16-bit element vector: tidies it (`00b34d90`) and frees its proxy
/// block.
pub fn fn_00b33780(e: &mut Engine, this: Ptr) {
    typed_call!(FAMILY, 0x00b3_4d90, fn_00b34d90(e, this));
    let proxy = e.mem.u32(this.addr());
    e.call(OPERATOR_DELETE, &args![proxy]);
}

// Typed from 00b337f0
/// `resize(new_size, value)` of a 16-bit element vector (`GROW_SHORT_VECTOR` of
/// `CIndexedGeometry`): insert `00b34e10`, advance `00b359d0`, erase `00b33af0`.
pub fn fn_00b337f0(e: &mut Engine, this: Ptr, new_size: u32, value: u32) {
    resize_elements(e, Elem::Short, this, new_size, value);
}

// Typed from 00b339d0
/// The checked insert of one 16-bit element before the iterator (`proxy`, `position`):
/// remembers the index of the position (0 for an empty vector, otherwise after checking that
/// the iterator belongs to the vector), inserts with `00b34e10` (`this`, proxy, position, 1,
/// value), then writes to `out` the iterator (proxy, first element) advanced by that index
/// (`00b359d0`). Returns `out`.
pub fn fn_00b339d0(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    proxy: u32,
    position: u32,
    value: u32,
) -> Ptr {
    let v = this.addr();
    let index = if vector_len(e, v, 2) == 0 {
        0
    } else {
        let first = first_of(e, v);
        let iterator_proxy = checked_iterator(e, v, first);
        if proxy == 0 || proxy != iterator_proxy {
            e.call(INVALID_PARAMETER, &args![]);
        }
        (position.wrapping_sub(first) as i32 >> 1) as u32
    };
    typed_call!(
        FAMILY,
        0x00b3_4e10,
        fn_00b34e10(e, this, proxy, position, 1, value)
    );
    let first = first_of(e, v);
    let first_proxy = checked_iterator(e, v, first);
    e.with_stack(8, |e, iterator| {
        e.mem.set_u32(iterator.addr(), first_proxy);
        e.mem.set_u32(iterator.addr().wrapping_add(4), first);
        typed_call!(FAMILY, 0x00b3_59d0, fn_00b359d0(e, iterator, index));
        let proxy_out = e.mem.u32(iterator.addr());
        let position_out = e.mem.u32(iterator.addr().wrapping_add(4));
        e.mem.set_u32(out.addr(), proxy_out);
        e.mem.set_u32(out.addr().wrapping_add(4), position_out);
    });
    out
}

// Typed from 00b33af0
/// The checked erase of `[first, last)` from a 16-bit element vector (the iterators' proxy
/// words, at words 2 and 4, are not read): when the iterators differ, the elements after the
/// range are copied down (`00b35c30`: last, the end, first; answers the new end) and the end set
/// there. The iterator at `first` is written to `out`, which is returned.
pub fn fn_00b33af0(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    _unused_2: u32,
    first: u32,
    _unused_4: u32,
    last: u32,
) -> Ptr {
    erase_range(e, this, out, first, last, Elem::Short)
}

// Typed from 00b34cd0
/// The buy of a 16-bit element vector: clears the three pointers; with a count of zero answers
/// false; a count above `0x7fffffff` raises the length error (`00b0fb80`); otherwise allocates
/// the storage (`00b35f00`), points the first, last and end at it and answers true.
pub fn fn_00b34cd0(e: &mut Engine, this: Ptr, count: u32) -> bool {
    let v = this.addr();
    clear_pointers(e, v);
    if count == 0 {
        return false;
    }
    let limit = SHORT_LIMIT.max(1);
    if limit < count {
        e.call(LENGTH_ERROR, &args![]);
    } else {
        let storage = typed_call!(FAMILY, 0x00b3_5f00, fn_00b35f00(e, count, 0));
        e.mem.set_u32(v.wrapping_add(FIRST), storage);
        e.mem.set_u32(v.wrapping_add(LAST), storage);
        e.mem.set_u32(
            v.wrapping_add(END),
            count.wrapping_mul(2).wrapping_add(storage),
        );
    }
    true
}

// Typed from 00b34d90
/// The tidy of a 16-bit element vector: frees the storage (when there is any) and zeroes the
/// first, last and end pointers.
pub fn fn_00b34d90(e: &mut Engine, this: Ptr) {
    let v = this.addr();
    if first_of(e, v) != 0 {
        let block = first_of(e, v);
        e.call(OPERATOR_DELETE, &args![block]);
    }
    clear_pointers(e, v);
}

// Typed from 00b34e10
/// `_Insert_n` of a 16-bit element vector (the first word, the iterator's proxy, is not read):
/// inserts `count` copies of the element at `value` before `position`. A count of zero does
/// nothing; a result above `0x7fffffff` elements raises the length error (`00b0fb80`). Without
/// room the vector grows to one and a half times its capacity (at least the new size,
/// `00b35f00`): the elements before the position are copied to the new storage (`00b36ef0`),
/// the copies stored (`00b36b80`) and the later elements copied after them, the old storage
/// freed. With room, when fewer elements follow the position than are inserted the tail moves
/// up (`00b36ef0`), copies are stored past the old end (`00b35580`) and the rest of the range
/// filled; otherwise the last `count` elements move past the end (`00b36ef0`), the others up
/// (`00b35e60`) and the range is filled.
pub fn fn_00b34e10(
    e: &mut Engine,
    this: Ptr,
    _unused_1: u32,
    position: u32,
    count: u32,
    value: u32,
) {
    let v = this.addr();
    let mut capacity = capacity_of(e, v, 2);
    if count == 0 {
        return;
    }
    let limit = SHORT_LIMIT.max(1);
    if limit.wrapping_sub(vector_len(e, v, 2)) < count {
        e.call(LENGTH_ERROR, &args![]);
        return;
    }
    if capacity < vector_len(e, v, 2).wrapping_add(count) {
        capacity = if limit.wrapping_sub(capacity >> 1) < capacity {
            0
        } else {
            (capacity >> 1).wrapping_add(capacity)
        };
        if capacity < vector_len(e, v, 2).wrapping_add(count) {
            capacity = vector_len(e, v, 2).wrapping_add(count);
        }
        let storage = typed_call!(FAMILY, 0x00b3_5f00, fn_00b35f00(e, capacity, 0));
        let first = first_of(e, v);
        let moved = typed_call!(
            FAMILY,
            0x00b3_6ef0,
            fn_00b36ef0(e, first, position, storage, v.wrapping_add(8))
        );
        typed_call!(FAMILY, 0x00b3_6b80, fn_00b36b80(e, moved, count, value));
        let filled = moved.wrapping_add(count.wrapping_mul(2));
        let last = last_of(e, v);
        typed_call!(
            FAMILY,
            0x00b3_6ef0,
            fn_00b36ef0(e, position, last, filled, v.wrapping_add(8))
        );
        let new_size = vector_len(e, v, 2).wrapping_add(count);
        if first_of(e, v) != 0 {
            let block = first_of(e, v);
            e.call(OPERATOR_DELETE, &args![block]);
        }
        e.mem.set_u32(
            v.wrapping_add(END),
            storage.wrapping_add(capacity.wrapping_mul(2)),
        );
        e.mem.set_u32(
            v.wrapping_add(LAST),
            storage.wrapping_add(new_size.wrapping_mul(2)),
        );
        e.mem.set_u32(v.wrapping_add(FIRST), storage);
    } else if ((last_of(e, v).wrapping_sub(position) as i32 >> 1) as u32) < count {
        // Fewer elements follow the position than are inserted.
        let element = e.mem.u16(value);
        let last = last_of(e, v);
        typed_call!(
            FAMILY,
            0x00b3_6ef0,
            fn_00b36ef0(
                e,
                position,
                last,
                position.wrapping_add(count.wrapping_mul(2)),
                v.wrapping_add(8)
            )
        );
        e.with_stack(4, |e, slot| {
            e.mem.set_u16(slot.addr(), element);
            let end = last_of(e, v);
            let following = (last_of(e, v).wrapping_sub(position) as i32 >> 1) as u32;
            typed_call!(
                FAMILY,
                0x00b3_5580,
                fn_00b35580(e, this, end, count.wrapping_sub(following), slot.addr())
            );
        });
        let new_end = last_of(e, v).wrapping_add(count.wrapping_mul(2));
        e.mem.set_u32(v.wrapping_add(LAST), new_end);
        let stop = last_of(e, v).wrapping_sub(count.wrapping_mul(2));
        let mut cursor = position;
        while cursor != stop {
            e.mem.set_u16(cursor, element);
            cursor = cursor.wrapping_add(2);
        }
    } else {
        let element = e.mem.u16(value);
        let last = last_of(e, v);
        let tail = last.wrapping_sub(count.wrapping_mul(2));
        let end = typed_call!(
            FAMILY,
            0x00b3_6ef0,
            fn_00b36ef0(e, tail, last, last_of(e, v), v.wrapping_add(8))
        );
        e.mem.set_u32(v.wrapping_add(LAST), end);
        typed_call!(FAMILY, 0x00b3_5e60, fn_00b35e60(e, position, tail, last));
        let stop = position.wrapping_add(count.wrapping_mul(2));
        let mut cursor = position;
        while cursor != stop {
            e.mem.set_u16(cursor, element);
            cursor = cursor.wrapping_add(2);
        }
    }
}

// Typed from 00b35580
/// The fill construction of 16-bit elements (`std::_Uninit_fill_n`; `this`, the empty
/// allocator, is not read): stores `count` copies of the element at `value` at `destination`
/// (`00b36b80`) and answers the address after them.
pub fn fn_00b35580(e: &mut Engine, _this: Ptr, destination: u32, count: u32, value: u32) -> u32 {
    typed_call!(
        FAMILY,
        0x00b3_6b80,
        fn_00b36b80(e, destination, count, value)
    );
    destination.wrapping_add(count.wrapping_mul(2))
}

// Typed from 00b355d0
/// The copy constructor of a 32-bit element vector: see [`copy_construct_elements`] (buy
/// `00b17e90`, copy `00b24960`).
pub fn fn_00b355d0(e: &mut Engine, this: Ptr, other: Ptr) -> Ptr {
    copy_construct_elements(e, this, other, Elem::Word)
}

// Typed from 00b357d0
/// The copy constructor of a 16-bit element vector: see [`copy_construct_elements`] (buy
/// `00b34cd0`, copy `00b362c0`).
pub fn fn_00b357d0(e: &mut Engine, this: Ptr, other: Ptr) -> Ptr {
    copy_construct_elements(e, this, other, Elem::Short)
}

// Typed from 00b359d0
/// Advances a checked iterator of a 16-bit element vector (`this` = the iterator: proxy at
/// `+0`, position at `+4`) by `count` elements: a null proxy takes the invalid-parameter path;
/// so does a new position above the vector's last pointer or (checked separately) below its
/// first. The position is advanced and `this` returned.
pub fn fn_00b359d0(e: &mut Engine, this: Ptr, count: u32) -> Ptr {
    let it = this.addr();
    if e.mem.u32(it) == 0 {
        e.call(INVALID_PARAMETER, &args![]);
    }
    let container = if e.mem.u32(it) != 0 {
        e.mem.u32(e.mem.u32(it))
    } else {
        0
    };
    let target = e
        .mem
        .u32(it.wrapping_add(4))
        .wrapping_add(count.wrapping_mul(2));
    if target > e.mem.u32(container.wrapping_add(LAST)) {
        e.call(INVALID_PARAMETER, &args![]);
    } else {
        let container = if e.mem.u32(it) != 0 {
            e.mem.u32(e.mem.u32(it))
        } else {
            0
        };
        if target < e.mem.u32(container.wrapping_add(FIRST)) {
            e.call(INVALID_PARAMETER, &args![]);
        }
    }
    let position = e
        .mem
        .u32(it.wrapping_add(4))
        .wrapping_add(count.wrapping_mul(2));
    e.mem.set_u32(it.wrapping_add(4), position);
    this
}

// Typed from 00b35c30
/// The copy of the 16-bit elements in `[first, last)` to `dest` (`std::_Copy_opt`): with a
/// positive element count (signed), `memmove_s` (`00ec7ce3`); answers `dest` plus the count.
pub fn fn_00b35c30(e: &mut Engine, first: u32, last: u32, dest: u32) -> u32 {
    let count = last.wrapping_sub(first) as i32 >> 1;
    let end = dest.wrapping_add((count as u32).wrapping_mul(2));
    if count > 0 {
        move_bytes(e, dest, first, (count as u32).wrapping_shl(1));
    }
    end
}

// Typed from 00b35ca0
/// The fill of 32-bit elements (the fourth word, the allocator, is not read): `00b36b10` with
/// `first`, `count` and the address of the value.
pub fn fn_00b35ca0(e: &mut Engine, first: u32, count: u32, value: u32, _unused_3: u32) {
    typed_call!(FAMILY, 0x00b3_6b10, fn_00b36b10(e, first, count, value));
}

// Typed from 00b35e60
/// The backward copy of the 16-bit elements in `[first, last)` to end at `destination_end`
/// (`std::_Copy_backward_opt`): with a positive element count (signed), `memmove_s`
/// (`00ec7ce3`); answers the start of the destination.
pub fn fn_00b35e60(e: &mut Engine, first: u32, last: u32, destination_end: u32) -> u32 {
    let count = last.wrapping_sub(first) as i32 >> 1;
    let start = destination_end.wrapping_sub((count as u32).wrapping_shl(1));
    if count > 0 {
        move_bytes(e, start, first, (count as u32).wrapping_shl(1));
    }
    start
}

// Typed from 00b35f00
/// The allocator of 16-bit elements (`std::allocator<unsigned short>::allocate`; the second
/// word is not read): a count of zero allocates zero bytes; a count above `0x7fffffff` throws
/// `std::bad_alloc`; otherwise `operator new(count * 2)`.
pub fn fn_00b35f00(e: &mut Engine, count: u32, _unused_1: u32) -> u32 {
    allocate_elements(e, count, 2)
}

// Typed from 00b362c0
/// The checked uninitialised copy of 16-bit elements (`std::_Uninit_copy`; the words at 0, 2
/// and 5, the iterator proxies and the allocator, are not read): with an element count
/// (arithmetic shift) that is not zero, `memmove_s` (`00ec7ce3`) from `first` to `dest`;
/// answers `dest` plus the count.
pub fn fn_00b362c0(
    e: &mut Engine,
    _unused_0: u32,
    first: u32,
    _unused_2: u32,
    last: u32,
    dest: u32,
    _unused_5: u32,
) -> u32 {
    let count = last.wrapping_sub(first) as i32 >> 1;
    let end = dest.wrapping_add((count as u32).wrapping_mul(2));
    if count != 0 {
        move_bytes(e, dest, first, (count as u32).wrapping_shl(1));
    }
    end
}

// Typed from 00b36330
/// The assignment of a 32-bit element vector: see [`assign_elements`] (clear `00b32350`, buy
/// `00b17e90`, copy `00b42e50`, uninitialised copy `00b177e0`). Returns `this`.
pub fn fn_00b36330(e: &mut Engine, this: Ptr, other: Ptr) -> Ptr {
    assign_elements(e, this, other, Elem::Word)
}

// Typed from 00b36600
/// The assignment of a 16-bit element vector: see [`assign_elements`] (clear `00b32540`, buy
/// `00b34cd0`, copy `00b35c30`, uninitialised copy `00b36ef0`). Returns `this`.
pub fn fn_00b36600(e: &mut Engine, this: Ptr, other: Ptr) -> Ptr {
    assign_elements(e, this, other, Elem::Short)
}

// Typed from 00b36b10
/// The fill of 32-bit elements (`std::_Fill_n`): stores the element at `value` into `count`
/// consecutive elements from `dest` (the value is read again for every element).
pub fn fn_00b36b10(e: &mut Engine, dest: u32, count: u32, value: u32) {
    let mut remaining = count;
    let mut target = dest;
    while remaining != 0 {
        let element = e.mem.u32(value);
        e.mem.set_u32(target, element);
        remaining -= 1;
        target = target.wrapping_add(4);
    }
}

// Typed from 00b36b80
/// The fill of 16-bit elements (`std::_Fill_n`): stores the element at `value` into `count`
/// consecutive elements from `dest` (the value is read again for every element).
pub fn fn_00b36b80(e: &mut Engine, dest: u32, count: u32, value: u32) {
    let mut remaining = count;
    let mut target = dest;
    while remaining != 0 {
        let element = e.mem.u16(value);
        e.mem.set_u16(target, element);
        remaining -= 1;
        target = target.wrapping_add(2);
    }
}

// Typed from 00b36ef0
/// The uninitialised copy of 16-bit elements (`std::_Uninit_copy`; the allocator word is not
/// read): with an element count (arithmetic shift) that is not zero, `memmove_s` (`00ec7ce3`)
/// from `first` to `dest`; answers `dest` plus the count.
pub fn fn_00b36ef0(e: &mut Engine, first: u32, last: u32, dest: u32, _unused_3: u32) -> u32 {
    let count = last.wrapping_sub(first) as i32 >> 1;
    let end = dest.wrapping_add((count as u32).wrapping_mul(2));
    if count != 0 {
        move_bytes(e, dest, first, (count as u32).wrapping_shl(1));
    }
    end
}

// Typed from 00b36f60
/// `swap` of two 32-bit element vectors (`std::vector::swap`): see [`swap_elements`] (copy
/// constructor `00b355d0`, assignment `00b36330`, tidy `00b17f50`).
pub fn fn_00b36f60(e: &mut Engine, this: Ptr, other: Ptr) {
    swap_elements(e, this, other, Elem::Word);
}

// Typed from 00b37190
/// `swap` of two 16-bit element vectors (`std::vector::swap`): see [`swap_elements`] (copy
/// constructor `00b357d0`, assignment `00b36600`, tidy `00b34d90`).
pub fn fn_00b37190(e: &mut Engine, this: Ptr, other: Ptr) {
    swap_elements(e, this, other, Elem::Short);
}

/// `00b23aa0`: `allocate(count, 0)` of the vector-of-vectors storage (`cdecl`, 0x18 bytes each).
const ALLOCATE_VECTORS: u32 = 0x00b2_3aa0;
/// `00b16890`: advances an iterator of the vector-of-vectors by a count (`thiscall`).
const ADVANCE_VECTOR_ITERATOR: u32 = 0x00b1_6890;
/// `00b1f590`: the buy of a vector of vectors (`thiscall`, a count, answers a `bool`).
const VECTORS_BUY: u32 = 0x00b1_f590;
/// `00b39460`: frees the block the object's first word points at (`thiscall`).
const PROXY_RELEASE: u32 = 0x00b3_9460;
/// `00b17db0`: the default constructor of a 32-bit element vector.
const WORD_DEFAULT_CONSTRUCT: u32 = 0x00b1_7db0;
/// The most vectors a vector of vectors can hold (`0xaaaaaaa`: `0xffffffff / 0x18` rounded as
/// the allocator's `max_size` does).
const VECTORS_LIMIT: u32 = 0x0aaa_aaaa;

/// A flag the compiler folded to zero (`XOR ECX,ECX; AND ECX,1`): the code behind it never
/// runs, but it is translated; `black_box` keeps the optimiser from erasing the branch.
fn folded_zero() -> u32 {
    std::hint::black_box(0)
}

/// The helpers one vector-of-vectors instantiation calls for its element vector.
struct VectorElement {
    /// The element's tidy (`this`).
    tidy: u32,
    /// The element's copy constructor (`this`, the source).
    copy_construct: u32,
    /// The element's assignment (`this`, the source).
    assign: u32,
    /// The element's swap (`this`, the other).
    swap: u32,
    /// The element's default constructor (`this`).
    default_construct: u32,
    /// The destruction of a range of elements (`this`, first, last).
    destroy_range: u32,
    /// The fill construction (`dst`, count, value, three words).
    uninit_fill: u32,
    /// The construction by moving a range (`first`, `last`, `dest`, three words).
    uninit_move: u32,
    /// The backward move of a range (`first`, `last`, `dest_end`).
    move_backward: u32,
    /// The erase of a range (`this`, `out`, four iterator words).
    erase: u32,
    /// The insertion of `count` copies (`this`, proxy, position, count, value).
    insert_n: u32,
}

/// The vector of 16-bit element vectors.
const SHORT_VECTORS: VectorElement = VectorElement {
    tidy: 0x00b3_4d90,
    copy_construct: 0x00b3_57d0,
    assign: 0x00b3_6600,
    swap: 0x00b3_7190,
    default_construct: 0x00b3_36a0,
    destroy_range: 0x00b3_2bb0,
    uninit_fill: 0x00b3_60a0,
    uninit_move: 0x00b3_6bf0,
    move_backward: 0x00b3_5ce0,
    erase: 0x00b3_2ad0,
    insert_n: 0x00b3_3bd0,
};

/// The vector of 32-bit element vectors.
const WORD_VECTORS: VectorElement = VectorElement {
    tidy: WORD_TIDY,
    copy_construct: 0x00b3_55d0,
    assign: 0x00b3_6330,
    swap: 0x00b3_6f60,
    default_construct: WORD_DEFAULT_CONSTRUCT,
    destroy_range: 0x00b3_3110,
    uninit_fill: 0x00b3_61b0,
    uninit_move: 0x00b3_6d70,
    move_backward: 0x00b3_5da0,
    erase: 0x00b3_3030,
    insert_n: 0x00b3_4450,
};

// Typed from 00b326e0
/// The checked-iterator container proxy constructor of a `std::vector` (the one stack word is
/// the empty allocator, not read): allocates a proxy (`0044d670`), points its first word back at
/// the vector (no proxy when the allocation fails) and stores it at `+0`. Returns `this`.
pub fn fn_00b326e0(e: &mut Engine, this: Ptr, _unused_1: u32) -> Ptr {
    construct_proxy(e, this);
    this
}

/// The constructor of a vector of vectors of `count` copies of the vector at `value`: buys the
/// storage (`00b1f590`) and, when it answers true, constructs the copies with `fill`
/// (`dst`, count, value and three words: the allocator at `this + 8`, a byte the exe leaves
/// uninitialised and a zero) and sets the end after them.
fn construct_vectors(e: &mut Engine, this: Ptr, count: u32, value: u32, fill: u32) {
    let v = this.addr();
    if e.call(VECTORS_BUY, &args![this, count]).bool() {
        let first = first_of(e, v);
        e.call(
            fill,
            &args![first, count, value, v.wrapping_add(8), 0u32, 0u32],
        );
        e.mem.set_u32(
            v.wrapping_add(LAST),
            count.wrapping_mul(0x18).wrapping_add(first),
        );
    }
}

// Typed from 00b32780
/// The constructor of a vector of 16-bit element vectors of `count` copies of the vector at
/// `value`; see [`construct_vectors`].
pub fn fn_00b32780(e: &mut Engine, this: Ptr, count: u32, value: u32) {
    construct_vectors(e, this, count, value, 0x00b3_60a0);
}

/// [`resize_vectors_at`] with the value as the uniform ABI hands it, six words: they are laid
/// out in an area that stands for the callee's argument area (`[EBP+0xC]`..`[EBP+0x20]`).
fn resize_vectors(
    e: &mut Engine,
    element: &VectorElement,
    this: Ptr,
    new_size: u32,
    value: [u32; 6],
) {
    e.with_stack(0x18, |e, slot| {
        let mut at = slot.addr();
        for word in value {
            e.mem.set_u32(at, word);
            at = at.wrapping_add(4);
        }
        resize_vectors_at(e, element, this, new_size, slot.cast());
    });
}

/// The `resize(new_size, value)` of a vector of vectors, the value passed by value: a vector
/// in the callee's argument area (`[EBP+0xC]`), which `value` names. The code works on it in
/// place (`LEA ECX,[EBP+0xC]`), so its proxy must name that area, and tears it down at its
/// end: its storage tidied with the element's tidy and its proxy freed. Growing inserts the
/// missing copies with the element's insert (`this`, the end iterator, the count, the address
/// of the value); shrinking advances the iterator at the first element by the new size
/// (`00b16890`) and erases from there to the end.
fn resize_vectors_at(
    e: &mut Engine,
    element: &VectorElement,
    this: Ptr,
    new_size: u32,
    value: Ptr,
) {
    let v = this.addr();
    if vector_len(e, v, 0x18) < new_size {
        let last = last_of(e, v);
        let proxy = checked_iterator(e, v, last);
        let count = new_size.wrapping_sub(vector_len(e, v, 0x18));
        e.call(element.insert_n, &args![this, proxy, last, count, value]);
    } else if new_size < vector_len(e, v, 0x18) {
        let last = last_of(e, v);
        let last_proxy = checked_iterator(e, v, last);
        let first = first_of(e, v);
        let first_proxy = checked_iterator(e, v, first);
        let advanced = e.with_stack(8, |e, pair| {
            e.mem.set_u32(pair.addr(), first_proxy);
            e.mem.set_u32(pair.addr().wrapping_add(4), first);
            e.call(ADVANCE_VECTOR_ITERATOR, &args![pair, new_size]);
            (
                e.mem.u32(pair.addr()),
                e.mem.u32(pair.addr().wrapping_add(4)),
            )
        });
        e.with_stack(8, |e, out| {
            e.call(
                element.erase,
                &args![this, out, advanced.0, advanced.1, last_proxy, last],
            );
        });
    }
    e.call(element.tidy, &args![value]);
    let proxy = e.mem.u32(value.addr());
    e.call(OPERATOR_DELETE, &args![proxy]);
}

// Typed from 00b32880
/// `resize(new_size, value)` of a vector of 16-bit element vectors; the value (a 0x18-byte
/// vector) is passed by value in the six words after `new_size` (`RET 0x1C`). `value` is the
/// address of the argument area that holds it (the exe's `[EBP+0xC]`). See
/// [`resize_vectors_at`].
#[allow(clippy::too_many_arguments)]
pub fn resize_short_vectors(
    e: &mut Engine,
    this: Ptr,
    new_size: u32,
    w0: u32,
    w1: u32,
    w2: u32,
    w3: u32,
    w4: u32,
    w5: u32,
) {
    resize_vectors(e, &SHORT_VECTORS, this, new_size, [w0, w1, w2, w3, w4, w5]);
}

/// The checked erase of `[first, last)` in a vector of vectors: the iterators at both positions
/// are checked; when they differ, the elements after the range are assigned down (`assign`:
/// last, the end, first; answers the new end), the vectors past the new end are destroyed
/// (`destroy`: this, the new end, the old end) and the end is set. The iterator at `first` is
/// written to `out`, which is returned.
fn erase_vector_range(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    first: u32,
    last: u32,
    assign: u32,
    destroy: u32,
) -> Ptr {
    let v = this.addr();
    let first_iterator = [checked_iterator(e, v, first), first];
    let last_iterator = [checked_iterator(e, v, last), last];
    let differ = e.with_stack(0x10, |e, pairs| {
        let first_pair = pairs.addr();
        let last_pair = pairs.addr().wrapping_add(8);
        e.mem.set_u32(first_pair, first_iterator[0]);
        e.mem.set_u32(first_pair.wrapping_add(4), first_iterator[1]);
        e.mem.set_u32(last_pair, last_iterator[0]);
        e.mem.set_u32(last_pair.wrapping_add(4), last_iterator[1]);
        e.call(ITERATORS_DIFFER, &args![first_pair, last_pair])
            .bool()
    });
    if differ {
        let end = last_of(e, v);
        let new_end = e.call(assign, &args![last, end, first]).u32();
        let end = last_of(e, v);
        e.call(destroy, &args![this, new_end, end]);
        e.mem.set_u32(v.wrapping_add(LAST), new_end);
    }
    e.mem.set_u32(out.addr(), first_iterator[0]);
    e.mem.set_u32(out.addr().wrapping_add(4), first_iterator[1]);
    out
}

// Typed from 00b32ad0
/// The checked erase of `[first, last)` from a vector of 16-bit element vectors (the
/// iterators' proxy words, at words 2 and 4, are not read): the assigning copy `00b35a90` and
/// the destruction `00b32bb0`.
pub fn fn_00b32ad0(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    _unused_2: u32,
    first: u32,
    _unused_4: u32,
    last: u32,
) -> Ptr {
    erase_vector_range(e, this, out, first, last, 0x00b3_5a90, 0x00b3_2bb0)
}

/// The destruction of the vectors in `[first, last)`: each one tidied with `tidy` and its proxy
/// block freed. (The code after the free, that would free the element itself, sits behind a
/// flag the compiler folded to zero.)
fn destroy_vectors(e: &mut Engine, tidy: u32, first: u32, last: u32) {
    let mut element = first;
    while element != last {
        e.call(tidy, &args![element]);
        let proxy = e.mem.u32(element);
        e.call(OPERATOR_DELETE, &args![proxy]);
        if folded_zero() & 1 != 0 {
            e.call(OPERATOR_DELETE, &args![element]);
        }
        element = element.wrapping_add(0x18);
    }
}

// Typed from 00b32bb0
/// Destroys the 16-bit element vectors in `[first, last)` of a vector of vectors (`this` is not
/// read): each one tidied (`00b34d90`) and its proxy freed.
pub fn fn_00b32bb0(e: &mut Engine, _this: Ptr, first: u32, last: u32) {
    destroy_vectors(e, 0x00b3_4d90, first, last);
}

/// The tidy of a vector of vectors: with storage, destroys the elements (`destroy`: this, the
/// first and last pointers) and frees the block; then zeroes the three pointers.
fn tidy_vectors(e: &mut Engine, this: Ptr, destroy: u32) {
    let v = this.addr();
    if first_of(e, v) != 0 {
        let first = first_of(e, v);
        let last = last_of(e, v);
        e.call(destroy, &args![this, first, last]);
        e.call(OPERATOR_DELETE, &args![first]);
    }
    clear_pointers(e, v);
}

// Typed from 00b32c60
/// Tidies a vector of 16-bit element vectors: destroys the elements (`00b32bb0`), frees the
/// block and zeroes the pointers.
pub fn fn_00b32c60(e: &mut Engine, this: Ptr) {
    tidy_vectors(e, this, 0x00b3_2bb0);
}

// Typed from 00b32ce0
/// The constructor of a vector of 32-bit element vectors of `count` copies of the vector at
/// `value`; see [`construct_vectors`].
pub fn fn_00b32ce0(e: &mut Engine, this: Ptr, count: u32, value: u32) {
    construct_vectors(e, this, count, value, 0x00b3_61b0);
}

// Typed from 00b32de0
/// `resize(new_size, value)` of a vector of 32-bit element vectors; the value (a 0x18-byte
/// vector) is passed by value in the six words after `new_size` (`RET 0x1C`). See
/// [`resize_vectors_at`].
#[allow(clippy::too_many_arguments)]
pub fn resize_word_vectors(
    e: &mut Engine,
    this: Ptr,
    new_size: u32,
    w0: u32,
    w1: u32,
    w2: u32,
    w3: u32,
    w4: u32,
    w5: u32,
) {
    resize_vectors(e, &WORD_VECTORS, this, new_size, [w0, w1, w2, w3, w4, w5]);
}

// Typed from 00b33030
/// The checked erase of `[first, last)` from a vector of 32-bit element vectors: as
/// `00b32ad0`, with the assigning copy `00b35b60` and the destruction `00b33110`.
pub fn fn_00b33030(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    _unused_2: u32,
    first: u32,
    _unused_4: u32,
    last: u32,
) -> Ptr {
    erase_vector_range(e, this, out, first, last, 0x00b3_5b60, 0x00b3_3110)
}

// Typed from 00b33110
/// Destroys the 32-bit element vectors in `[first, last)` of a vector of vectors (`this` is not
/// read): each one tidied (`00b17f50`) and its proxy freed.
pub fn fn_00b33110(e: &mut Engine, _this: Ptr, first: u32, last: u32) {
    destroy_vectors(e, WORD_TIDY, first, last);
}

// Typed from 00b331c0
/// Tidies a vector of 32-bit element vectors: destroys the elements (`00b33110`), frees the
/// block and zeroes the pointers.
pub fn fn_00b331c0(e: &mut Engine, this: Ptr) {
    tidy_vectors(e, this, 0x00b3_3110);
}

/// The insertion of `count` copies of the vector at `value` before `position` in a vector of
/// vectors (`_Insert_n`; the first word, the iterator's proxy, is not read). A count of zero
/// does nothing; a result above the maximum size (`0xaaaaaaa` vectors) raises the length error
/// (`00b0fb80`). Without room the vector grows to one and a half times its capacity (at least
/// the new size, `00b23aa0`): the vectors before the position are moved to the new storage, the
/// copies constructed and the later vectors moved after them, the old ones destroyed and the old
/// storage freed. With room, a temporary copy of the value is made: when fewer vectors follow
/// the position than are inserted the tail moves up, copies are constructed past the old end
/// and the rest of the range assigned; otherwise the last `count` vectors are moved past the
/// end, the others moved up and the range assigned.
fn insert_vectors(
    e: &mut Engine,
    element: &VectorElement,
    this: Ptr,
    position: u32,
    count: u32,
    value: u32,
) {
    let v = this.addr();
    let mut capacity = capacity_of(e, v, 0x18);
    if count == 0 {
        return;
    }
    let limit = VECTORS_LIMIT.max(1);
    if limit.wrapping_sub(vector_len(e, v, 0x18)) < count {
        e.call(LENGTH_ERROR, &args![]);
        return;
    }
    if capacity < vector_len(e, v, 0x18).wrapping_add(count) {
        capacity = if limit.wrapping_sub(capacity >> 1) < capacity {
            0
        } else {
            (capacity >> 1).wrapping_add(capacity)
        };
        if capacity < vector_len(e, v, 0x18).wrapping_add(count) {
            capacity = vector_len(e, v, 0x18).wrapping_add(count);
        }
        let storage = e.call(ALLOCATE_VECTORS, &args![capacity, 0u32]).u32();
        let first = first_of(e, v);
        let moved = e
            .call(
                element.uninit_move,
                &args![first, position, storage, v.wrapping_add(8), 0u32, 0u32],
            )
            .u32();
        e.call(
            element.uninit_fill,
            &args![moved, count, value, v.wrapping_add(8), 0u32, 0u32],
        );
        let filled = count.wrapping_mul(0x18).wrapping_add(moved);
        let last = last_of(e, v);
        e.call(
            element.uninit_move,
            &args![position, last, filled, v.wrapping_add(8), 0u32, 0u32],
        );
        let new_size = vector_len(e, v, 0x18).wrapping_add(count);
        if first_of(e, v) != 0 {
            let first = first_of(e, v);
            let last = last_of(e, v);
            e.call(element.destroy_range, &args![this, first, last]);
            let block = first_of(e, v);
            e.call(OPERATOR_DELETE, &args![block]);
        }
        e.mem.set_u32(
            v.wrapping_add(END),
            capacity.wrapping_mul(0x18).wrapping_add(storage),
        );
        e.mem.set_u32(
            v.wrapping_add(LAST),
            new_size.wrapping_mul(0x18).wrapping_add(storage),
        );
        e.mem.set_u32(v.wrapping_add(FIRST), storage);
    } else if ((last_of(e, v).wrapping_sub(position) as i32 / 0x18) as u32) < count {
        e.with_stack(0x18, |e, temp| {
            e.call(element.copy_construct, &args![temp, value]);
            let last = last_of(e, v);
            let target = count.wrapping_mul(0x18).wrapping_add(position);
            e.call(
                element.uninit_move,
                &args![position, last, target, v.wrapping_add(8), 0u32, 0u32],
            );
            let following = (last_of(e, v).wrapping_sub(position) as i32 / 0x18) as u32;
            let surplus = count.wrapping_sub(following);
            let end = last_of(e, v);
            e.call(
                element.uninit_fill,
                &args![end, surplus, temp, v.wrapping_add(8), 0u32, 0u32],
            );
            let new_end = count.wrapping_mul(0x18).wrapping_add(last_of(e, v));
            e.mem.set_u32(v.wrapping_add(LAST), new_end);
            let stop = last_of(e, v).wrapping_sub(count.wrapping_mul(0x18));
            let mut cursor = position;
            while cursor != stop {
                e.call(element.assign, &args![cursor, temp]);
                cursor = cursor.wrapping_add(0x18);
            }
            e.call(element.tidy, &args![temp]);
            e.call(PROXY_RELEASE, &args![temp]);
        });
    } else {
        e.with_stack(0x18, |e, temp| {
            e.call(element.copy_construct, &args![temp, value]);
            let last = last_of(e, v);
            let tail = last.wrapping_sub(count.wrapping_mul(0x18));
            let end = e
                .call(
                    element.uninit_move,
                    &args![tail, last, last_of(e, v), v.wrapping_add(8), 0u32, 0u32],
                )
                .u32();
            e.mem.set_u32(v.wrapping_add(LAST), end);
            e.call(element.move_backward, &args![position, tail, last]);
            let stop = count.wrapping_mul(0x18).wrapping_add(position);
            let mut cursor = position;
            while cursor != stop {
                e.call(element.assign, &args![cursor, temp]);
                cursor = cursor.wrapping_add(0x18);
            }
            e.call(element.tidy, &args![temp]);
            let proxy = e.mem.u32(temp.addr());
            e.call(OPERATOR_DELETE, &args![proxy]);
        });
    }
}

// Typed from 00b33bd0
/// `_Insert_n` of a vector of 16-bit element vectors (the first word, the iterator's proxy, is
/// not read): see [`insert_vectors`].
pub fn fn_00b33bd0(
    e: &mut Engine,
    this: Ptr,
    _unused_1: u32,
    position: u32,
    count: u32,
    value: u32,
) {
    insert_vectors(e, &SHORT_VECTORS, this, position, count, value);
}

// Typed from 00b34450
/// `_Insert_n` of a vector of 32-bit element vectors (the first word, the iterator's proxy, is
/// not read): see [`insert_vectors`].
pub fn fn_00b34450(
    e: &mut Engine,
    this: Ptr,
    _unused_1: u32,
    position: u32,
    count: u32,
    value: u32,
) {
    insert_vectors(e, &WORD_VECTORS, this, position, count, value);
}

/// The assigning copy of `[first, last)` of vectors to `dest` (the vectors' assignment
/// `assign`: `this` = the destination, the source): answers the end of the destination,
/// computed from the range's element count (a signed `IDIV`) before the copying.
fn assign_vectors(e: &mut Engine, assign: u32, first: u32, last: u32, dest: u32) -> u32 {
    let end = ((last.wrapping_sub(first) as i32 / 0x18) as u32)
        .wrapping_mul(0x18)
        .wrapping_add(dest);
    let mut source = first;
    let mut target = dest;
    while source != last {
        e.call(assign, &args![target, source]);
        source = source.wrapping_add(0x18);
        target = target.wrapping_add(0x18);
    }
    end
}

// Typed from 00b35a90
/// The assigning copy of the 16-bit element vectors in `[first, last)` to `dest`: see
/// [`assign_vectors`] (assignment `00b36600`). Answers the end.
pub fn fn_00b35a90(e: &mut Engine, first: u32, last: u32, dest: u32) -> u32 {
    assign_vectors(e, 0x00b3_6600, first, last, dest)
}

// Typed from 00b35b60
/// The assigning copy of the 32-bit element vectors in `[first, last)` to `dest`: see
/// [`assign_vectors`] (assignment `00b36330`). Answers the end.
pub fn fn_00b35b60(e: &mut Engine, first: u32, last: u32, dest: u32) -> u32 {
    assign_vectors(e, 0x00b3_6330, first, last, dest)
}

/// The backward move of vectors by swapping: walking `last` down to `first` and
/// `destination_end` down with it, the destination vector is swapped with the source one
/// (`swap`: `this` = the destination, the other). Answers the start of the destination range.
fn swap_vectors_backward(
    e: &mut Engine,
    swap: u32,
    first: u32,
    last: u32,
    destination_end: u32,
) -> u32 {
    let start = destination_end
        .wrapping_sub(((last.wrapping_sub(first) as i32 / 0x18) as u32).wrapping_mul(0x18));
    let mut source = last;
    let mut target = destination_end;
    while first != source {
        source = source.wrapping_sub(0x18);
        target = target.wrapping_sub(0x18);
        e.call(swap, &args![target, source]);
    }
    start
}

// Typed from 00b35ce0
/// The backward move of the 16-bit element vectors in `[first, last)` to end at
/// `destination_end`: see [`swap_vectors_backward`] (swap `00b37190`). Answers the start of the
/// destination.
pub fn fn_00b35ce0(e: &mut Engine, first: u32, last: u32, destination_end: u32) -> u32 {
    swap_vectors_backward(e, 0x00b3_7190, first, last, destination_end)
}

// Typed from 00b35da0
/// The backward move of the 32-bit element vectors in `[first, last)` to end at
/// `destination_end`: see [`swap_vectors_backward`] (swap `00b36f60`). Answers the start of the
/// destination.
pub fn fn_00b35da0(e: &mut Engine, first: u32, last: u32, destination_end: u32) -> u32 {
    swap_vectors_backward(e, 0x00b3_6f60, first, last, destination_end)
}

// Typed from 00b35f60
/// The assigning copy of the 16-bit element vectors in `[first, last)` to `dest` (a second
/// instantiation of `00b35a90`; the three words after `dest` are not read): see
/// [`assign_vectors`]. Answers the end.
pub fn fn_00b35f60(
    e: &mut Engine,
    first: u32,
    last: u32,
    dest: u32,
    _unused_3: u32,
    _unused_4: u32,
    _unused_5: u32,
) -> u32 {
    assign_vectors(e, 0x00b3_6600, first, last, dest)
}

// Typed from 00b36000
/// The assigning copy of the 32-bit element vectors in `[first, last)` to `dest` (a second
/// instantiation of `00b35b60`; the three words after `dest` are not read): see
/// [`assign_vectors`]. Answers the end.
pub fn fn_00b36000(
    e: &mut Engine,
    first: u32,
    last: u32,
    dest: u32,
    _unused_3: u32,
    _unused_4: u32,
    _unused_5: u32,
) -> u32 {
    assign_vectors(e, 0x00b3_6330, first, last, dest)
}

/// The fill construction of `count` vectors at `dest` from the vector at `value`: each
/// destination that is not null is copy-constructed (`copy_construct`: `this`, the source).
fn construct_copies(e: &mut Engine, copy_construct: u32, dest: u32, count: u32, value: u32) {
    let mut remaining = count;
    let mut target = dest;
    while remaining != 0 {
        if target != 0 {
            e.call(copy_construct, &args![target, value]);
        }
        target = target.wrapping_add(0x18);
        remaining -= 1;
    }
}

// Typed from 00b360a0
/// The fill construction of `count` 16-bit element vectors at `dest` from the vector at `value`
/// (`std::_Uninit_fill_n`; the three words after `value`, the allocator and two bytes, are not
/// read): each non-null destination is copy-constructed (`00b357d0`).
pub fn fn_00b360a0(
    e: &mut Engine,
    dest: u32,
    count: u32,
    value: u32,
    _unused_3: u32,
    _unused_4: u32,
    _unused_5: u32,
) {
    construct_copies(e, 0x00b3_57d0, dest, count, value);
}

// Typed from 00b361b0
/// The fill construction of `count` 32-bit element vectors at `dest` from the vector at `value`
/// (a second instantiation of `00b360a0`; the three words after `value` are not read): each
/// non-null destination is copy-constructed (`00b355d0`).
pub fn fn_00b361b0(
    e: &mut Engine,
    dest: u32,
    count: u32,
    value: u32,
    _unused_3: u32,
    _unused_4: u32,
    _unused_5: u32,
) {
    construct_copies(e, 0x00b3_55d0, dest, count, value);
}

/// The copy construction of the vectors in `[first, last)` at `dest` (`copy_construct`: `this`,
/// the source): each non-null destination is constructed, the destination advanced with the
/// source. Answers the final destination.
fn construct_vectors_from(
    e: &mut Engine,
    copy_construct: u32,
    first: u32,
    last: u32,
    dest: u32,
) -> u32 {
    let mut source = first;
    let mut target = dest;
    while source != last {
        if target != 0 {
            e.call(copy_construct, &args![target, source]);
        }
        target = target.wrapping_add(0x18);
        source = source.wrapping_add(0x18);
    }
    target
}

// Typed from 00b368d0
/// The uninitialised copy of the 16-bit element vectors in `[first, last)` to `dest`
/// (`std::_Uninit_copy`; the three words after `dest`, the allocator and two bytes, are not
/// read): each non-null destination is copy-constructed (`00b357d0`). Answers the end of the
/// destination.
pub fn fn_00b368d0(
    e: &mut Engine,
    first: u32,
    last: u32,
    dest: u32,
    _unused_3: u32,
    _unused_4: u32,
    _unused_5: u32,
) -> u32 {
    construct_vectors_from(e, 0x00b3_57d0, first, last, dest)
}

// Typed from 00b369f0
/// The uninitialised copy of the 32-bit element vectors in `[first, last)` to `dest` (a second
/// instantiation of `00b368d0`; the three words after `dest` are not read): each non-null
/// destination is copy-constructed (`00b355d0`). Answers the end of the destination.
pub fn fn_00b369f0(
    e: &mut Engine,
    first: u32,
    last: u32,
    dest: u32,
    _unused_3: u32,
    _unused_4: u32,
    _unused_5: u32,
) -> u32 {
    construct_vectors_from(e, 0x00b3_55d0, first, last, dest)
}

/// The construction of the vectors of `[first, last)` at `dest` by moving: a temporary empty
/// vector is made (`default_construct`); for each element a non-null destination is
/// copy-constructed from the temporary (`copy_construct`) and then swapped with the source
/// vector (`swap`); the temporary is tidied (`tidy`) and its proxy freed. Answers the final
/// destination.
fn move_construct_vectors(
    e: &mut Engine,
    element: &VectorElement,
    first: u32,
    last: u32,
    dest: u32,
) -> u32 {
    e.with_stack(0x18, |e, temp| {
        e.call(element.default_construct, &args![temp]);
        let mut source = first;
        let mut target = dest;
        while source != last {
            if target != 0 {
                e.call(element.copy_construct, &args![target, temp]);
            }
            e.call(element.swap, &args![target, source]);
            target = target.wrapping_add(0x18);
            source = source.wrapping_add(0x18);
        }
        e.call(element.tidy, &args![temp]);
        let proxy = e.mem.u32(temp.addr());
        e.call(OPERATOR_DELETE, &args![proxy]);
        target
    })
}

// Typed from 00b36bf0
/// The construction of the 16-bit element vectors of `[first, last)` at `dest` by moving them
/// (`std::_Uninit_move`; the three words after `dest` are not read): see
/// [`move_construct_vectors`]. Answers the end of the destination.
pub fn fn_00b36bf0(
    e: &mut Engine,
    first: u32,
    last: u32,
    dest: u32,
    _unused_3: u32,
    _unused_4: u32,
    _unused_5: u32,
) -> u32 {
    move_construct_vectors(e, &SHORT_VECTORS, first, last, dest)
}

// Typed from 00b36d70
/// The construction of the 32-bit element vectors of `[first, last)` at `dest` by moving them
/// (a second instantiation of `00b36bf0`; the three words after `dest` are not read): see
/// [`move_construct_vectors`]. Answers the end of the destination.
pub fn fn_00b36d70(
    e: &mut Engine,
    first: u32,
    last: u32,
    dest: u32,
    _unused_3: u32,
    _unused_4: u32,
    _unused_5: u32,
) -> u32 {
    move_construct_vectors(e, &WORD_VECTORS, first, last, dest)
}
