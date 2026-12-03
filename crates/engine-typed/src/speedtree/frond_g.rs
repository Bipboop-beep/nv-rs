//! The frond engine's `CVec3` and `CRotTransform` helpers and its `std::vector` template code
//! (the Xbox PDB source unit `SpeedTree/frondengine`), native, seventh group: the `CVec3`
//! constructor, the rotation about X, the `CIdvBezierSpline` field assignment, the
//! `std::vector<CVec>` and `std::vector<float>` assignments, the guide/texture vector
//! constructors and destructors, a `CVec` range copy and the checked const-iterator constructor.
//!
//! The family runs on both thread kinds; the x87 steps go through engine-core's helpers (or
//! [`super::branch`]'s, which round at the running thread's precision) and a float copied through
//! the x87 stack is quieted as the x87 quiets it.

use super::branch::{self, checked_iterator, vector_len, OPERATOR_DELETE};
use super::FAMILY;
use engine_core::ptr::Ptr;
use engine_core::x87::x87_quiet_bits;
use engine_core::{args, typed_call, Engine};

/// `std::vector` fields: the first element, the last element and the end of storage.
const FIRST: u32 = 0x0c;
const LAST: u32 = 0x10;
const END: u32 = 0x14;

/// The proxy allocation of the checked-iterator `std::vector` constructor (`0044d670`, `cdecl`,
/// `(1, 0)`).
const ALLOCATE_PROXY: u32 = 0x0044_d670;
/// The empty destructor shared by many types (`00aa7830`).
const TRIVIAL_DESTRUCTOR: u32 = 0x00aa_7830;

/// The `std::vector<CVec>` helpers of `operator=` (`00b1d130`): clear (`00b1e750`), assign over
/// a range (`00b236a0`), construct a range at the end (`00b25a90`) and reserve (`00b1f590`).
const VECTOR_CLEAR: u32 = 0x00b1_e750;
const VECTOR_ASSIGN_RANGE: u32 = 0x00b2_36a0;
const VECTOR_CONSTRUCT_RANGE: u32 = 0x00b2_5a90;
const VECTOR_RESERVE: u32 = 0x00b1_f590;

/// The `std::vector<float>` helpers of `operator=` (`00b1d5d0`): clear (`0044a0a0`), copy a range
/// (`0044d600`), construct a range at the end (`0060c320`) and reserve (`0044a240`).
const FLOAT_VECTOR_CLEAR: u32 = 0x0044_a0a0;
const FLOAT_COPY_RANGE: u32 = 0x0044_d600;
const FLOAT_CONSTRUCT_RANGE: u32 = 0x0060_c320;
const FLOAT_RESERVE: u32 = 0x0044_a240;

/// The reserve of the guide vector (`00b1eb00`) and of the texture vector (`00b1f920`), and their
/// tidies (`00b1ec70`, `00b1f650` for the guide-lod vector, `00b1f9e0`).
const GUIDE_VECTOR_RESERVE: u32 = 0x00b1_eb00;
const TEXTURE_VECTOR_RESERVE: u32 = 0x00b1_f920;
const GUIDE_VECTOR_TIDY: u32 = 0x00b1_ec70;
const GUIDE_LOD_VECTOR_TIDY: u32 = 0x00b1_f650;
const TEXTURE_VECTOR_TIDY: u32 = 0x00b1_f9e0;

/// The C runtime's `cos` and `sin`.
const COS: u32 = 0x00ec_9f30;
const SIN: u32 = 0x00ec_a060;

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

/// The checked-iterator `std::vector` constructor: allocates the proxy (`0044d670`), points its
/// first word back at the vector (none when the allocation fails), stores it as the vector's
/// proxy and calls `reserve` (`this`, 0). Returns `this`.
fn construct_vector(e: &mut Engine, this: Ptr, reserve: u32) -> Ptr {
    let proxy = e.call(ALLOCATE_PROXY, &args![1u32, 0u32]).u32();
    if proxy != 0 {
        e.mem.set_u32(proxy, this.addr());
    }
    e.mem.set_u32(this.addr(), proxy);
    e.call(reserve, &args![this, 0u32]);
    this
}

