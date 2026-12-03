//! SpeedTree's `std::map<std::string, CIdvBezierSpline*>` (the Xbox PDB unit
//! `SpeedTree/idvspline`), native: the red-black tree's nodes, rotations, insert, hint insert,
//! erase, iterators, proxy and head node, the map's `operator[]`, `begin`, `clear`, `_Tidy` and
//! constructors.
//!
//! **Threads.** Tree geometry is built on the loaders' task threads and on main (see [`super`]):
//! [`engine_core::typed::Threads::Both`]. This code does no floating-point maths.
//!
//! The PC map object is 0x20 bytes (the iterator-debugging proxy at `+0`, the head node at
//! `+0x18`, the size at `+0x1c`); a node is 0x30 bytes (left `+0`, parent `+4`, right `+8`, the key
//! string `+0xc`, the mapped value `+0x28`, the colour `+0x2c`, the nil flag `+0x2d`); a
//! `std::string` is 0x1c bytes (buffer `+4`, size `+0x14`, reserve `+0x18`).

use super::FAMILY;
use engine_core::ptr::Ptr;
use engine_core::{args, typed_call, Engine};

/// `std::basic_string<char>::basic_string(const char*)`.
const STRING_FROM_C_STRING: u32 = 0x0044_a4c0;
/// `std::basic_string::assign(const string&, pos, count)`.
const STRING_ASSIGN: u32 = 0x0044_a580;
/// `std::basic_string::_Tidy(built, new_size)`.
const STRING_TIDY: u32 = 0x0044_a730;
/// `std::basic_string::compare(const string&)`.
const STRING_COMPARE: u32 = 0x00ac_9da0;
/// `std::runtime_error::runtime_error(const string&)`.
const RUNTIME_ERROR_FROM_STRING: u32 = 0x0044_a310;
/// `_CxxThrowException(object, throw_info)`.
const CXX_THROW_EXCEPTION: u32 = 0x00ec_7894;
/// `std::exception::exception(const char* const&)`, the base of `std::bad_alloc`.
const EXCEPTION_FROM_MESSAGE: u32 = 0x00ec_78f1;
/// `std::string::npos`.
const STRING_NPOS: u32 = 0x0101_73f0;
/// The iterator `operator==` (`thiscall`, `AL` result; `00b2ac30`).
const ITERATOR_EQUAL: u32 = 0x00b2_ac30;
/// The container proxy allocation (`cdecl`: count, hint; `0044d670`).
const PROXY_ALLOCATE: u32 = 0x0044_d670;
/// `operator new` and `operator delete`.
const OPERATOR_NEW: u32 = 0x0040_1000;
const OPERATOR_DELETE: u32 = 0x0040_1030;
/// The CRT's invalid-parameter handler.
const INVALID_PARAMETER: u32 = 0x00ec_7c56;

/// The `std::bad_alloc` vtable and throw info.
const BAD_ALLOC_VTABLE: u32 = 0x0101_76f8;
const BAD_ALLOC_THROW_INFO: u32 = 0x0114_0ef8;
/// `"invalid map/set<T> iterator"`, its exception's vtable and throw info.
const MAP_ITERATOR_TEXT: u32 = 0x010a_5804;
const MAP_ITERATOR_VTABLE: u32 = 0x010a_57fc;
const MAP_ITERATOR_THROW_INFO: u32 = 0x0117_327c;
/// `"map/set<T> too long"`, its `length_error`'s vtable and throw info.
const MAP_TOO_LONG_TEXT: u32 = 0x010a_31a0;
const MAP_TOO_LONG_VTABLE: u32 = 0x0101_73dc;
const MAP_TOO_LONG_THROW_INFO: u32 = 0x0114_0cb0;

/// The largest node count of the map.
const MAP_MAX_COUNT: u32 = 0x07ff_ffff;
/// The red and black colours of a tree node.
const NODE_RED: u8 = 0;
const NODE_BLACK: u8 = 1;
/// The scalar-deleting-destructor flag the exe folds to 0.
const DESTRUCTOR_FREES: bool = false;

/// The left link of tree node `node`.
fn node_left(e: &Engine, node: u32) -> u32 {
    e.mem.u32(node)
}

/// The parent link of tree node `node`.
fn node_parent(e: &Engine, node: u32) -> u32 {
    e.mem.u32(node.wrapping_add(4))
}

/// The right link of tree node `node`.
fn node_right(e: &Engine, node: u32) -> u32 {
    e.mem.u32(node.wrapping_add(8))
}

/// The colour byte of tree node `node`, sign-extended as the code reads it.
fn node_color(e: &Engine, node: u32) -> i32 {
    e.mem.u8(node.wrapping_add(0x2c)) as i8 as i32
}

/// Whether tree node `node` is the nil (head) node.
fn node_is_nil(e: &Engine, node: u32) -> bool {
    e.mem.u8(node.wrapping_add(0x2d)) as i8 != 0
}

/// The head node of the map at `map`.
fn map_head(e: &Engine, map: u32) -> u32 {
    e.mem.u32(map.wrapping_add(0x18))
}

/// Sets the colour byte of tree node `node`.
fn set_node_color(e: &mut Engine, node: u32, color: u8) {
    e.mem.set_u8(node.wrapping_add(0x2c), color);
}

/// The debug iterator check against a container proxy.
fn check_proxy(e: &mut Engine, proxy: u32, other: u32) {
    if proxy == 0 || proxy != other {
        e.call(INVALID_PARAMETER, &args![]);
    }
}

/// `string::compare(a, b) < 0`: the `SETL` of the result.
fn key_less(e: &mut Engine, a: u32, b: u32) -> bool {
    e.call(STRING_COMPARE, &args![a, b]).i32() < 0
}

/// Throws an exception built from a message: the text string, the `runtime_error`-style
/// constructor, the vtable stored over the object and `_CxxThrowException`.
fn throw_with_text(e: &mut Engine, text: u32, vtable: u32, throw_info: u32) -> ! {
    e.with_stack(0x1c, |e, string| {
        e.call(STRING_FROM_C_STRING, &args![string, text]);
        // A std::runtime_error is 0x28 bytes: the 0xc-byte std::exception and the 0x1c-byte
        // message string 0044a310 builds at +0xc.
        e.with_stack(0x28, |e, exception| {
            e.call(RUNTIME_ERROR_FROM_STRING, &args![exception, string]);
            e.mem.set_u32(exception.addr(), vtable);
            e.call(CXX_THROW_EXCEPTION, &args![exception, throw_info]);
        });
    });
    unreachable!("__CxxThrowException does not return (00ec7894)")
}

