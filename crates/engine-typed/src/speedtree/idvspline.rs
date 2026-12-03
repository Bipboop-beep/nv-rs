//! SpeedTree's Bezier spline and `CVec` (the Xbox PDB unit `SpeedTree/idvspline`), native:
//! `CIdvBezierSpline`'s construction (from a name, and the copy), destruction, the cache clear,
//! evaluation, parsing, `AddPoint`, the 500-sample table and the point on the Bezier chain, and
//! `CVec`'s two constructors and its normalise, add, subtract and scale.
//!
//! **Threads.** Tree geometry is built on the loaders' task threads and on main (see [`super`]):
//! [`engine_core::typed::Threads::Both`]. **Floats.** Each x87 step through engine-core's helpers,
//! in the exe's order, rounded at the running thread's precision; a float copied through the x87
//! stack is quieted as the x87 quiets it. A float becomes an integer through `_ftol2` (the crt
//! family), never an `as` cast.
//!
//! The PC `std::vector` is 0x18 bytes (the iterator-debugging proxy at `+0`, the first, last and
//! end pointers at `+0xc`, `+0x10`, `+0x14`); the PC spline is therefore 0x84 bytes.

use super::branch::{INVALID_PARAMETER, OPERATOR_DELETE, OPERATOR_NEW};
use super::{frond_g, idvspline_map, idvspline_vector, FAMILY};
use engine_core::ptr::Ptr;
use engine_core::x87::{x87_quiet, x87_quiet_bits, x87_store32};
use engine_core::{args, typed_call, Engine};

/// `_atexit(function)` (`cdecl`, `00ec658f`).
const ATEXIT: u32 = 0x00ec_658f;
/// `isspace(int)`, `sscanf(buffer, format, ...)`, `strlen`, `strcmp`, `atof` and `atol`.
const ISSPACE: u32 = 0x00ec_8965;
const SSCANF: u32 = 0x00ec_a4a6;
const STRLEN: u32 = 0x00ec_6130;
const STRCMP: u32 = 0x00ec_6da0;
const ATOF: u32 = 0x00ec_a573;
const ATOL: u32 = 0x00ec_a6d3;
/// `"%s"`, `"BezierSpline"`.
const FORMAT_STRING: u32 = 0x0101_9f08;
const BEZIER_SPLINE_TAG: u32 = 0x010a_57e8;
/// `499.0` (`double`), `1/499` (`float`) and `0.5` (`double`).
const SAMPLE_SCALE: u32 = 0x010a_57e0;
const SAMPLE_SPACING: u32 = 0x010a_57dc;
const HALF: u32 = 0x0101_1588;

/// The cache of splines by name (`std::map<std::string, CIdvBezierSpline*>`) and its head slot.
const SPLINE_CACHE: u32 = 0x011f_8e2c;
const SPLINE_CACHE_HEAD: u32 = 0x011f_8e44;
/// The iterator `operator!=`.
const ITERATOR_NOT_EQUAL: u32 = 0x00b1_6830;
/// The vector constructors and teardown helpers.
const VECTOR_CVEC_CONSTRUCT: u32 = 0x00b3_1270;
const VECTOR_FLOAT_CONSTRUCT: u32 = 0x0044_9fd0;
const VECTOR_FLOAT_TIDY: u32 = 0x0065_f240;
const VECTOR_FLOAT_PUSH_BACK: u32 = 0x0065_78e0;
const VECTOR_CVEC_CLEAR: u32 = 0x00b1_e750;
/// `CVec`'s default and sized constructors and `Length`.
const CVEC_DEFAULT: u32 = 0x00b3_c470;
const CVEC_SIZED: u32 = 0x00b3_c4b0;
const CVEC_LENGTH: u32 = 0x00b3_c5a0;
/// The empty destructor shared by many types.
const TRIVIAL_DESTRUCTOR: u32 = 0x00aa_7830;
/// `CIdvRandom`'s constructor and `GetUniform`.
const RANDOM_CONSTRUCTOR: u32 = 0x00b3_f100;
const RANDOM_GET_UNIFORM: u32 = 0x00b3_f130;
/// The static `CIdvRandom`s of `Evaluate` and `ScaledVariance`: object, init flag, destructor.
const EVALUATE_RANDOM: (u32, u32, u32) = (0x011f_8e10, 0x011f_8e14, 0x00fd_c700);
const VARIANCE_RANDOM: (u32, u32, u32) = (0x011f_8e18, 0x011f_8e1c, 0x00fd_c710);

/// `CIdvBezierSpline`'s fields.
const SPLINE_MIN: u32 = 0x00;
const SPLINE_MAX: u32 = 0x04;
const SPLINE_VARIANCE: u32 = 0x08;
const CONTROL_POINTS: u32 = 0x0c;
const CONTROL_POINT_TANGENTS: u32 = 0x24;
const CONTROL_POINT_TANGENT_LENGTHS: u32 = 0x3c;
const EVENLY_SPACED_POINTS: u32 = 0x54;
const SPLINE_POINTS: u32 = 0x6c;

/// A `std::vector`'s first, last and end pointers.
const FIRST: u32 = 0x0c;
const LAST: u32 = 0x10;

/// The element count of the vector at `vector`, `(last - first) / stride` by the signed
/// division the exe does.
fn element_count(e: &Engine, vector: u32, stride: i32) -> i32 {
    let first = e.mem.u32(vector.wrapping_add(FIRST));
    let last = e.mem.u32(vector.wrapping_add(LAST));
    (last.wrapping_sub(first) as i32) / stride
}