// Typed from 00b1ada0
/// `CVec3::CVec3(x, y, z)` (the engine map gives it no name): stores the three floats (each
/// through the x87 stack) and returns `this`.
pub fn vec3_construct(e: &mut Engine, this: Ptr, x: f32, y: f32, z: f32) -> Ptr {
    let base = this.addr();
    e.mem.set_u32(base, x87_quiet_bits(x.to_bits()));
    e.mem
        .set_u32(base.wrapping_add(4), x87_quiet_bits(y.to_bits()));
    e.mem
        .set_u32(base.wrapping_add(8), x87_quiet_bits(z.to_bits()));
    this
}

// Typed from 00b1ae00
/// Multiplies `this` on the left by the rotation about the X axis,
/// `[1, 0, 0; 0, c, s; 0, -s, c]` with `c` and `s` the cosine and sine of the angle divided by
/// the angle divisor (`010a4d90`), each rounded to a float (the engine map gives it no name; the
/// exe returns nothing): `this = rotation * this` through the matrix product (`00b12940`).
pub fn rotate_x(e: &mut Engine, this: Ptr, angle: f32) {
    e.with_stack(0x48, |e, frame| {
        let rotation = frame.addr();
        let product = frame.addr() + 0x24;
        typed_call!(FAMILY, 0x00b1_2af0, branch::identity(e, Ptr::new(rotation)));
        let cosine = branch::scaled_trig(e, COS, angle);
        let sine = branch::scaled_trig(e, SIN, angle);
        e.mem.set_f32(rotation, 1.0);
        e.mem.set_f32(rotation.wrapping_add(4), 0.0);
        e.mem.set_f32(rotation.wrapping_add(8), 0.0);
        e.mem.set_f32(rotation.wrapping_add(12), 0.0);
        e.mem.set_f32(rotation.wrapping_add(16), cosine);
        e.mem.set_f32(rotation.wrapping_add(20), sine);
        e.mem.set_f32(rotation.wrapping_add(24), 0.0);
        e.mem
            .set_u32(rotation.wrapping_add(28), sine.to_bits() ^ 0x8000_0000);
        e.mem.set_f32(rotation.wrapping_add(32), cosine);
        let result = typed_call!(
            FAMILY,
            0x00b1_2940,
            branch::matrix_product(e, Ptr::new(rotation), Ptr::new(product), this)
        )
        .addr();
        branch::copy_words(e, this.addr(), result, 9);
    });
}

// Typed from 00b1c7a0
/// The assignment of a `CIdvBezierSpline`'s fields (called from its constructor code at
/// `00b37794` and from `00b377c0`; the engine map gives it no name, so the identity is
/// unconfirmed): copies the three floats at `+0` (through the x87 stack) and the five vectors:
/// the `CVec` vectors at `+0x0C`, `+0x24`, `+0x54` and `+0x6C` (`00b1d130`) and the float
/// vector at `+0x3C` (`00b1d5d0`). Returns `this`.
pub fn spline_assign(e: &mut Engine, this: Ptr, other: Ptr) -> Ptr {
    let (t, o) = (this.addr(), other.addr());
    for offset in [0u32, 4, 8] {
        branch::copy_float(e, t.wrapping_add(offset), o.wrapping_add(offset));
    }
    typed_call!(
        FAMILY,
        0x00b1_d130,
        cvec_vector_assign(
            e,
            Ptr::new(t.wrapping_add(0x0c)),
            Ptr::new(o.wrapping_add(0x0c))
        )
    );
    typed_call!(
        FAMILY,
        0x00b1_d130,
        cvec_vector_assign(
            e,
            Ptr::new(t.wrapping_add(0x24)),
            Ptr::new(o.wrapping_add(0x24))
        )
    );
    typed_call!(
        FAMILY,
        0x00b1_d5d0,
        float_vector_assign(
            e,
            Ptr::new(t.wrapping_add(0x3c)),
            Ptr::new(o.wrapping_add(0x3c))
        )
    );
    typed_call!(
        FAMILY,
        0x00b1_d130,
        cvec_vector_assign(
            e,
            Ptr::new(t.wrapping_add(0x54)),
            Ptr::new(o.wrapping_add(0x54))
        )
    );
    typed_call!(
        FAMILY,
        0x00b1_d130,
        cvec_vector_assign(
            e,
            Ptr::new(t.wrapping_add(0x6c)),
            Ptr::new(o.wrapping_add(0x6c))
        )
    );
    this
}