// Typed from 00b39210
/// The map's `operator[](key)`: `lower_bound`, with the iterator checked against the map's own
/// proxy. When the node is the head or the key compares below its key, a pair (the key, a null
/// mapped pointer) is inserted with the node as the hint and the new iterator replaces it.
/// Returns the address of the mapped pointer (node pair + 0x1c).
pub fn map_index(e: &mut Engine, this: Ptr, key: Ptr) -> u32 {
    let map = this.addr();
    let node = typed_call!(FAMILY, 0x00b3_afe0, map_lower_bound(e, this, key));
    // The exe's frame: 0x8c bytes, the iterator at +0x78, the key pair at +0x50 and the insert
    // result at +0x3c.
    e.with_stack(0x8c, |e, frame| {
        let frame = frame.addr();
        let iterator = frame + 0x78;
        e.mem.set_u32(iterator, 0);
        e.mem.set_u32(iterator + 4, node);
        let head = map_head(e, map);
        if map == 0 {
            e.call(INVALID_PARAMETER, &args![]);
        }
        let proxy = e.mem.u32(map);
        e.mem.set_u32(iterator, proxy);
        if map == 0 {
            e.call(INVALID_PARAMETER, &args![]);
        }
        let end_proxy = e.mem.u32(map);
        check_proxy(e, proxy, end_proxy);
        if node == head || key_less(e, key.addr(), node.wrapping_add(0xc)) {
            let pair = frame + 0x50;
            e.mem.set_u32(pair + 0x1c, 0);
            e.call(STRING_TIDY, &args![pair, 0u32, 0u32]);
            let npos = e.global::<u32>(STRING_NPOS);
            e.call(STRING_ASSIGN, &args![pair, key, 0u32, npos]);
            e.mem.set_u32(pair + 0x1c, 0);
            let hint_proxy = e.mem.u32(iterator);
            let hint_node = e.mem.u32(iterator + 4);
            let out = frame + 0x3c;
            let result = typed_call!(
                FAMILY,
                0x00b3_98c0,
                map_insert_hint(
                    e,
                    this,
                    Ptr::new(out),
                    hint_proxy,
                    hint_node,
                    Ptr::new(pair)
                )
            )
            .addr();
            let new_proxy = e.mem.u32(result);
            let new_node = e.mem.u32(result + 4);
            e.mem.set_u32(iterator, new_proxy);
            e.mem.set_u32(iterator + 4, new_node);
            e.call(STRING_TIDY, &args![pair, 1u32, 0u32]);
        }
        let value = typed_call!(
            FAMILY,
            0x00b3_b090,
            map_iterator_value(e, Ptr::new(iterator))
        );
        value.wrapping_add(0x1c)
    })
}

// Typed from 00b393b0
/// The map's `begin()`: the iterator for the leftmost node (the head's left link): the proxy word
/// of the map, then the node. Returns `out`.
pub fn map_begin(e: &mut Engine, this: Ptr, out: Ptr) -> Ptr {
    let head = e.mem.u32(this.addr().wrapping_add(0x18));
    let leftmost = e.mem.u32(head);
    e.mem.set_u32(out.addr(), 0);
    e.mem.set_u32(out.addr() + 4, leftmost);
    if this.addr() == 0 {
        e.call(INVALID_PARAMETER, &args![]);
    }
    let proxy = e.mem.u32(this.addr());
    e.mem.set_u32(out.addr(), proxy);
    out
}

// Typed from 00b39400
/// The map's `clear()`: erases the tree below the root, then makes the head's parent, left and
/// right links point at the head and the size 0.
pub fn map_clear(e: &mut Engine, this: Ptr) {
    let map = this.addr();
    let head = e.mem.u32(map.wrapping_add(0x18));
    let root = e.mem.u32(head.wrapping_add(4));
    typed_call!(FAMILY, 0x00b3_a050, map_erase_subtree(e, this, root));
    let head = e.mem.u32(map.wrapping_add(0x18));
    e.mem.set_u32(head.wrapping_add(4), head);
    e.mem.set_u32(map.wrapping_add(0x1c), 0);
    let head = e.mem.u32(map.wrapping_add(0x18));
    e.mem.set_u32(head, head);
    let head = e.mem.u32(map.wrapping_add(0x18));
    e.mem.set_u32(head.wrapping_add(8), head);
}

/// The iterator locals of the hint insert: the hint (the argument itself), the begin and end
/// iterators, the iterator stepped back or forward, and the end iterator compared with the step
/// forward.
#[derive(Clone, Copy)]
struct HintSlots {
    hint: u32,
    begin: u32,
    end: u32,
    step: u32,
    last: u32,
}