/// The checked vector access: the invalid-parameter handler runs unless `index` is below `count`
/// (an unsigned compare).
fn check_index(e: &mut Engine, index: u32, count: i32) {
    if index >= count as u32 {
        e.call(INVALID_PARAMETER, &args![]);
    }
}

/// The address of element `index` of the `CVec` vector at `vector`.
fn cvec_element(e: &Engine, vector: u32, index: u32) -> u32 {
    index
        .wrapping_mul(0x18)
        .wrapping_add(e.mem.u32(vector.wrapping_add(FIRST)))
}

/// The six words of a `CVec` copied from `from` to `to`.
fn copy_cvec(e: &mut Engine, from: u32, to: u32) {
    for i in 0..6 {
        let word = e.mem.u32(from.wrapping_add(4 * i));
        e.mem.set_u32(to.wrapping_add(4 * i), word);
    }
}

/// The data of a `std::string` (`c_str()`).
fn string_data(e: &Engine, string: u32) -> u32 {
    if e.mem.u32(string.wrapping_add(0x18)) < 0x10 {
        string.wrapping_add(4)
    } else {
        e.mem.u32(string.wrapping_add(4))
    }
}

/// `x87 FLD f32 / FSUB / FMUL / FADD / FSTP f32`: `(b - a) * t + a` in double precision from the
/// quieted `a`, rounded to `f32`.
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    let a = x87_quiet(a);
    narrow((b as f64 - a as f64) * t as f64 + a as f64)
}

/// `FSTP dword`: an x87 value stored as a float, rounded at the running thread's precision.
#[inline]
fn narrow(value: f64) -> f32 {
    f32::from_bits(x87_store32(value))
}

/// The first use of a function-local static `CIdvRandom`.
fn init_static_random(e: &mut Engine, (object, flag, destructor): (u32, u32, u32)) {
    if e.global::<u32>(flag) & 1 == 0 {
        let flags = e.global::<u32>(flag);
        e.set_global(flag, flags | 1);
        e.call(RANDOM_CONSTRUCTOR, &args![object]);
        e.call(ATEXIT, &args![destructor]);
    }
}

/// `_ftol2` of an x87 value: the full EAX.
fn ftol_u32(e: &mut Engine, value: f64) -> u32 {
    crate::crt::low_word(typed_call!(
        crate::crt::FAMILY,
        0x00ec_62c0,
        crate::crt::math::ftol2_sse(e, value)
    ))
}

/// `_ftol2` of an x87 value read as a signed integer.
fn ftol_i32(e: &mut Engine, value: f64) -> i32 {
    crate::crt::signed(ftol_u32(e, value))
}

// Typed from 00b37660
/// `CIdvBezierSpline::CIdvBezierSpline(const std::string& name)` (Xbox PDB): builds the five empty
/// vectors, then looks `name` up in the cache. A miss parses the text, builds the 500 samples and
/// caches a copy (a null pointer when the allocation fails); a hit assigns the cached spline.
pub fn construct(e: &mut Engine, this: Ptr, name: Ptr) -> Ptr {
    let base = this.addr();
    e.call(
        VECTOR_CVEC_CONSTRUCT,
        &args![base.wrapping_add(CONTROL_POINTS)],
    );
    e.call(
        VECTOR_CVEC_CONSTRUCT,
        &args![base.wrapping_add(CONTROL_POINT_TANGENTS)],
    );
    e.call(
        VECTOR_FLOAT_CONSTRUCT,
        &args![base.wrapping_add(CONTROL_POINT_TANGENT_LENGTHS)],
    );
    e.call(
        VECTOR_CVEC_CONSTRUCT,
        &args![base.wrapping_add(EVENLY_SPACED_POINTS)],
    );
    e.call(
        VECTOR_CVEC_CONSTRUCT,
        &args![base.wrapping_add(SPLINE_POINTS)],
    );
    let slot = typed_call!(
        FAMILY,
        0x00b3_9210,
        idvspline_map::map_index(e, Ptr::new(SPLINE_CACHE), name)
    );
    let cached = e.mem.u32(slot);
    if cached == 0 {
        typed_call!(FAMILY, 0x00b3_7cc0, parse(e, this, name));
        typed_call!(FAMILY, 0x00b3_8430, resample(e, this, 500));
        let object = e.call(OPERATOR_NEW, &args![0x84u32]).u32();
        let copy = if object == 0 {
            0
        } else {
            typed_call!(
                FAMILY,
                0x00b3_77c0,
                copy_construct(e, Ptr::new(object), this)
            )
            .addr()
        };
        let slot = typed_call!(
            FAMILY,
            0x00b3_9210,
            idvspline_map::map_index(e, Ptr::new(SPLINE_CACHE), name)
        );
        e.mem.set_u32(slot, copy);
    } else {
        typed_call!(
            FAMILY,
            0x00b1_c7a0,
            frond_g::spline_assign(e, this, Ptr::new(cached))
        );
    }
    this
}