// Typed from 00b1d130
/// `std::vector<CVec>::operator=` (the engine map gives it no name; 0x18-byte elements whose
/// destructor `00aa7830` does nothing). Nothing happens for a self-assignment; an empty source
/// clears the target (`00b1e750`); a source no longer than the target is copied over it
/// (`00b23e80`), the surplus elements destroyed and the end set after the copy; a source that
/// fits in the capacity is assigned over the existing elements (`00b236a0`) and the rest
/// constructed at the end (`00b25a90`); otherwise the old storage is destroyed and freed, the
/// source's size reserved (`00b1f590`) and the whole source constructed in it. Returns `this`.
pub fn cvec_vector_assign(e: &mut Engine, this: Ptr, other: Ptr) -> Ptr {
    let (t, o) = (this.addr(), other.addr());
    if t == o {
        return this;
    }
    if vector_len(e, o, 0x18) == 0 {
        e.call(VECTOR_CLEAR, &args![this]);
        return this;
    }
    let source = vector_len(e, o, 0x18);
    let current = vector_len(e, t, 0x18);
    if source <= current {
        let first = e.mem.u32(o.wrapping_add(FIRST));
        let last = e.mem.u32(o.wrapping_add(LAST));
        let target = e.mem.u32(t.wrapping_add(FIRST));
        // The three bytes the exe pushes after the three words are uninitialised stack.
        let copied_end = typed_call!(
            FAMILY,
            0x00b2_3e80,
            cvec_range_copy(e, first, last, target, 0, 0, 0)
        );
        let old_last = e.mem.u32(t.wrapping_add(LAST));
        let mut element = copied_end;
        while element != old_last {
            e.call(TRIVIAL_DESTRUCTOR, &args![element]);
            // `XOR EAX,EAX; AND EAX,1`: the delete flag is the constant 0.
            element = element.wrapping_add(0x18);
        }
        let end = vector_len(e, o, 0x18)
            .wrapping_mul(0x18)
            .wrapping_add(e.mem.u32(t.wrapping_add(FIRST)));
        e.mem.set_u32(t.wrapping_add(LAST), end);
        return this;
    }
    let capacity = vector_capacity(e, t, 0x18);
    if source <= capacity {
        let middle = vector_len(e, t, 0x18)
            .wrapping_mul(0x18)
            .wrapping_add(e.mem.u32(o.wrapping_add(FIRST)));
        let (first, target) = (
            e.mem.u32(o.wrapping_add(FIRST)),
            e.mem.u32(t.wrapping_add(FIRST)),
        );
        e.call(VECTOR_ASSIGN_RANGE, &args![first, middle, target]);
        let (end, last) = (
            e.mem.u32(t.wrapping_add(LAST)),
            e.mem.u32(o.wrapping_add(LAST)),
        );
        let result = e
            .call(
                VECTOR_CONSTRUCT_RANGE,
                &args![middle, last, end, t.wrapping_add(8), 0u32, 0u32],
            )
            .u32();
        e.mem.set_u32(t.wrapping_add(LAST), result);
        return this;
    }
    if e.mem.u32(t.wrapping_add(FIRST)) != 0 {
        let first = e.mem.u32(t.wrapping_add(FIRST));
        let last = e.mem.u32(t.wrapping_add(LAST));
        let mut element = first;
        while element != last {
            e.call(TRIVIAL_DESTRUCTOR, &args![element]);
            element = element.wrapping_add(0x18);
        }
        e.call(OPERATOR_DELETE, &args![first]);
    }
    let size = vector_len(e, o, 0x18);
    if e.call(VECTOR_RESERVE, &args![this, size]).bool() {
        let target = e.mem.u32(t.wrapping_add(FIRST));
        let (first, last) = (
            e.mem.u32(o.wrapping_add(FIRST)),
            e.mem.u32(o.wrapping_add(LAST)),
        );
        let result = e
            .call(
                VECTOR_CONSTRUCT_RANGE,
                &args![first, last, target, t.wrapping_add(8), 0u32, 0u32],
            )
            .u32();
        e.mem.set_u32(t.wrapping_add(LAST), result);
    }
    this
}