/// The hint insert's body for unique keys, the block the exe runs: tries the cheap cases around
/// the hint and returns whether one inserted the node (the result is in `out`).
fn hint_insert_unique(
    e: &mut Engine,
    this: u32,
    out: u32,
    hint_proxy: u32,
    hint_node: u32,
    pair: u32,
    slots: HintSlots,
) -> bool {
    let hint = slots.hint;
    e.mem.set_u32(hint, hint_proxy);
    e.mem.set_u32(hint + 4, hint_node);
    let begin = slots.begin;
    let first = node_left(e, map_head(e, this));
    typed_call!(
        FAMILY,
        0x00b3_b050,
        map_iterator_new(e, Ptr::new(begin), first, this)
    );
    if e.call(ITERATOR_EQUAL, &args![hint, begin]).bool() {
        if key_less(e, pair, hint_node.wrapping_add(0xc)) {
            typed_call!(
                FAMILY,
                0x00b3_ac00,
                map_insert_node(
                    e,
                    Ptr::new(this),
                    Ptr::new(out),
                    1,
                    hint_node,
                    Ptr::new(pair)
                )
            );
            return true;
        }
        return false;
    }
    let end = slots.end;
    let head = map_head(e, this);
    typed_call!(
        FAMILY,
        0x00b3_b050,
        map_iterator_new(e, Ptr::new(end), head, this)
    );
    if e.call(ITERATOR_EQUAL, &args![hint, end]).bool() {
        let rightmost = node_right(e, map_head(e, this));
        if key_less(e, rightmost.wrapping_add(0xc), pair) {
            let rightmost = node_right(e, map_head(e, this));
            typed_call!(
                FAMILY,
                0x00b3_ac00,
                map_insert_node(
                    e,
                    Ptr::new(this),
                    Ptr::new(out),
                    0,
                    rightmost,
                    Ptr::new(pair)
                )
            );
            return true;
        }
        return false;
    }
    if key_less(e, pair, hint_node.wrapping_add(0xc)) {
        let previous = slots.step;
        e.mem.set_u32(previous, hint_proxy);
        e.mem.set_u32(previous + 4, hint_node);
        typed_call!(
            FAMILY,
            0x00b3_b440,
            map_iterator_decrement(e, Ptr::new(previous))
        );
        let previous_node = e.mem.u32(previous + 4);
        if key_less(e, previous_node.wrapping_add(0xc), pair) {
            if node_is_nil(e, node_right(e, previous_node)) {
                typed_call!(
                    FAMILY,
                    0x00b3_ac00,
                    map_insert_node(
                        e,
                        Ptr::new(this),
                        Ptr::new(out),
                        0,
                        previous_node,
                        Ptr::new(pair)
                    )
                );
            } else {
                typed_call!(
                    FAMILY,
                    0x00b3_ac00,
                    map_insert_node(
                        e,
                        Ptr::new(this),
                        Ptr::new(out),
                        1,
                        hint_node,
                        Ptr::new(pair)
                    )
                );
            }
            return true;
        }
    }
    if key_less(e, hint_node.wrapping_add(0xc), pair) {
        let next = slots.step;
        e.mem.set_u32(next, hint_proxy);
        e.mem.set_u32(next + 4, hint_node);
        let end = slots.last;
        let head = map_head(e, this);
        typed_call!(
            FAMILY,
            0x00b3_b050,
            map_iterator_new(e, Ptr::new(end), head, this)
        );
        typed_call!(
            FAMILY,
            0x00b3_b100,
            map_iterator_increment(e, Ptr::new(next))
        );
        let next_node = e.mem.u32(next + 4);
        if e.call(ITERATOR_EQUAL, &args![next, end]).bool()
            || key_less(e, pair, next_node.wrapping_add(0xc))
        {
            if node_is_nil(e, node_right(e, hint_node)) {
                typed_call!(
                    FAMILY,
                    0x00b3_ac00,
                    map_insert_node(
                        e,
                        Ptr::new(this),
                        Ptr::new(out),
                        0,
                        hint_node,
                        Ptr::new(pair)
                    )
                );
            } else {
                typed_call!(
                    FAMILY,
                    0x00b3_ac00,
                    map_insert_node(
                        e,
                        Ptr::new(this),
                        Ptr::new(out),
                        1,
                        next_node,
                        Ptr::new(pair)
                    )
                );
            }
            return true;
        }
    }
    false
}

// Typed from 00b398c0
/// The tree's `insert(hint, value)`: into an empty tree the node becomes the root (`_Insert` left
/// of the head). Otherwise the hint is tried: the key before the first node goes left of it; the
/// key after the last node goes right of it; a key between the hint and the node before or after
/// it goes beside the hint; anything else falls to the plain insert. Writes the new iterator to
/// `out` and returns `out`.
pub fn map_insert_hint(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    hint_proxy: u32,
    hint_node: u32,
    pair: Ptr,
) -> Ptr {
    let map = this.addr();
    if e.mem.u32(map.wrapping_add(0x1c)) == 0 {
        let head = map_head(e, map);
        typed_call!(
            FAMILY,
            0x00b3_ac00,
            map_insert_node(e, this, out, 1, head, pair)
        );
        return out;
    }
    // The exe's frame: 0x1d8 bytes. The hint is the argument itself at +0x1cc; the unique path's
    // iterators are begin +0x198, end +0x190, the step +0x1b8 and the end compared with it
    // +0x188; the plain insert's result is at +0x17c.
    e.with_stack(0x1d8, |e, frame| {
        let frame = frame.addr();
        let slots = HintSlots {
            hint: frame + 0x1cc,
            begin: frame + 0x198,
            end: frame + 0x190,
            step: frame + 0x1b8,
            last: frame + 0x188,
        };
        if !hint_insert_unique(
            e,
            map,
            out.addr(),
            hint_proxy,
            hint_node,
            pair.addr(),
            slots,
        ) {
            let plain = frame + 0x17c;
            let result = typed_call!(
                FAMILY,
                0x00b3_a9b0,
                map_insert_unique(e, this, Ptr::new(plain), pair)
            )
            .addr();
            let proxy = e.mem.u32(result);
            let node = e.mem.u32(result + 4);
            e.mem.set_u32(out.addr(), proxy);
            e.mem.set_u32(out.addr() + 4, node);
        }
    });
    out
}

// Typed from 00b3a050
/// The tree's `_Erase(node)`: erases the subtree of `node` (recursing on the right links, looping
/// on the left): every node's key string is tidied and the node freed.
pub fn map_erase_subtree(e: &mut Engine, this: Ptr, node: u32) {
    let mut next = node;
    let mut current = node;
    while !node_is_nil(e, next) {
        let right = node_right(e, next);
        typed_call!(FAMILY, 0x00b3_a050, map_erase_subtree(e, this, right));
        next = node_left(e, next);
        e.call(STRING_TIDY, &args![current.wrapping_add(0xc), 1u32, 0u32]);
        if DESTRUCTOR_FREES {
            e.call(OPERATOR_DELETE, &args![current]);
        }
        e.call(OPERATOR_DELETE, &args![current]);
        current = next;
    }
}