// Typed from 00b377c0
/// `CIdvBezierSpline::CIdvBezierSpline(const CIdvBezierSpline&)`: the five empty vectors, then the
/// field-wise assignment from `other`.
pub fn copy_construct(e: &mut Engine, this: Ptr, other: Ptr) -> Ptr {
    let base = this.addr();
    e.call(
        VECTOR_CVEC_CONSTRUCT,
        &args![base.wrapping_add(CONTROL_POINTS)],
    );
    e.call(
        VECTOR_CVEC_CONSTRUCT,
        &args![base.wrapping_add(CONTROL_POINT_TANGENTS)],
    );
    e.call(
        VECTOR_FLOAT_CONSTRUCT,
        &args![base.wrapping_add(CONTROL_POINT_TANGENT_LENGTHS)],
    );
    e.call(
        VECTOR_CVEC_CONSTRUCT,
        &args![base.wrapping_add(EVENLY_SPACED_POINTS)],
    );
    e.call(
        VECTOR_CVEC_CONSTRUCT,
        &args![base.wrapping_add(SPLINE_POINTS)],
    );
    typed_call!(FAMILY, 0x00b1_c7a0, frond_g::spline_assign(e, this, other));
    this
}

// Typed from 00b37880
/// `CIdvBezierSpline::~CIdvBezierSpline`: destroys the five vectors in reverse order, each tidied
/// and its container proxy freed.
pub fn destruct(e: &mut Engine, this: Ptr) {
    let base = this.addr();
    for field in [SPLINE_POINTS, EVENLY_SPACED_POINTS] {
        let vector = base.wrapping_add(field);
        typed_call!(
            FAMILY,
            0x00b3_97f0,
            idvspline_vector::cvec_vector_tidy(e, Ptr::new(vector))
        );
        let proxy = e.mem.u32(vector);
        e.call(OPERATOR_DELETE, &args![proxy]);
    }
    let lengths = base.wrapping_add(CONTROL_POINT_TANGENT_LENGTHS);
    e.call(VECTOR_FLOAT_TIDY, &args![lengths]);
    let proxy = e.mem.u32(lengths);
    e.call(OPERATOR_DELETE, &args![proxy]);
    for field in [CONTROL_POINT_TANGENTS, CONTROL_POINTS] {
        let vector = base.wrapping_add(field);
        typed_call!(
            FAMILY,
            0x00b3_97f0,
            idvspline_vector::cvec_vector_tidy(e, Ptr::new(vector))
        );
        let proxy = e.mem.u32(vector);
        e.call(OPERATOR_DELETE, &args![proxy]);
    }
}

// Typed from 00b37a00
/// Empties the spline cache: every cached spline is destroyed and freed, its slot cleared, then
/// the map is cleared.
pub fn clear_cache(e: &mut Engine) {
    // The exe's frame: the iterator at +0x34 and the end iterator at +0x2c.
    e.with_stack(0x3c, |e, frame| {
        let frame = frame.addr();
        let iterator = frame + 0x34;
        typed_call!(
            FAMILY,
            0x00b3_93b0,
            idvspline_map::map_begin(e, Ptr::new(SPLINE_CACHE), Ptr::new(iterator))
        );
        let end = frame + 0x2c;
        loop {
            let head = e.mem.u32(SPLINE_CACHE_HEAD);
            let proxy = e.mem.u32(SPLINE_CACHE);
            e.mem.set_u32(end, proxy);
            e.mem.set_u32(end + 4, head);
            if !e.call(ITERATOR_NOT_EQUAL, &args![iterator, end]).bool() {
                break;
            }
            let pair = typed_call!(
                FAMILY,
                0x00b3_b090,
                idvspline_map::map_iterator_value(e, Ptr::new(iterator))
            );
            let spline = e.mem.u32(pair.wrapping_add(0x1c));
            if spline != 0 {
                typed_call!(FAMILY, 0x00b3_7880, destruct(e, Ptr::new(spline)));
                e.call(OPERATOR_DELETE, &args![spline]);
            }
            let pair = typed_call!(
                FAMILY,
                0x00b3_b090,
                idvspline_map::map_iterator_value(e, Ptr::new(iterator))
            );
            e.mem.set_u32(pair.wrapping_add(0x1c), 0);
            typed_call!(
                FAMILY,
                0x00b3_b100,
                idvspline_map::map_iterator_increment(e, Ptr::new(iterator))
            );
        }
        typed_call!(
            FAMILY,
            0x00b3_9400,
            idvspline_map::map_clear(e, Ptr::new(SPLINE_CACHE))
        );
    });
}

// Typed from 00b37ad0
/// `CIdvBezierSpline::Evaluate(float t)`: the sample at `trunc(t * 499)` interpolated with the
/// next, scaled into `[min, max]`, plus a random amount within the variance. Any table but 500
/// gives 0.
pub fn evaluate(e: &mut Engine, this: Ptr, t: f32) -> f32 {
    let mut value = 0.0f32;
    let base = this.addr();
    let samples = base.wrapping_add(EVENLY_SPACED_POINTS);
    if element_count(e, samples, 0x18) == 500 {
        let scale = e.global::<f64>(SAMPLE_SCALE);
        let index = ftol_u32(e, t as f64 * scale);
        if index == 499 {
            check_index(e, index, element_count(e, samples, 0x18));
            let point = cvec_element(e, samples, index);
            value = x87_quiet(f32::from_bits(e.mem.u32(point + 4)));
        } else {
            let spacing = e.global::<f32>(SAMPLE_SPACING) as f64;
            let fraction = narrow(
                (t as f64 - f64::from(i32::from_ne_bytes(index.to_ne_bytes())) * spacing) / spacing,
            );
            let next = index.wrapping_add(1);
            check_index(e, next, element_count(e, samples, 0x18));
            let upper = cvec_element(e, samples, next);
            check_index(e, index, element_count(e, samples, 0x18));
            let lower = cvec_element(e, samples, index);
            let low = x87_quiet(f32::from_bits(e.mem.u32(lower + 4)));
            let high = f32::from_bits(e.mem.u32(upper + 4));
            value = narrow((high as f64 - low as f64) * fraction as f64 + low as f64);
        }
        let min = e.mem.f32(base.wrapping_add(SPLINE_MIN)) as f64;
        let max = e.mem.f32(base.wrapping_add(SPLINE_MAX)) as f64;
        value = narrow((max - min) * value as f64 + min);
        init_static_random(e, EVALUATE_RANDOM);
        let variance = x87_quiet(e.mem.f32(base.wrapping_add(SPLINE_VARIANCE)));
        let drawn = e
            .call(
                RANDOM_GET_UNIFORM,
                &args![EVALUATE_RANDOM.0, -variance, variance],
            )
            .f64();
        value = narrow(drawn + value as f64);
    }
    x87_quiet(value)
}