// Typed from 00b1d5d0
/// `std::vector<float>::operator=` (the engine map gives it no name; 4-byte elements): nothing
/// happens for a self-assignment; an empty source clears the target (`0044a0a0`); a source no
/// longer than the target is copied over it (`0044d600`: first, last, destination) and the end
/// set after the copy; a source that fits in the capacity is copied over the existing elements
/// and the rest constructed at the end (`0060c320`: first, last, destination, the allocator at
/// `+8`); otherwise the old storage is freed, the new size reserved (`0044a240`) and the whole
/// source constructed in it. Returns `this`.
pub fn float_vector_assign(e: &mut Engine, this: Ptr, other: Ptr) -> Ptr {
    let (t, o) = (this.addr(), other.addr());
    if t == o {
        return this;
    }
    if vector_len(e, o, 4) == 0 {
        e.call(FLOAT_VECTOR_CLEAR, &args![this]);
        return this;
    }
    let source = vector_len(e, o, 4);
    let current = vector_len(e, t, 4);
    if source <= current {
        let (first, last, target) = (
            e.mem.u32(o.wrapping_add(FIRST)),
            e.mem.u32(o.wrapping_add(LAST)),
            e.mem.u32(t.wrapping_add(FIRST)),
        );
        e.call(FLOAT_COPY_RANGE, &args![first, last, target]);
        let end = e
            .mem
            .u32(t.wrapping_add(FIRST))
            .wrapping_add(vector_len(e, o, 4).wrapping_mul(4));
        e.mem.set_u32(t.wrapping_add(LAST), end);
        return this;
    }
    let capacity = vector_capacity(e, t, 4);
    if source <= capacity {
        let middle = e
            .mem
            .u32(o.wrapping_add(FIRST))
            .wrapping_add(vector_len(e, t, 4).wrapping_mul(4));
        let (first, target) = (
            e.mem.u32(o.wrapping_add(FIRST)),
            e.mem.u32(t.wrapping_add(FIRST)),
        );
        e.call(FLOAT_COPY_RANGE, &args![first, middle, target]);
        let (end, last) = (
            e.mem.u32(t.wrapping_add(LAST)),
            e.mem.u32(o.wrapping_add(LAST)),
        );
        let result = e
            .call(
                FLOAT_CONSTRUCT_RANGE,
                &args![middle, last, end, t.wrapping_add(8)],
            )
            .u32();
        e.mem.set_u32(t.wrapping_add(LAST), result);
    } else {
        if e.mem.u32(t.wrapping_add(FIRST)) != 0 {
            let storage = e.mem.u32(t.wrapping_add(FIRST));
            e.call(OPERATOR_DELETE, &args![storage]);
        }
        let size = vector_len(e, o, 4);
        if e.call(FLOAT_RESERVE, &args![this, size]).bool() {
            let (target, last, first) = (
                e.mem.u32(t.wrapping_add(FIRST)),
                e.mem.u32(o.wrapping_add(LAST)),
                e.mem.u32(o.wrapping_add(FIRST)),
            );
            let result = e
                .call(
                    FLOAT_CONSTRUCT_RANGE,
                    &args![first, last, target, t.wrapping_add(8)],
                )
                .u32();
            e.mem.set_u32(t.wrapping_add(LAST), result);
        }
    }
    this
}