// Typed from 00b3a9b0
/// The tree's unique `insert(value)`: finds the leaf where the key belongs and writes a
/// `pair<iterator, bool>` to `out` (the iterator's two words, then the byte). When the leaf is on
/// the left side and is the first node, or when the node before the insertion point has a key
/// below the new key, the new node is inserted and the flag is 1; otherwise the existing node with
/// an equal key is returned with the flag 0. Returns `out`.
pub fn map_insert_unique(e: &mut Engine, this: Ptr, out: Ptr, pair: Ptr) -> Ptr {
    // The exe's frame: 0xb8 bytes, the iterator `j` at +0xa4, the begin iterator at +0x90, and
    // the `_Insert` results at +0x98, +0x84 and +0x78.
    e.with_stack(0xb8, |e, frame| {
        let frame = frame.addr();
        let map = this.addr();
        let head = map_head(e, map);
        let mut x = node_parent(e, head);
        let mut y = head;
        let mut left = true;
        while !node_is_nil(e, x) {
            y = x;
            left = key_less(e, pair.addr(), x.wrapping_add(0xc));
            x = if left {
                node_left(e, x)
            } else {
                node_right(e, x)
            };
        }
        let j = frame + 0xa4;
        typed_call!(
            FAMILY,
            0x00b3_b050,
            map_iterator_new(e, Ptr::new(j), y, map)
        );
        if left {
            let begin = frame + 0x90;
            let first = node_left(e, map_head(e, map));
            typed_call!(
                FAMILY,
                0x00b3_b050,
                map_iterator_new(e, Ptr::new(begin), first, map)
            );
            let j_proxy = e.mem.u32(j);
            let begin_proxy = e.mem.u32(begin);
            check_proxy(e, j_proxy, begin_proxy);
            if e.mem.u32(j + 4) == e.mem.u32(begin + 4) {
                let inserted = typed_call!(
                    FAMILY,
                    0x00b3_ac00,
                    map_insert_node(e, this, Ptr::new(frame + 0x84), 1, y, pair)
                )
                .addr();
                let proxy = e.mem.u32(inserted);
                let node = e.mem.u32(inserted + 4);
                e.mem.set_u32(out.addr(), proxy);
                e.mem.set_u32(out.addr() + 4, node);
                e.mem.set_u8(out.addr() + 8, 1);
                return;
            }
            typed_call!(FAMILY, 0x00b3_b440, map_iterator_decrement(e, Ptr::new(j)));
        }
        let previous = e.mem.u32(j + 4);
        if key_less(e, previous.wrapping_add(0xc), pair.addr()) {
            let inserted = typed_call!(
                FAMILY,
                0x00b3_ac00,
                map_insert_node(e, this, Ptr::new(frame + 0x78), left as u32, y, pair)
            )
            .addr();
            let proxy = e.mem.u32(inserted);
            let node = e.mem.u32(inserted + 4);
            e.mem.set_u32(out.addr(), proxy);
            e.mem.set_u32(out.addr() + 4, node);
            e.mem.set_u8(out.addr() + 8, 1);
            return;
        }
        let proxy = e.mem.u32(j);
        let node = e.mem.u32(j + 4);
        e.mem.set_u32(out.addr(), proxy);
        e.mem.set_u32(out.addr() + 4, node);
        e.mem.set_u8(out.addr() + 8, 0);
    });
    out
}

// Typed from 00b3ac00
/// The tree's `_Insert(left_flag, where, value)`: adds one node as the left (`left_flag` byte set)
/// or right child of `where` and rebalances the red-black tree. A map already at its maximum size
/// throws a `length_error`. Writes the iterator of the new node to `out` and returns `out`.
pub fn map_insert_node(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    left_flag: u32,
    place: u32,
    pair: Ptr,
) -> Ptr {
    let map = this.addr();
    let limit = MAP_MAX_COUNT.wrapping_sub(1);
    if limit <= e.mem.u32(map.wrapping_add(0x1c)) {
        throw_with_text(
            e,
            MAP_TOO_LONG_TEXT,
            MAP_TOO_LONG_VTABLE,
            MAP_TOO_LONG_THROW_INFO,
        );
    }
    let head = map_head(e, map);
    let node = typed_call!(
        FAMILY,
        0x00b3_b330,
        map_buy_node(e, this, head, place, head, pair, 0u32)
    );
    let size = e.mem.u32(map.wrapping_add(0x1c)).wrapping_add(1);
    e.mem.set_u32(map.wrapping_add(0x1c), size);
    let head = map_head(e, map);
    if place == head {
        e.mem.set_u32(head.wrapping_add(4), node);
        let head = map_head(e, map);
        e.mem.set_u32(head, node);
        let head = map_head(e, map);
        e.mem.set_u32(head.wrapping_add(8), node);
    } else if left_flag & 0xff != 0 {
        e.mem.set_u32(place, node);
        let head = map_head(e, map);
        if place == node_left(e, head) {
            e.mem.set_u32(head, node);
        }
    } else {
        e.mem.set_u32(place.wrapping_add(8), node);
        let head = map_head(e, map);
        if place == node_right(e, head) {
            e.mem.set_u32(head.wrapping_add(8), node);
        }
    }
    let mut x = node;
    while node_color(e, node_parent(e, x)) == 0 {
        let parent = node_parent(e, x);
        let grand = node_parent(e, parent);
        if parent == node_left(e, grand) {
            let uncle = node_right(e, grand);
            if node_color(e, uncle) == 0 {
                set_node_color(e, parent, NODE_BLACK);
                set_node_color(e, uncle, NODE_BLACK);
                set_node_color(e, grand, NODE_RED);
                x = grand;
            } else {
                if x == node_right(e, parent) {
                    x = parent;
                    typed_call!(FAMILY, 0x00b3_b1d0, map_rotate_left(e, this, x));
                }
                let parent = node_parent(e, x);
                set_node_color(e, parent, NODE_BLACK);
                let grand = node_parent(e, parent);
                set_node_color(e, grand, NODE_RED);
                typed_call!(FAMILY, 0x00b3_b280, map_rotate_right(e, this, grand));
            }
        } else {
            let uncle = node_left(e, grand);
            if node_color(e, uncle) == 0 {
                set_node_color(e, parent, NODE_BLACK);
                set_node_color(e, uncle, NODE_BLACK);
                set_node_color(e, grand, NODE_RED);
                x = grand;
            } else {
                if x == node_left(e, parent) {
                    x = parent;
                    typed_call!(FAMILY, 0x00b3_b280, map_rotate_right(e, this, x));
                }
                let parent = node_parent(e, x);
                set_node_color(e, parent, NODE_BLACK);
                let grand = node_parent(e, parent);
                set_node_color(e, grand, NODE_RED);
                typed_call!(FAMILY, 0x00b3_b1d0, map_rotate_left(e, this, grand));
            }
        }
    }
    let head = map_head(e, map);
    let root = node_parent(e, head);
    set_node_color(e, root, NODE_BLACK);
    e.mem.set_u32(out.addr(), 0);
    e.mem.set_u32(out.addr() + 4, node);
    if map == 0 {
        e.call(INVALID_PARAMETER, &args![]);
    }
    let proxy = e.mem.u32(map);
    e.mem.set_u32(out.addr(), proxy);
    out
}