// Typed from 00b37cc0
/// `CIdvBezierSpline::Parse(const std::string& text)`: the tag, the minimum, maximum and
/// variance, then a `{`, a point count and five numbers per point, handed to `AddPoint`.
pub fn parse(e: &mut Engine, this: Ptr, text: Ptr) {
    // The exe's frame: the token buffer at +0x24 and the numbers at +8.
    e.with_stack(0x12c, |e, frame| {
        let frame = frame.addr();
        let token = frame + 0x24;
        let numbers = frame + 8;
        let mut position = string_data(e, text.addr());
        position = typed_call!(FAMILY, 0x00b3_7f50, next_token(e, position, token));
        if e.call(STRCMP, &args![token, BEZIER_SPLINE_TAG]).i32() == 0 {
            for field in [SPLINE_MIN, SPLINE_MAX, SPLINE_VARIANCE] {
                position = typed_call!(FAMILY, 0x00b3_7f50, next_token(e, position, token));
                let value = narrow(e.call(ATOF, &args![token]).f64());
                e.mem.set_f32(this.addr().wrapping_add(field), value);
            }
            position = typed_call!(FAMILY, 0x00b3_7f50, next_token(e, position, token));
            if e.mem.u8(token) as i8 as i32 == 0x7b {
                position = typed_call!(FAMILY, 0x00b3_7f50, next_token(e, position, token));
                let count = e.call(ATOL, &args![token]).i32();
                let mut i = 0i32;
                while i < count {
                    for offset in [0u32, 4, 0xc, 0x10, 8] {
                        position = typed_call!(FAMILY, 0x00b3_7f50, next_token(e, position, token));
                        let value = narrow(e.call(ATOF, &args![token]).f64());
                        e.mem.set_f32(numbers.wrapping_add(offset), value);
                    }
                    let length = f32::from_bits(x87_quiet_bits(e.mem.u32(numbers + 8)));
                    typed_call!(
                        FAMILY,
                        0x00b3_80e0,
                        add_point(e, this, Ptr::new(numbers), Ptr::new(numbers + 0xc), length)
                    );
                    i = i.wrapping_add(1);
                }
            }
        }
    });
}

// Typed from 00b37f50
/// `NextToken(text, token)` (`cdecl`): skips white space, reads a word into `token` with
/// `sscanf("%s")` and returns the position just after it.
pub fn next_token(e: &mut Engine, text: u32, token: u32) -> u32 {
    let mut text = text;
    loop {
        let character = e.mem.u8(text) as i8 as i32;
        if e.call(ISSPACE, &args![character]).i32() == 0 {
            break;
        }
        text = text.wrapping_add(1);
    }
    e.call(SSCANF, &args![text, FORMAT_STRING, token]);
    let length = e.call(STRLEN, &args![token]).u32();
    length.wrapping_add(text)
}

// Typed from 00b37fa0
/// `CIdvBezierSpline::ScaledVariance(float t)`: with 500 samples, a random amount within
/// `+-variance * sample(round(t * 499))`; otherwise 0.
pub fn scaled_variance(e: &mut Engine, this: Ptr, t: f32) -> f32 {
    let mut value = 0.0f32;
    let base = this.addr();
    let samples = base.wrapping_add(EVENLY_SPACED_POINTS);
    if element_count(e, samples, 0x18) == 500 {
        let scale = e.global::<f64>(SAMPLE_SCALE);
        let half = e.global::<f64>(HALF);
        let index = ftol_u32(e, t as f64 * scale + half);
        check_index(e, index, element_count(e, samples, 0x18));
        let point = cvec_element(e, samples, index);
        value = x87_quiet(f32::from_bits(e.mem.u32(point + 4)));
        init_static_random(e, VARIANCE_RANDOM);
        let variance = e.mem.f32(base.wrapping_add(SPLINE_VARIANCE)) as f64;
        let high = narrow(variance * value as f64);
        let low = narrow(
            (-x87_quiet(e.mem.f32(base.wrapping_add(SPLINE_VARIANCE)))) as f64 * value as f64,
        );
        value = e
            .call(RANDOM_GET_UNIFORM, &args![VARIANCE_RANDOM.0, low, high])
            .f32();
    }
    x87_quiet(value)
}