// Typed from 00b1d8a0
/// The constructor of the guide vector (`std::vector<SFrondGuide>`, the engine map gives it no
/// name): allocates the checked-iterator proxy pointing back at the vector and reserves
/// nothing (`00b1eb00`, 0). Returns `this`.
pub fn guide_vector_construct(e: &mut Engine, this: Ptr) -> Ptr {
    construct_vector(e, this, GUIDE_VECTOR_RESERVE)
}

// Typed from 00b1da90
/// The destructor of the guide vector (the engine map gives it no name): tidies it (`00b1ec70`)
/// and frees its proxy.
pub fn guide_vector_destruct(e: &mut Engine, this: Ptr) {
    e.call(GUIDE_VECTOR_TIDY, &args![this]);
    let proxy = e.mem.u32(this.addr());
    e.call(OPERATOR_DELETE, &args![proxy]);
}

// Typed from 00b1df10
/// The destructor of the guide-lod vector (a vector of guide vectors; the engine map gives it no
/// name): tidies it (`00b1f650`) and frees its proxy.
pub fn guide_lod_vector_destruct(e: &mut Engine, this: Ptr) {
    e.call(GUIDE_LOD_VECTOR_TIDY, &args![this]);
    let proxy = e.mem.u32(this.addr());
    e.call(OPERATOR_DELETE, &args![proxy]);
}

// Typed from 00b1e090
/// The constructor of the texture vector (`std::vector<SFrondTexture>`, the engine map gives it
/// no name): allocates the checked-iterator proxy pointing back at the vector and reserves
/// nothing (`00b1f920`, 0). Returns `this`.
pub fn texture_vector_construct(e: &mut Engine, this: Ptr) -> Ptr {
    construct_vector(e, this, TEXTURE_VECTOR_RESERVE)
}

// Typed from 00b1e170
/// The destructor of the texture vector (the engine map gives it no name): tidies it
/// (`00b1f9e0`) and frees its proxy.
pub fn texture_vector_destruct(e: &mut Engine, this: Ptr) {
    e.call(TEXTURE_VECTOR_TIDY, &args![this]);
    let proxy = e.mem.u32(this.addr());
    e.call(OPERATOR_DELETE, &args![proxy]);
}

// Typed from 00b23e80
/// Copies the 0x18-byte elements [`first`, `last`) to `destination` one after the other (six
/// words each; the engine map gives it no name; `cdecl`, six words, the last three never read)
/// and returns the end of the copy, `destination + count * 0x18`.
pub fn cvec_range_copy(
    e: &mut Engine,
    first: u32,
    last: u32,
    destination: u32,
    _unused_3: u32,
    _unused_4: u32,
    _unused_5: u32,
) -> u32 {
    let count = (last.wrapping_sub(first) as i32) / 0x18;
    let end = (count as u32).wrapping_mul(0x18).wrapping_add(destination);
    let mut source = first;
    let mut target = destination;
    while source != last {
        branch::copy_words(e, target, source, 6);
        source = source.wrapping_add(0x18);
        target = target.wrapping_add(0x18);
    }
    end
}

// Typed from 00b42980
/// `std::_Vector_const_iterator<SFrondGuide>`'s constructor (Xbox PDB name): the iterator at
/// `this` (proxy at `+0`, position at `+4`) for `position` in `vector`; clears the proxy first,
/// takes the invalid-parameter path unless the vector exists and `position` lies between its
/// first and last pointers, then stores the vector's proxy and the position. Returns `this`.
pub fn const_iterator(e: &mut Engine, this: Ptr, position: u32, vector: Ptr) -> Ptr {
    e.mem.set_u32(this.addr(), 0);
    let proxy = checked_iterator(e, vector.addr(), position);
    e.mem.set_u32(this.addr(), proxy);
    e.mem.set_u32(this.addr().wrapping_add(4), position);
    this
}