// Typed from 00b3afe0
/// The map's `lower_bound(key)`: walks down from the root, going right while the node's key
/// compares below `key` and remembering the node (starting from the head node) where it goes
/// left. Returns the node, not an iterator.
pub fn map_lower_bound(e: &mut Engine, this: Ptr, key: Ptr) -> u32 {
    let head = map_head(e, this.addr());
    let mut node = node_parent(e, head);
    let mut result = head;
    while !node_is_nil(e, node) {
        if key_less(e, node.wrapping_add(0xc), key.addr()) {
            node = node_right(e, node);
        } else {
            result = node;
            node = node_left(e, node);
        }
    }
    result
}

// Typed from 00b3b050
/// The map iterator constructor: the node, and the container's proxy word (the container must not
/// be null). Returns `this`.
pub fn map_iterator_new(e: &mut Engine, this: Ptr, node: u32, container: u32) -> Ptr {
    e.mem.set_u32(this.addr(), 0);
    e.mem.set_u32(this.addr() + 4, node);
    if container == 0 {
        e.call(INVALID_PARAMETER, &args![]);
    }
    let proxy = e.mem.u32(container);
    e.mem.set_u32(this.addr(), proxy);
    this
}

// Typed from 00b3b090
/// The map iterator's dereference: checks that the iterator has a container and does not point at
/// the head node, and returns the address of the node's pair (node + 0xc).
pub fn map_iterator_value(e: &mut Engine, this: Ptr) -> u32 {
    let iterator = this.addr();
    let proxy = e.mem.u32(iterator);
    if proxy == 0 {
        e.call(INVALID_PARAMETER, &args![]);
    }
    let container = if e.mem.u32(iterator) != 0 {
        e.mem.u32(proxy)
    } else {
        0
    };
    let node = e.mem.u32(iterator + 4);
    if node == e.mem.u32(container.wrapping_add(0x18)) {
        e.call(INVALID_PARAMETER, &args![]);
    }
    node.wrapping_add(0xc)
}

// Typed from 00b3b100
/// The map iterator's `operator++`: the in-order successor of the node. Incrementing the head
/// node reports an invalid parameter and leaves the iterator unchanged.
pub fn map_iterator_increment(e: &mut Engine, this: Ptr) {
    let iterator = this.addr();
    if e.mem.u32(iterator) == 0 {
        e.call(INVALID_PARAMETER, &args![]);
    }
    let node = e.mem.u32(iterator + 4);
    if node_is_nil(e, node) {
        e.call(INVALID_PARAMETER, &args![]);
        return;
    }
    let right = node_right(e, node);
    if !node_is_nil(e, right) {
        let mut leftmost = right;
        while !node_is_nil(e, node_left(e, leftmost)) {
            leftmost = node_left(e, leftmost);
        }
        e.mem.set_u32(iterator + 4, leftmost);
    } else {
        loop {
            let current = e.mem.u32(iterator + 4);
            let parent = node_parent(e, current);
            if !node_is_nil(e, parent) && current == node_right(e, parent) {
                e.mem.set_u32(iterator + 4, parent);
            } else {
                e.mem.set_u32(iterator + 4, parent);
                break;
            }
        }
    }
}

// Typed from 00b3b1d0
/// The tree's left rotation about `node`: the right child takes its place.
pub fn map_rotate_left(e: &mut Engine, this: Ptr, node: u32) {
    let child = node_right(e, node);
    let inner = node_left(e, child);
    e.mem.set_u32(node.wrapping_add(8), inner);
    if !node_is_nil(e, node_left(e, child)) {
        let inner = node_left(e, child);
        e.mem.set_u32(inner.wrapping_add(4), node);
    }
    let parent = node_parent(e, node);
    e.mem.set_u32(child.wrapping_add(4), parent);
    let head = map_head(e, this.addr());
    if node == node_parent(e, head) {
        e.mem.set_u32(head.wrapping_add(4), child);
    } else {
        let parent = node_parent(e, node);
        if node == node_left(e, parent) {
            e.mem.set_u32(parent, child);
        } else {
            e.mem.set_u32(parent.wrapping_add(8), child);
        }
    }
    e.mem.set_u32(child, node);
    e.mem.set_u32(node.wrapping_add(4), child);
}

// Typed from 00b3b280
/// The tree's right rotation about `node`: the left child takes its place.
pub fn map_rotate_right(e: &mut Engine, this: Ptr, node: u32) {
    let child = node_left(e, node);
    let inner = node_right(e, child);
    e.mem.set_u32(node, inner);
    if !node_is_nil(e, node_right(e, child)) {
        let inner = node_right(e, child);
        e.mem.set_u32(inner.wrapping_add(4), node);
    }
    let parent = node_parent(e, node);
    e.mem.set_u32(child.wrapping_add(4), parent);
    let head = map_head(e, this.addr());
    if node == node_parent(e, head) {
        e.mem.set_u32(head.wrapping_add(4), child);
    } else {
        let parent = node_parent(e, node);
        if node == node_right(e, parent) {
            e.mem.set_u32(parent.wrapping_add(8), child);
        } else {
            e.mem.set_u32(parent, child);
        }
    }
    e.mem.set_u32(child.wrapping_add(8), node);
    e.mem.set_u32(node.wrapping_add(4), child);
}

// Typed from 00b3b330
/// The tree's `_Buynode(left, parent, right, value, color)`: allocates one node; unless the
/// allocation returned null, sets its three links, copies the key string and the mapped value,
/// the colour byte and a clear nil flag. Returns the allocation.
pub fn map_buy_node(
    e: &mut Engine,
    _this: Ptr,
    left: u32,
    parent: u32,
    right: u32,
    pair: Ptr,
    color: u32,
) -> u32 {
    let node = typed_call!(FAMILY, 0x00b3_b540, map_allocate_node(e, 1u32, 0u32));
    if node != 0 {
        e.mem.set_u32(node, left);
        e.mem.set_u32(node.wrapping_add(4), parent);
        e.mem.set_u32(node.wrapping_add(8), right);
        let key = node.wrapping_add(0xc);
        e.call(STRING_TIDY, &args![key, 0u32, 0u32]);
        let npos = e.global::<u32>(STRING_NPOS);
        e.call(STRING_ASSIGN, &args![key, pair, 0u32, npos]);
        let mapped = e.mem.u32(pair.addr().wrapping_add(0x1c));
        e.mem.set_u32(key.wrapping_add(0x1c), mapped);
        e.mem
            .set_u8(node.wrapping_add(0x2c), color.to_le_bytes()[0]);
        e.mem.set_u8(node.wrapping_add(0x2d), 0);
    }
    node
}