// Typed from 00b380e0
/// `CIdvBezierSpline::AddPoint`: appends the point, its normalised tangent and the tangent
/// length; when a point exists already, the Bezier handles between the old and new points go to
/// the spline points first.
pub fn add_point(e: &mut Engine, this: Ptr, point: Ptr, tangent: Ptr, length: f32) {
    // The exe's frame: 0x298 bytes, the argument slots at +0x28c, +0x290 and +0x294.
    e.with_stack(0x298, |e, frame| {
        let frame = frame.addr();
        e.mem.set_u32(frame + 0x28c, point.addr());
        e.mem.set_u32(frame + 0x290, tangent.addr());
        e.mem.set_u32(frame + 0x294, length.to_bits());
        add_point_in_frame(e, this, point, tangent, length, frame);
    });
}

/// [`add_point`] in the exe's frame (`frame` is its lowest address).
fn add_point_in_frame(
    e: &mut Engine,
    this: Ptr,
    point: Ptr,
    tangent: Ptr,
    length: f32,
    frame: u32,
) {
    let new_point = frame + 0x260;
    let x = x87_quiet(e.mem.f32(point.addr()));
    let y = x87_quiet(e.mem.f32(point.addr() + 4));
    typed_call!(
        FAMILY,
        0x00b3_c500,
        cvec_from_two(e, Ptr::new(new_point), x, y)
    );
    let new_tangent = frame + 0x248;
    let x = x87_quiet(e.mem.f32(tangent.addr()));
    let y = x87_quiet(e.mem.f32(tangent.addr() + 4));
    typed_call!(
        FAMILY,
        0x00b3_c500,
        cvec_from_two(e, Ptr::new(new_tangent), x, y)
    );
    typed_call!(
        FAMILY,
        0x00b3_c600,
        cvec_normalize(e, Ptr::new(new_tangent))
    );

    let base = this.addr();
    let controls = base.wrapping_add(CONTROL_POINTS);
    let tangents = base.wrapping_add(CONTROL_POINT_TANGENTS);
    let lengths = base.wrapping_add(CONTROL_POINT_TANGENT_LENGTHS);
    let spline_points = base.wrapping_add(SPLINE_POINTS);
    if element_count(e, controls, 0x18) != 0 {
        let last = (element_count(e, controls, 0x18) - 1) as u32;
        let length_count = (e
            .mem
            .u32(lengths + LAST)
            .wrapping_sub(e.mem.u32(lengths + FIRST)) as i32)
            >> 2;
        check_index(e, last, length_count);
        let previous_length = e
            .mem
            .u32(lengths + FIRST)
            .wrapping_add(last.wrapping_mul(4));
        check_index(e, last, element_count(e, tangents, 0x18));
        let previous_tangent = cvec_element(e, tangents, last);
        let scaled = frame + 0x22c;
        let factor = x87_quiet(e.mem.f32(previous_length));
        let scaled = typed_call!(
            FAMILY,
            0x00b3_c840,
            cvec_scale(e, Ptr::new(previous_tangent), Ptr::new(scaled), factor)
        )
        .addr();
        check_index(e, last, element_count(e, controls, 0x18));
        let previous_point = cvec_element(e, controls, last);
        let handle = frame + 0x214;
        let handle = typed_call!(
            FAMILY,
            0x00b3_c660,
            cvec_add(
                e,
                Ptr::new(previous_point),
                Ptr::new(handle),
                Ptr::new(scaled)
            )
        )
        .addr();
        typed_call!(
            FAMILY,
            0x00b3_9100,
            idvspline_vector::cvec_vector_push_back(e, Ptr::new(spline_points), Ptr::new(handle))
        );
        e.call(TRIVIAL_DESTRUCTOR, &args![handle]);
        e.call(TRIVIAL_DESTRUCTOR, &args![scaled]);

        let scaled = frame + 0x1fc;
        let scaled = typed_call!(
            FAMILY,
            0x00b3_c840,
            cvec_scale(
                e,
                Ptr::new(new_tangent),
                Ptr::new(scaled),
                x87_quiet(length)
            )
        )
        .addr();
        let handle = frame + 0x1e4;
        let handle = typed_call!(
            FAMILY,
            0x00b3_c750,
            cvec_subtract(e, Ptr::new(new_point), Ptr::new(handle), Ptr::new(scaled))
        )
        .addr();
        typed_call!(
            FAMILY,
            0x00b3_9100,
            idvspline_vector::cvec_vector_push_back(e, Ptr::new(spline_points), Ptr::new(handle))
        );
        e.call(TRIVIAL_DESTRUCTOR, &args![handle]);
        e.call(TRIVIAL_DESTRUCTOR, &args![scaled]);
    }
    typed_call!(
        FAMILY,
        0x00b3_9100,
        idvspline_vector::cvec_vector_push_back(e, Ptr::new(controls), Ptr::new(new_point))
    );
    typed_call!(
        FAMILY,
        0x00b3_9100,
        idvspline_vector::cvec_vector_push_back(e, Ptr::new(spline_points), Ptr::new(new_point))
    );
    typed_call!(
        FAMILY,
        0x00b3_9100,
        idvspline_vector::cvec_vector_push_back(e, Ptr::new(tangents), Ptr::new(new_tangent))
    );
    let length_slot = frame + 0x294;
    e.call(VECTOR_FLOAT_PUSH_BACK, &args![lengths, length_slot]);
    e.call(TRIVIAL_DESTRUCTOR, &args![new_tangent]);
    e.call(TRIVIAL_DESTRUCTOR, &args![new_point]);
}