// Typed from 00b3b440
/// The map iterator's `operator--`: the in-order predecessor. From the head node it moves to the
/// rightmost node; moving before the first node reports an invalid parameter.
pub fn map_iterator_decrement(e: &mut Engine, this: Ptr) {
    let iterator = this.addr();
    if e.mem.u32(iterator) == 0 {
        e.call(INVALID_PARAMETER, &args![]);
    }
    let node = e.mem.u32(iterator + 4);
    if node_is_nil(e, node) {
        let rightmost = node_right(e, node);
        e.mem.set_u32(iterator + 4, rightmost);
        if node_is_nil(e, rightmost) {
            e.call(INVALID_PARAMETER, &args![]);
        }
        return;
    }
    let left = node_left(e, node);
    if !node_is_nil(e, left) {
        let mut rightmost = left;
        while !node_is_nil(e, node_right(e, rightmost)) {
            rightmost = node_right(e, rightmost);
        }
        e.mem.set_u32(iterator + 4, rightmost);
        return;
    }
    let parent = loop {
        let current = e.mem.u32(iterator + 4);
        let parent = node_parent(e, current);
        if !node_is_nil(e, parent) && current == node_left(e, parent) {
            e.mem.set_u32(iterator + 4, parent);
        } else {
            break parent;
        }
    };
    let current = e.mem.u32(iterator + 4);
    if node_is_nil(e, current) {
        e.call(INVALID_PARAMETER, &args![]);
    } else {
        e.mem.set_u32(iterator + 4, parent);
    }
}