// Typed from 00b38430
/// Builds the table of `count` evenly spaced samples: the Bezier chain at `i / count` into a
/// temporary vector, then each `k / count` placed on the segment that brackets it, with the
/// second component interpolated. The ends are the first and last control points.
pub fn resample(e: &mut Engine, this: Ptr, count: u32) {
    // The exe's frame: the local vector at +0x170, the blank vectors at +0x10c and +0xc4, the
    // point result at +0x12c and the sample at +0x14c.
    e.with_stack(0x194, |e, frame| {
        resample_in_frame(e, this, count, frame.addr())
    });
}

/// [`resample`] in the exe's frame (`frame` is its lowest address).
fn resample_in_frame(e: &mut Engine, this: Ptr, count: u32, frame: u32) {
    let local = frame + 0x170;
    e.call(VECTOR_CVEC_CONSTRUCT, &args![local]);
    let blank = frame + 0x10c;
    e.call(CVEC_DEFAULT, &args![blank]);
    let blank_value = cvec_arg(e, blank);
    typed_call!(
        FAMILY,
        0x00b3_9490,
        idvspline_vector::cvec_vector_resize(e, Ptr::new(local), count, blank_value)
    );
    e.call(TRIVIAL_DESTRUCTOR, &args![blank]);

    let mut i = 0u32;
    while i < count {
        let u = narrow((i as u64 as i64 as f64) / (count as u64 as i64 as f64));
        let result = frame + 0x12c;
        let point = typed_call!(FAMILY, 0x00b3_8b50, point_at(e, this, Ptr::new(result), u)).addr();
        check_index(e, i, element_count(e, local, 0x18));
        let destination = cvec_element(e, local, i);
        copy_cvec(e, point, destination);
        e.call(TRIVIAL_DESTRUCTOR, &args![result]);
        i = i.wrapping_add(1);
    }

    let base = this.addr();
    let samples = base.wrapping_add(EVENLY_SPACED_POINTS);
    e.call(VECTOR_CVEC_CLEAR, &args![samples]);
    let second_blank = frame + 0xc4;
    e.call(CVEC_DEFAULT, &args![second_blank]);
    let blank_value = cvec_arg(e, second_blank);
    typed_call!(
        FAMILY,
        0x00b3_9490,
        idvspline_vector::cvec_vector_resize(e, Ptr::new(samples), count, blank_value)
    );
    e.call(TRIVIAL_DESTRUCTOR, &args![second_blank]);

    let mut start = 0u32;
    let controls = base.wrapping_add(CONTROL_POINTS);
    if element_count(e, controls, 0x18) == 0 {
        e.call(INVALID_PARAMETER, &args![]);
    }
    let first_control = cvec_element(e, controls, 0);
    if element_count(e, samples, 0x18) == 0 {
        e.call(INVALID_PARAMETER, &args![]);
    }
    let first_sample = cvec_element(e, samples, 0);
    copy_cvec(e, first_control, first_sample);

    let mut k = 1u32;
    while k < count.wrapping_sub(1) {
        let mut t = narrow((k as u64 as i64 as f64) / (count as u64 as i64 as f64));
        let mut j = start;
        while j < count.wrapping_sub(1) {
            check_index(e, j, element_count(e, local, 0x18));
            let lower = cvec_element(e, local, j);
            let lower_x = e.mem.f32(lower);
            if lower_x <= t {
                let next = j.wrapping_add(1);
                check_index(e, next, element_count(e, local, 0x18));
                let upper = cvec_element(e, local, next);
                let upper_x = e.mem.f32(upper);
                if upper_x > t {
                    start = j;
                    break;
                }
            }
            j = j.wrapping_add(1);
        }
        let sample = frame + 0x14c;
        typed_call!(
            FAMILY,
            0x00b3_c550,
            cvec_from_five(
                e,
                Ptr::new(sample),
                x87_quiet(t),
                0.0f32,
                0.0f32,
                0.0f32,
                0.0f32
            )
        );
        check_index(e, start, element_count(e, local, 0x18));
        let a = cvec_element(e, local, start);
        let next = start.wrapping_add(1);
        check_index(e, next, element_count(e, local, 0x18));
        let b = cvec_element(e, local, next);
        check_index(e, start, element_count(e, local, 0x18));
        let c = cvec_element(e, local, start);
        t = narrow((t as f64 - e.mem.f32(a) as f64) / (e.mem.f32(b) as f64 - e.mem.f32(c) as f64));
        check_index(e, next, element_count(e, local, 0x18));
        let d = cvec_element(e, local, next);
        check_index(e, start, element_count(e, local, 0x18));
        let f = cvec_element(e, local, start);
        let low = x87_quiet(e.mem.f32(f + 4));
        let y = narrow((e.mem.f32(d + 4) as f64 - low as f64) * t as f64 + low as f64);
        e.mem.set_f32(sample + 4, x87_quiet(y));
        check_index(e, k, element_count(e, samples, 0x18));
        let destination = cvec_element(e, samples, k);
        copy_cvec(e, sample, destination);
        e.call(TRIVIAL_DESTRUCTOR, &args![sample]);
        k = k.wrapping_add(1);
    }

    let control_count = element_count(e, controls, 0x18);
    let last = (control_count - 1) as u32;
    check_index(e, last, element_count(e, controls, 0x18));
    let last_control = cvec_element(e, controls, last);
    let end = count.wrapping_sub(1);
    check_index(e, end, element_count(e, samples, 0x18));
    let last_sample = cvec_element(e, samples, end);
    copy_cvec(e, last_control, last_sample);

    typed_call!(
        FAMILY,
        0x00b3_97f0,
        idvspline_vector::cvec_vector_tidy(e, Ptr::new(local))
    );
    let proxy = e.mem.u32(local);
    e.call(OPERATOR_DELETE, &args![proxy]);
}

/// The six words of the `CVec` at `address`, as the vector's resize takes it by value.
use super::idvspline_vector::CVecArg;

#[allow(clippy::cast_possible_truncation)] // at most six words
fn cvec_arg(e: &Engine, address: u32) -> CVecArg {
    let mut words = [0u32; 6];
    for (i, word) in words.iter_mut().enumerate() {
        *word = e.mem.u32(address.wrapping_add(4 * i as u32));
    }
    CVecArg(words)
}

// Typed from 00b38b50
/// The point of the Bezier chain at `t`: `t` clamped to `0..=1` (a NaN becomes 0), scaled by the
/// segment count; the integer part picks the segment, the rest is the cubic Bezier parameter.
/// With fewer than two control points the result is the zero point of size 2.
pub fn point_at(e: &mut Engine, this: Ptr, out: Ptr, t: f32) -> Ptr {
    // The exe's frame: the result at +0x90 and the segment point at +0x64.
    e.with_stack(0xb8, |e, frame| {
        point_at_in_frame(e, this, out, t, frame.addr())
    })
}

/// [`point_at`] in the exe's frame (`frame` is its lowest address).
fn point_at_in_frame(e: &mut Engine, this: Ptr, out: Ptr, t: f32, frame: u32) -> Ptr {
    let result = frame + 0x90;
    e.call(CVEC_SIZED, &args![result, 2u32]);
    let base = this.addr();
    let controls = base.wrapping_add(CONTROL_POINTS);
    let count = element_count(e, controls, 0x18);
    if count > 1 {
        let mut t = t;
        t = if t > 0.0 { t } else { 0.0 };
        t = x87_quiet(t);
        t = if 1.0 > t { t } else { 1.0 };
        t = x87_quiet(t);
        t = narrow((count - 1) as f64 * t as f64);
        let index = ftol_i32(e, t as f64);
        let fraction = narrow(t as f64 - index as f64);
        let mut found = false;
        let mut i = 0i32;
        let spline_points = base.wrapping_add(SPLINE_POINTS);
        while i < count && !found {
            if i == count - 1 {
                check_index(e, i as u32, element_count(e, controls, 0x18));
                let control = cvec_element(e, controls, i as u32);
                copy_cvec(e, control, result);
                found = true;
            } else if (t as f64) >= (i as f64) && (t as f64) < ((i + 1) as f64) {
                let mut addresses = [0u32; 4];
                for (slot, step) in [3i32, 2, 1, 0].into_iter().enumerate() {
                    let index = i.wrapping_mul(3).wrapping_add(step) as u32;
                    check_index(e, index, element_count(e, spline_points, 0x18));
                    addresses[slot] = cvec_element(e, spline_points, index);
                }
                let temporary = frame + 0x64;
                let point = typed_call!(
                    FAMILY,
                    0x00b3_8f40,
                    bezier(
                        e,
                        this,
                        Ptr::new(temporary),
                        Ptr::new(addresses[3]),
                        Ptr::new(addresses[2]),
                        Ptr::new(addresses[1]),
                        Ptr::new(addresses[0]),
                        fraction
                    )
                )
                .addr();
                copy_cvec(e, point, result);
                e.call(TRIVIAL_DESTRUCTOR, &args![temporary]);
                found = true;
            }
            i = i.wrapping_add(1);
        }
    }
    copy_cvec(e, result, out.addr());
    e.call(TRIVIAL_DESTRUCTOR, &args![result]);
    out
}

// Typed from 00b38f40
/// The cubic Bezier point: de Casteljau on the first two components of `p0..p3` at `t`, each
/// `lerp` being `(b - a) * t + a` rounded to `f32`. Builds the two-float `CVec` at `out`.
#[allow(clippy::too_many_arguments)]
pub fn bezier(
    e: &mut Engine,
    _this: Ptr,
    out: Ptr,
    p0: Ptr,
    p1: Ptr,
    p2: Ptr,
    p3: Ptr,
    t: f32,
) -> Ptr {
    let at = |e: &Engine, p: Ptr, offset: u32| e.mem.f32(p.addr().wrapping_add(offset));
    let q0 = [
        lerp(at(e, p0, 0), at(e, p1, 0), t),
        lerp(at(e, p0, 4), at(e, p1, 4), t),
    ];
    let q1 = [
        lerp(at(e, p1, 0), at(e, p2, 0), t),
        lerp(at(e, p1, 4), at(e, p2, 4), t),
    ];
    let q2 = [
        lerp(at(e, p2, 0), at(e, p3, 0), t),
        lerp(at(e, p2, 4), at(e, p3, 4), t),
    ];
    let r0 = [lerp(q0[0], q1[0], t), lerp(q0[1], q1[1], t)];
    let r1 = [lerp(q1[0], q2[0], t), lerp(q1[1], q2[1], t)];
    let y = lerp(r0[1], r1[1], t);
    let x = lerp(r0[0], r1[0], t);
    typed_call!(
        FAMILY,
        0x00b3_c500,
        cvec_from_two(e, out, x87_quiet(x), x87_quiet(y))
    );
    out
}