// Typed from 00b3b540
/// The map's node allocator: `operator new(count * 0x30)`. A count of 0 allocates 0 bytes; a count
/// too large for the multiplication throws `std::bad_alloc`.
pub fn map_allocate_node(e: &mut Engine, count: u32, _hint: u32) -> u32 {
    if count > 0 && 0xffff_ffffu32 / count < 0x30 {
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
    e.call(OPERATOR_NEW, &args![count.wrapping_mul(0x30)]).u32()
}

// Typed from 00b3b770
/// The map constructor taking a comparator: reads the comparator's byte, builds the container
/// proxy and initialises the tree. The second argument is not read. Returns `this`.
pub fn map_construct(e: &mut Engine, this: Ptr, comparator: Ptr, _allocator: u32) -> Ptr {
    let byte = u32::from(e.mem.u8(comparator.addr()));
    // The exe's frame: 0x4c bytes. The allocator goes by value in a slot made by `PUSH ECX`
    // while `ECX` holds the address of the byte at +0x1e, so that address is the word pushed.
    e.with_stack(0x4c, |e, frame| {
        let allocator = frame.addr() + 0x1e;
        typed_call!(FAMILY, 0x00b3_b9f0, map_proxy_new(e, this, byte, allocator));
        typed_call!(FAMILY, 0x00b3_b810, map_init(e, this));
    });
    this
}

// Typed from 00b3b810
/// The tree's `_Init`: builds the head node, marks it nil, points its parent, left and right
/// links at itself and sets the size to 0.
pub fn map_init(e: &mut Engine, this: Ptr) {
    let map = this.addr();
    let head = typed_call!(FAMILY, 0x00b3_b880, map_buy_head(e, this));
    e.mem.set_u32(map.wrapping_add(0x18), head);
    let head = e.mem.u32(map.wrapping_add(0x18));
    e.mem.set_u8(head.wrapping_add(0x2d), 1);
    let head = e.mem.u32(map.wrapping_add(0x18));
    let own = e.mem.u32(map.wrapping_add(0x18));
    e.mem.set_u32(head.wrapping_add(4), own);
    let head = e.mem.u32(map.wrapping_add(0x18));
    let own = e.mem.u32(map.wrapping_add(0x18));
    e.mem.set_u32(head, own);
    let head = e.mem.u32(map.wrapping_add(0x18));
    let own = e.mem.u32(map.wrapping_add(0x18));
    e.mem.set_u32(head.wrapping_add(8), own);
    e.mem.set_u32(map.wrapping_add(0x1c), 0);
}

// Typed from 00b3b880
/// The tree's `_Buyheadnode`: allocates the head node through the allocator at map + 0xc, clears
/// its three links (each only when the address is non-null), and sets the colour byte 1 and the
/// nil flag 0. Returns the node.
pub fn map_buy_head(e: &mut Engine, this: Ptr) -> u32 {
    let node = typed_call!(
        FAMILY,
        0x00b3_b9d0,
        map_allocate_head(e, Ptr::new(this.addr().wrapping_add(0xc)), 1u32)
    );
    if node != 0 {
        e.mem.set_u32(node, 0);
    }
    if node.wrapping_add(4) != 0 {
        e.mem.set_u32(node.wrapping_add(4), 0);
    }
    if node.wrapping_add(8) != 0 {
        e.mem.set_u32(node.wrapping_add(8), 0);
    }
    e.mem.set_u8(node.wrapping_add(0x2c), NODE_BLACK);
    e.mem.set_u8(node.wrapping_add(0x2d), 0);
    node
}

// Typed from 00b3b9d0
/// The tree's node allocator for the head node: `allocate(count, 0)`.
pub fn map_allocate_head(e: &mut Engine, _this: Ptr, count: u32) -> u32 {
    typed_call!(FAMILY, 0x00b3_b540, map_allocate_node(e, count, 0u32))
}

// Typed from 00b3b9f0
/// Builds the map's container proxy: a heap block whose first word points back at the map (a null
/// allocation stays null), stored in the map's first word. The comparator byte and the allocator
/// pointer are not read. Returns `this`.
pub fn map_proxy_new(e: &mut Engine, this: Ptr, _comparator: u32, _allocator: u32) -> Ptr {
    let block = e.call(PROXY_ALLOCATE, &args![1u32, 0u32]).u32();
    let proxy = if block != 0 {
        e.mem.set_u32(block, this.addr());
        block
    } else {
        0
    };
    e.mem.set_u32(this.addr(), proxy);
    this
}

// Typed from 00b3ba90
/// The map's `_Tidy`: erases every node (the range from the first node to the head), frees the
/// head node and clears the head pointer and the size.
pub fn map_tidy(e: &mut Engine, this: Ptr) {
    let map = this.addr();
    let head = map_head(e, map);
    if map == 0 {
        e.call(INVALID_PARAMETER, &args![]);
    }
    let end_proxy = e.mem.u32(map);
    let begin = node_left(e, map_head(e, map));
    if map == 0 {
        e.call(INVALID_PARAMETER, &args![]);
    }
    let begin_proxy = e.mem.u32(map);
    // The exe's frame (`SUB ESP,0x8c` under `EBP`): the erase result at +0x64.
    e.with_stack(0x8c, |e, frame| {
        let out = frame.addr() + 0x64;
        typed_call!(
            FAMILY,
            0x00b3_bb90,
            map_erase_range(e, this, Ptr::new(out), begin_proxy, begin, end_proxy, head)
        );
    });
    let head = map_head(e, map);
    e.call(OPERATOR_DELETE, &args![head]);
    e.mem.set_u32(map.wrapping_add(0x18), 0);
    e.mem.set_u32(map.wrapping_add(0x1c), 0);
}

// Typed from 00b3bb90
/// The tree's `erase(first, last)` (iterators as their two words): erasing the whole range, from
/// the first node to the head, clears the map and returns the first node. Otherwise each node in
/// the range is erased in turn, advancing the iterator first. Writes the iterator of the node
/// after the range to `out` and returns `out`.
pub fn map_erase_range(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    first_proxy: u32,
    first_node: u32,
    last_proxy: u32,
    last_node: u32,
) -> Ptr {
    let map = this.addr();
    let head = map_head(e, map);
    let begin = node_left(e, head);
    if map == 0 {
        e.call(INVALID_PARAMETER, &args![]);
    }
    let own_proxy = e.mem.u32(map);
    if first_proxy == 0 || first_proxy != own_proxy {
        e.call(INVALID_PARAMETER, &args![]);
    }
    if first_node == begin {
        let head = map_head(e, map);
        if map == 0 {
            e.call(INVALID_PARAMETER, &args![]);
        }
        let own_proxy = e.mem.u32(map);
        if last_proxy == 0 || last_proxy != own_proxy {
            e.call(INVALID_PARAMETER, &args![]);
        }
        if last_node == head {
            typed_call!(FAMILY, 0x00b3_9400, map_clear(e, this));
            let head = map_head(e, map);
            let leftmost = node_left(e, head);
            e.mem.set_u32(out.addr(), 0);
            e.mem.set_u32(out.addr() + 4, leftmost);
            if map == 0 {
                e.call(INVALID_PARAMETER, &args![]);
            }
            let proxy = e.mem.u32(map);
            e.mem.set_u32(out.addr(), proxy);
            return out;
        }
    }
    // The exe's frame: 0x78 bytes; the cursor is the `first` argument itself at +0x68, the erase
    // result at +0x3c.
    let node = e.with_stack(0x78, |e, frame| {
        let frame = frame.addr();
        let cursor = frame + 0x68;
        e.mem.set_u32(cursor, first_proxy);
        e.mem.set_u32(cursor + 4, first_node);
        if first_proxy == 0 || first_proxy != last_proxy {
            e.call(INVALID_PARAMETER, &args![]);
        }
        while e.mem.u32(cursor + 4) != last_node {
            let saved_proxy = e.mem.u32(cursor);
            let saved_node = e.mem.u32(cursor + 4);
            typed_call!(
                FAMILY,
                0x00b3_b100,
                map_iterator_increment(e, Ptr::new(cursor))
            );
            let erased = frame + 0x3c;
            typed_call!(
                FAMILY,
                0x00b3_bd80,
                map_erase_one(e, this, Ptr::new(erased), saved_proxy, saved_node)
            );
            if e.mem.u32(cursor) == 0 || e.mem.u32(cursor) != last_proxy {
                e.call(INVALID_PARAMETER, &args![]);
            }
        }
        e.mem.u32(cursor + 4)
    });
    e.mem.set_u32(out.addr(), 0);
    e.mem.set_u32(out.addr() + 4, node);
    if map == 0 {
        e.call(INVALID_PARAMETER, &args![]);
    }
    let proxy = e.mem.u32(map);
    e.mem.set_u32(out.addr(), proxy);
    out
}

// Typed from 00b3bd80
/// The tree's `erase(iterator)` (the iterator as its two words): erasing the head node throws;
/// otherwise the node is unlinked as in the standard red-black deletion, a black node's removal
/// repaired by recolouring and rotations, the key string tidied, the node freed and the size
/// reduced. Writes the iterator of the next node to `out` and returns `out`.
pub fn map_erase_one(e: &mut Engine, this: Ptr, out: Ptr, iterator_proxy: u32, node: u32) -> Ptr {
    let map = this.addr();
    if node_is_nil(e, node) {
        throw_with_text(
            e,
            MAP_ITERATOR_TEXT,
            MAP_ITERATOR_VTABLE,
            MAP_ITERATOR_THROW_INFO,
        );
    }
    let erased = node;
    // The exe's frame: 0x120 bytes; the iterator stepped is the argument itself at +0x118.
    let successor = e.with_stack(0x120, |e, frame| {
        let cursor = frame.addr() + 0x118;
        e.mem.set_u32(cursor, iterator_proxy);
        e.mem.set_u32(cursor + 4, node);
        typed_call!(
            FAMILY,
            0x00b3_b100,
            map_iterator_increment(e, Ptr::new(cursor))
        );
        e.mem.u32(cursor + 4)
    });
    let (y, x) = if node_is_nil(e, node_left(e, erased)) {
        (erased, node_right(e, erased))
    } else if node_is_nil(e, node_right(e, erased)) {
        (erased, node_left(e, erased))
    } else {
        (successor, node_right(e, successor))
    };
    let mut parent = node_parent(e, erased);
    if y == erased {
        if !node_is_nil(e, x) {
            e.mem.set_u32(x.wrapping_add(4), parent);
        }
        let head = map_head(e, map);
        if node_parent(e, head) == erased {
            e.mem.set_u32(head.wrapping_add(4), x);
        } else if node_left(e, parent) == erased {
            e.mem.set_u32(parent, x);
        } else {
            e.mem.set_u32(parent.wrapping_add(8), x);
        }
        let head = map_head(e, map);
        if node_left(e, head) == erased {
            let leftmost = if node_is_nil(e, x) {
                parent
            } else {
                let mut walk = x;
                while !node_is_nil(e, node_left(e, walk)) {
                    walk = node_left(e, walk);
                }
                walk
            };
            let head = map_head(e, map);
            e.mem.set_u32(head, leftmost);
        }
        let head = map_head(e, map);
        if node_right(e, head) == erased {
            let rightmost = if node_is_nil(e, x) {
                parent
            } else {
                let mut walk = x;
                while !node_is_nil(e, node_right(e, walk)) {
                    walk = node_right(e, walk);
                }
                walk
            };
            let head = map_head(e, map);
            e.mem.set_u32(head.wrapping_add(8), rightmost);
        }
    } else {
        let left = node_left(e, erased);
        e.mem.set_u32(left.wrapping_add(4), y);
        e.mem.set_u32(y, left);
        if y == node_right(e, erased) {
            parent = y;
        } else {
            parent = node_parent(e, y);
            if !node_is_nil(e, x) {
                e.mem.set_u32(x.wrapping_add(4), parent);
            }
            e.mem.set_u32(parent, x);
            let right = node_right(e, erased);
            e.mem.set_u32(y.wrapping_add(8), right);
            e.mem.set_u32(right.wrapping_add(4), y);
        }
        let head = map_head(e, map);
        if node_parent(e, head) == erased {
            e.mem.set_u32(head.wrapping_add(4), y);
        } else {
            let above = node_parent(e, erased);
            if node_left(e, above) == erased {
                e.mem.set_u32(above, y);
            } else {
                e.mem.set_u32(above.wrapping_add(8), y);
            }
        }
        let above = node_parent(e, erased);
        e.mem.set_u32(y.wrapping_add(4), above);
        // std::swap of the two colour bytes (the addresses always differ).
        let y_color = e.mem.u8(y.wrapping_add(0x2c));
        let erased_color = e.mem.u8(erased.wrapping_add(0x2c));
        e.mem.set_u8(y.wrapping_add(0x2c), erased_color);
        e.mem.set_u8(erased.wrapping_add(0x2c), y_color);
    }
    let mut x = x;
    if node_color(e, erased) == i32::from(NODE_BLACK) {
        let mut first_pass = true;
        loop {
            if !first_pass {
                parent = node_parent(e, x);
            }
            first_pass = false;
            let head = map_head(e, map);
            if x == node_parent(e, head) || node_color(e, x) != i32::from(NODE_BLACK) {
                break;
            }
            if x == node_left(e, parent) {
                let mut sibling = node_right(e, parent);
                if node_color(e, sibling) == i32::from(NODE_RED) {
                    set_node_color(e, sibling, NODE_BLACK);
                    set_node_color(e, parent, NODE_RED);
                    typed_call!(FAMILY, 0x00b3_b1d0, map_rotate_left(e, this, parent));
                    sibling = node_right(e, parent);
                }
                if node_is_nil(e, sibling) {
                    x = parent;
                } else if node_color(e, node_left(e, sibling)) == i32::from(NODE_BLACK)
                    && node_color(e, node_right(e, sibling)) == i32::from(NODE_BLACK)
                {
                    set_node_color(e, sibling, NODE_RED);
                    x = parent;
                } else {
                    if node_color(e, node_right(e, sibling)) == i32::from(NODE_BLACK) {
                        let inner = node_left(e, sibling);
                        set_node_color(e, inner, NODE_BLACK);
                        set_node_color(e, sibling, NODE_RED);
                        typed_call!(FAMILY, 0x00b3_b280, map_rotate_right(e, this, sibling));
                        sibling = node_right(e, parent);
                    }
                    let parent_color = e.mem.u8(parent.wrapping_add(0x2c));
                    set_node_color(e, sibling, parent_color);
                    set_node_color(e, parent, NODE_BLACK);
                    let outer = node_right(e, sibling);
                    set_node_color(e, outer, NODE_BLACK);
                    typed_call!(FAMILY, 0x00b3_b1d0, map_rotate_left(e, this, parent));
                    break;
                }
            } else {
                let mut sibling = node_left(e, parent);
                if node_color(e, sibling) == i32::from(NODE_RED) {
                    set_node_color(e, sibling, NODE_BLACK);
                    set_node_color(e, parent, NODE_RED);
                    typed_call!(FAMILY, 0x00b3_b280, map_rotate_right(e, this, parent));
                    sibling = node_left(e, parent);
                }
                if node_is_nil(e, sibling) {
                    x = parent;
                } else if node_color(e, node_right(e, sibling)) == i32::from(NODE_BLACK)
                    && node_color(e, node_left(e, sibling)) == i32::from(NODE_BLACK)
                {
                    set_node_color(e, sibling, NODE_RED);
                    x = parent;
                } else {
                    if node_color(e, node_left(e, sibling)) == i32::from(NODE_BLACK) {
                        let inner = node_right(e, sibling);
                        set_node_color(e, inner, NODE_BLACK);
                        set_node_color(e, sibling, NODE_RED);
                        typed_call!(FAMILY, 0x00b3_b1d0, map_rotate_left(e, this, sibling));
                        sibling = node_left(e, parent);
                    }
                    let parent_color = e.mem.u8(parent.wrapping_add(0x2c));
                    set_node_color(e, sibling, parent_color);
                    set_node_color(e, parent, NODE_BLACK);
                    let outer = node_left(e, sibling);
                    set_node_color(e, outer, NODE_BLACK);
                    typed_call!(FAMILY, 0x00b3_b280, map_rotate_right(e, this, parent));
                    break;
                }
            }
        }
        set_node_color(e, x, NODE_BLACK);
    }
    e.call(STRING_TIDY, &args![erased.wrapping_add(0xc), 1u32, 0u32]);
    if DESTRUCTOR_FREES {
        e.call(OPERATOR_DELETE, &args![erased]);
    }
    e.call(OPERATOR_DELETE, &args![erased]);
    if e.mem.u32(map.wrapping_add(0x1c)) > 0 {
        let size = e.mem.u32(map.wrapping_add(0x1c)).wrapping_sub(1);
        e.mem.set_u32(map.wrapping_add(0x1c), size);
    }
    e.mem.set_u32(out.addr(), 0);
    e.mem.set_u32(out.addr() + 4, successor);
    if map == 0 {
        e.call(INVALID_PARAMETER, &args![]);
    }
    let proxy = e.mem.u32(map);
    e.mem.set_u32(out.addr(), proxy);
    out
}