// Typed from 00b3c500
/// `CVec::CVec(float x, float y)`: the first two components, the rest zero, size 2.
pub fn cvec_from_two(e: &mut Engine, this: Ptr, x: f32, y: f32) -> Ptr {
    let base = this.addr();
    e.mem.set_f32(base, x87_quiet(x));
    e.mem.set_f32(base.wrapping_add(4), x87_quiet(y));
    e.mem.set_f32(base.wrapping_add(0x10), 0.0);
    e.mem.set_f32(base.wrapping_add(0x0c), 0.0);
    e.mem.set_f32(base.wrapping_add(8), 0.0);
    e.mem.set_i32(base.wrapping_add(0x14), 2);
    this
}

// Typed from 00b3c550
/// `CVec::CVec(float, float, float, float, float)`: all five components, size 5.
pub fn cvec_from_five(e: &mut Engine, this: Ptr, a: f32, b: f32, c: f32, d: f32, f: f32) -> Ptr {
    let base = this.addr();
    e.mem.set_f32(base, x87_quiet(a));
    e.mem.set_f32(base.wrapping_add(4), x87_quiet(b));
    e.mem.set_f32(base.wrapping_add(8), x87_quiet(c));
    e.mem.set_f32(base.wrapping_add(0x0c), x87_quiet(d));
    e.mem.set_f32(base.wrapping_add(0x10), x87_quiet(f));
    e.mem.set_i32(base.wrapping_add(0x14), 5);
    this
}

// Typed from 00b3c600
/// `CVec::Normalize`: divides every component by the length unless the length compares equal
/// to 0 (a NaN length divides).
pub fn cvec_normalize(e: &mut Engine, this: Ptr) {
    let length = e.call(CVEC_LENGTH, &args![this]).f32();
    if length != 0.0 {
        let base = this.addr();
        let mut i = 0i32;
        while i < e.mem.i32(base.wrapping_add(0x14)) {
            let address = base.wrapping_add((i as u32).wrapping_mul(4));
            let divided = e.mem.f32(address) as f64 / length as f64;
            e.mem.set_f32(address, narrow(divided));
            i = i.wrapping_add(1);
        }
    }
}

/// The component-wise `CVec` operators: a local of `local_size`, the components
/// `0..this.size`, the six words copied to `out`.
fn cvec_combine(
    e: &mut Engine,
    this: Ptr,
    out: Ptr,
    local_size: i32,
    (frame_size, local_offset): (u32, u32),
    mut component: impl FnMut(&Engine, i32) -> f32,
) -> Ptr {
    e.with_stack(frame_size, |e, frame| {
        let local = frame.addr() + local_offset;
        e.call(CVEC_SIZED, &args![local, local_size]);
        let mut i = 0i32;
        while i < e.mem.i32(this.addr().wrapping_add(0x14)) {
            let value = component(e, i);
            if (0..6).contains(&i) {
                e.mem.set_f32(local + 4 * i as u32, value);
            }
            i = i.wrapping_add(1);
        }
        copy_cvec(e, local, out.addr());
        e.call(TRIVIAL_DESTRUCTOR, &args![local]);
        out
    })
}

// Typed from 00b3c660
/// `CVec::operator+`: `out` has the smaller size; its components `0..this.size` are the sums.
pub fn cvec_add(e: &mut Engine, this: Ptr, out: Ptr, other: Ptr) -> Ptr {
    let size = e.mem.i32(this.addr().wrapping_add(0x14));
    let other_size = e.mem.i32(other.addr().wrapping_add(0x14));
    let local_size = if size < other_size { size } else { other_size };
    // The frame: 0x38 bytes, the local at +0x14.
    cvec_combine(e, this, out, local_size, (0x38, 0x14), |e, i| {
        let offset = (i as u32).wrapping_mul(4);
        let a = e.mem.f32(this.addr().wrapping_add(offset));
        let b = e.mem.f32(other.addr().wrapping_add(offset));
        narrow(a as f64 + b as f64)
    })
}

// Typed from 00b3c750
/// `CVec::operator-`: `out` has the smaller size; its components `0..this.size` are the
/// differences.
pub fn cvec_subtract(e: &mut Engine, this: Ptr, out: Ptr, other: Ptr) -> Ptr {
    let size = e.mem.i32(this.addr().wrapping_add(0x14));
    let other_size = e.mem.i32(other.addr().wrapping_add(0x14));
    let local_size = if size < other_size { size } else { other_size };
    // The frame: 0x38 bytes, the local at +0x14.
    cvec_combine(e, this, out, local_size, (0x38, 0x14), |e, i| {
        let offset = (i as u32).wrapping_mul(4);
        let a = e.mem.f32(this.addr().wrapping_add(offset));
        let b = e.mem.f32(other.addr().wrapping_add(offset));
        narrow(a as f64 - b as f64)
    })
}

// Typed from 00b3c840
/// `CVec::operator*(float)`: `out` has `this`'s size; its components are the products.
pub fn cvec_scale(e: &mut Engine, this: Ptr, out: Ptr, factor: f32) -> Ptr {
    let size = e.mem.i32(this.addr().wrapping_add(0x14));
    // The frame: 0x34 bytes, the local at +0x10.
    cvec_combine(e, this, out, size, (0x34, 0x10), |e, i| {
        let offset = (i as u32).wrapping_mul(4);
        let a = e.mem.f32(this.addr().wrapping_add(offset));
        narrow(a as f64 * factor as f64)
    })
}
