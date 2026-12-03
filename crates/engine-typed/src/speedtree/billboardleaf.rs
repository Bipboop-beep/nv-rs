//! The Xbox PDB source unit `SpeedTree/billboardleaf`, native: `CBillboardLeaf`'s lifetime (the
//! deleting destructor, the constructor, the assignment and the copy), its static-lighting
//! adjustment, its packed colour (the getter and the clamping setter), its parse from the tree file
//! and the file-access byte read.
//!
//! The family runs on both thread kinds ([`super::SPEEDTREE`] is `Threads::Both`). **Floats.** The
//! translation is the reference: the operations it writes as `f64` arithmetic stay `f64`, and a
//! value it narrows to a float is narrowed through engine-core's x87 store ([`x87_store32`]), which
//! rounds the same way. A float copied through the x87 stack is quieted as the x87 quiets it.

use engine_core::ptr::Ptr;
use engine_core::x87::{x87_quiet, x87_store32};
use engine_core::{args, typed_call, Engine};

use super::layout::{CBillboardLeaf, CTreeFileAccess, CVec3};
use super::FAMILY;

/// `_ftol2_sse` (`00ec62c0`): truncates the float in ST0 to an integer in
/// EAX. The uniform form takes it as an `f64` argument.
const FTOL: u32 = 0x00ec_62c0;
/// `operator new(size)` (`cdecl`).
const OPERATOR_NEW: u32 = 0x0040_1000;
/// `operator delete(pointer)` (`cdecl`).
const OPERATOR_DELETE: u32 = 0x0040_1030;
/// `std::basic_string<char>::basic_string(const char*)` (`thiscall`).
const STRING_FROM_C_STRING: u32 = 0x0044_a4c0;
/// `_CxxThrowException(object, throw_info)`.
const CXX_THROW_EXCEPTION: u32 = 0x00ec_7894;
/// The exception constructor `CBillboardLeaf::Parse` throws with
/// (`thiscall`: the string and a `bool`; unnamed in the engine map,
/// `SpeedTree/speedtreert`).
const PARSE_ERROR_FROM_STRING: u32 = 0x00b0_9480;
/// The CRT's invalid-parameter handler (`cdecl`, no arguments) that the
/// vector index check calls.
const INVALID_PARAMETER: u32 = 0x00ec_7c56;
/// `cos(double)` (LIBCMT, `cdecl`).
const COS: u32 = 0x00ec_9f30;
/// `CIdvCamera::CIdvCamera` (`thiscall`): the camera vtable and a zero
/// position (unnamed in the engine map).
const CAMERA_CONSTRUCTOR: u32 = 0x00b3_f030;
/// `CIdvCamera`'s destructor body (`thiscall`): puts back the camera
/// vtable (unnamed in the engine map).
const CAMERA_DESTRUCTOR: u32 = 0x00b3_f0a0;
/// `CIdvCamera::operator=` (`thiscall`, `00b3f0c0`).
const CAMERA_ASSIGN: u32 = 0x00b3_f0c0;
/// `CVec3::operator-` (`thiscall`: `this`, the result, the other vector;
/// the result is `this - other`); unnamed in the engine map.
const VEC3_SUBTRACT: u32 = 0x00b1_3040;
/// `CVec3::Normalize` (Xbox PDB).
const VEC3_NORMALIZE: u32 = 0x00b1_2790;
/// `CVec3::AngleBetween` (Xbox PDB): `this`, the other vector; the angle
/// is a `float` in ST0.
const VEC3_ANGLE_BETWEEN: u32 = 0x00b1_2720;
/// `CVec3::operator*(float)` (`thiscall`: `this`, the result, the factor;
/// the result is `this * factor`); unnamed in the engine map.
const VEC3_SCALE_COPY: u32 = 0x00b0_cff0;
/// `CVec3::operator*=(float)` (`thiscall`: `this`, the factor); unnamed in
/// the engine map.
const VEC3_SCALE_IN_PLACE: u32 = 0x00b2_8440;
/// `CTreeFileAccess::ParseInt` (Xbox PDB, `thiscall`).
const PARSE_INT: u32 = 0x00b3_ed80;
/// The file-access function that reads a 32-bit word (`thiscall`; unnamed
/// in the engine map, `SpeedTree/fileaccess`).
const PARSE_WORD: u32 = 0x00b3_ede0;
/// `CTreeFileAccess::ParseFloat` (Xbox PDB, `thiscall`; `float` in ST0).
const PARSE_FLOAT: u32 = 0x00b3_ed20;
/// `CTreeFileAccess::ParseVector3` (Xbox PDB, `thiscall`: `this`, the
/// result buffer; returns it).
const PARSE_VECTOR3: u32 = 0x00b3_ef80;

/// `255.0` (`double`).
const BYTE_RANGE: u32 = 0x0101_e568;
/// `1.0` (`double`).
const ONE: u32 = 0x0101_2070;
/// `0.0` (`double`).
const ZERO: u32 = 0x0101_2060;
/// `0.5` (`double`).
const HALF: u32 = 0x0101_1588;
/// The `CBillboardLeaf` vtable.
const BILLBOARD_LEAF_VTABLE: u32 = 0x010a_58fc;
/// `"malformed billboard leaf"`.
const MESSAGE_MALFORMED: u32 = 0x010a_5904;
/// The throw information of the malformed-leaf exception.
const MALFORMED_THROW_INFO: u32 = 0x0117_0384;

/// Copies the three words of a `CVec3` the way the code moves them.
fn copy_vec3(e: &mut Engine, from: u32, to: u32) {
    for i in 0..3 {
        let word = e.mem.u32(from.wrapping_add(4 * i));
        e.mem.set_u32(to.wrapping_add(4 * i), word);
    }
}

// Typed from 00b3f070
/// `CBillboardLeaf::scalar deleting destructor` (Xbox PDB): the camera
/// destructor body (the leaf adds nothing to destroy), then `operator
/// delete` when bit 0 of `flags` is set. Returns `this`.
pub fn cbillboard_leaf_scalar_deleting_destructor(
    e: &mut Engine,
    this: Ptr<CBillboardLeaf>,
    flags: u32,
) -> Ptr<CBillboardLeaf> {
    e.call(CAMERA_DESTRUCTOR, &args![this]);
    if flags & 1 != 0 {
        e.call(OPERATOR_DELETE, &args![this]);
    }
    this
}

// Typed from 00b40150
/// `CBillboardLeaf::CBillboardLeaf` (identified from the vtable it stores
/// and the Xbox PDB layout; the engine map has no name): the camera
/// constructor, the leaf vtable and every field cleared, the angle index 0,
/// the colour -1 (opaque white), the wind group 0. Returns `this`.
pub fn fn_00b40150(e: &mut Engine, this: Ptr<CBillboardLeaf>) -> Ptr<CBillboardLeaf> {
    e.call(CAMERA_CONSTRUCTOR, &args![this]);
    e.set(this, CBillboardLeaf::vtable, BILLBOARD_LEAF_VTABLE);
    e.set(this, CBillboardLeaf::m_ucAngleIndex, 0);
    e.set(this, CBillboardLeaf::m_lColor, 0xffff_ffff);
    e.set(this, CBillboardLeaf::m_ucColorScale, 0);
    for field in [
        CBillboardLeaf::m_cNormal,
        CBillboardLeaf::m_cTangent,
        CBillboardLeaf::m_cBinormal,
    ] {
        let vector = this.at(field);
        e.set(vector, CVec3::z, 0.0);
        e.set(vector, CVec3::y, 0.0);
        e.set(vector, CVec3::x, 0.0);
    }
    e.set(this, CBillboardLeaf::m_ucTextureIndex, 0);
    e.set(this, CBillboardLeaf::m_fWindWeight, 0.0);
    e.set(this, CBillboardLeaf::m_nWindGroup, 0);
    this
}

// Typed from 00b40210
/// `CBillboardLeaf::AdjustStaticLighting` (Xbox PDB): darkens or lightens
/// the leaf's colour by the angle between two directions. Both are
/// `vector - vector_a` (the leaf's position minus `vector_a`, and `vector_b`
/// minus `vector_a`), normalised; the factor is
/// `((cos(angle) + 1) * 0.5) * (1 - weight) + weight`, and the colour
/// (`GetColor`) is multiplied by it and stored again (`SetColor` with the
/// colour-scale flag set).
pub fn cbillboard_leaf_adjust_static_lighting(
    e: &mut Engine,
    this: Ptr<CBillboardLeaf>,
    vector_a: Ptr,
    vector_b: Ptr,
    weight: f32,
) {
    // The exe's frame (`SUB ESP,0x80` under `EBP`): 0x80 bytes, the two directions at +0x68
    // and +0x74 (`EBP-0x18`, `EBP-0xc`), the colour at +0x54 and its scaled copy at +0x48
    // (`EBP-0x2c`, `EBP-0x38`).
    e.with_stack(0x80, |e, frame| {
        let frame = frame.addr();
        let (first, second, color, scaled) =
            (frame + 0x68, frame + 0x74, frame + 0x54, frame + 0x48);
        e.call(VEC3_SUBTRACT, &args![this.byte_add(4), first, vector_a]);
        e.call(VEC3_NORMALIZE, &args![first]);
        e.call(VEC3_SUBTRACT, &args![vector_b, second, vector_a]);
        e.call(VEC3_NORMALIZE, &args![second]);
        let angle = e.call(VEC3_ANGLE_BETWEEN, &args![first, second]).f32();
        let cosine = f32::from_bits(x87_store32(e.call(COS, &args![angle as f64]).f64()));
        let one: f64 = e.global(ONE);
        let half: f64 = e.global(HALF);
        let shaped = f32::from_bits(x87_store32((cosine as f64 + one) * half));
        let factor = f32::from_bits(x87_store32(
            shaped as f64 * (1.0 - weight as f64) + weight as f64,
        ));
        let color_ptr: Ptr = typed_call!(
            FAMILY,
            0x00b4_0430,
            cbillboard_leaf_get_color(e, this, Ptr::new(color))
        );
        let scaled_ptr = e
            .call(
                VEC3_SCALE_COPY,
                &args![color_ptr, scaled, x87_quiet(factor)],
            )
            .ptr::<()>();
        typed_call!(
            FAMILY,
            0x00b4_04c0,
            cbillboard_leaf_set_color(e, this, scaled_ptr, 1)
        );
    });
}

// Typed from 00b402d0
/// `CBillboardLeaf::operator=` (identified from the vtable and the Xbox PDB
/// layout; the engine map has no name): unless `other` is `this`, assigns
/// the camera part (`00b3f0c0`) and copies the angle index, colour, colour
/// scale, normal, texture index, wind weight (through the x87, which quiets
/// a signalling NaN), wind group, tangent and binormal. Returns `this`.
pub fn fn_00b402d0(
    e: &mut Engine,
    this: Ptr<CBillboardLeaf>,
    other: Ptr<CBillboardLeaf>,
) -> Ptr<CBillboardLeaf> {
    if other != this {
        e.call(CAMERA_ASSIGN, &args![this, other]);
        let angle = e.get(other, CBillboardLeaf::m_ucAngleIndex);
        e.set(this, CBillboardLeaf::m_ucAngleIndex, angle);
        let color = e.get(other, CBillboardLeaf::m_lColor);
        e.set(this, CBillboardLeaf::m_lColor, color);
        let scale = e.get(other, CBillboardLeaf::m_ucColorScale);
        e.set(this, CBillboardLeaf::m_ucColorScale, scale);
        copy_vec3(e, other.addr() + 0x1c, this.addr() + 0x1c);
        let texture = e.get(other, CBillboardLeaf::m_ucTextureIndex);
        e.set(this, CBillboardLeaf::m_ucTextureIndex, texture);
        let wind_weight = x87_quiet(e.get(other, CBillboardLeaf::m_fWindWeight));
        e.set(this, CBillboardLeaf::m_fWindWeight, wind_weight);
        let wind_group = e.get(other, CBillboardLeaf::m_nWindGroup);
        e.set(this, CBillboardLeaf::m_nWindGroup, wind_group);
        copy_vec3(e, other.addr() + 0x28, this.addr() + 0x28);
        copy_vec3(e, other.addr() + 0x34, this.addr() + 0x34);
    }
    this
}

// Typed from 00b403a0
/// A copy of the leaf at `this` (unnamed in the engine map): `operator new`
/// of 0x4c bytes, the constructor (`00b40150`) when the allocation worked,
/// then `operator=` from `this` into the new object, which is returned. A
/// failed allocation still runs the assignment on the null pointer, as the
/// exe does.
pub fn fn_00b403a0(e: &mut Engine, this: Ptr<CBillboardLeaf>) -> Ptr<CBillboardLeaf> {
    let memory = e
        .call(OPERATOR_NEW, &args![0x4cu32])
        .ptr::<CBillboardLeaf>();
    let copy: Ptr<CBillboardLeaf> = if memory.is_null() {
        Ptr::NULL
    } else {
        typed_call!(FAMILY, 0x00b4_0150, fn_00b40150(e, memory))
    };
    let assigned: Ptr<CBillboardLeaf> =
        typed_call!(FAMILY, 0x00b4_02d0, fn_00b402d0(e, copy, this));
    assigned
}

// Typed from 00b40430
/// `CBillboardLeaf::GetColor` (Xbox PDB): writes the colour's red, green and
/// blue bytes as floats in 0..1 (each divided by 255) to `result` and
/// returns it.
pub fn cbillboard_leaf_get_color(e: &mut Engine, this: Ptr<CBillboardLeaf>, result: Ptr) -> Ptr {
    let color = e.get(this, CBillboardLeaf::m_lColor);
    let range: f64 = e.global(BYTE_RANGE);
    let red = f32::from_bits(x87_store32((color & 0xff) as f64 / range));
    let green = f32::from_bits(x87_store32(((color & 0xff00) >> 8) as f64 / range));
    let blue = f32::from_bits(x87_store32(((color & 0xff_0000) >> 16) as f64 / range));
    e.mem.set_f32(result.addr(), red);
    e.mem.set_f32(result.addr() + 4, green);
    e.mem.set_f32(result.addr() + 8, blue);
    result
}

// Typed from 00b404c0
/// `CBillboardLeaf::SetColor` (Xbox PDB): stores the colour at `color` (red,
/// green, blue as floats, 0..1) as `0xff` alpha and three bytes. With
/// `scaled` set the colour is first multiplied by the leaf's colour scale
/// over 255; each component is clamped to 0..1 (a NaN stays a NaN) and
/// truncated after the multiplication by 255.
pub fn cbillboard_leaf_set_color(
    e: &mut Engine,
    this: Ptr<CBillboardLeaf>,
    color: Ptr,
    scaled: u8,
) {
    // The exe's frame (`SUB ESP,0x1c` under `EBP`, one push): 0x20 bytes, the colour copy at
    // +0x14 (`EBP-0xc`).
    e.with_stack(0x20, |e, frame| {
        set_color_in_frame(e, this, color, scaled, frame.addr() + 0x14)
    });
}

/// [`cbillboard_leaf_set_color`] with its colour copy at `local`.
fn set_color_in_frame(
    e: &mut Engine,
    this: Ptr<CBillboardLeaf>,
    color: Ptr,
    scaled: u8,
    local: u32,
) {
    copy_vec3(e, color.addr(), local);
    let range: f64 = e.global(BYTE_RANGE);
    if scaled != 0 {
        let scale = e.get(this, CBillboardLeaf::m_ucColorScale);
        let factor = f32::from_bits(x87_store32(scale as f64 / range));
        e.call(VEC3_SCALE_IN_PLACE, &args![local, x87_quiet(factor)]);
    }
    let one: f64 = e.global(ONE);
    let zero: f64 = e.global(ZERO);
    for i in 0..3 {
        let slot = local + 4 * i;
        // `FCOMP` then `TEST AH,0x41; JNZ`: only a value above 1 is clamped.
        if e.mem.f32(slot) as f64 > one {
            e.mem.set_f32(slot, 1.0);
        }
        // `FCOMP` then `TEST AH,5; JP`: only a value below 0 is clamped.
        if (e.mem.f32(slot) as f64) < zero {
            e.mem.set_f32(slot, 0.0);
        }
    }
    let red = e.mem.f32(local) as f64 * range;
    let red = e.call(FTOL, &args![red]).i32();
    let green = e.mem.f32(local + 4) as f64 * range;
    let green = e.call(FTOL, &args![green]).i32();
    let blue = e.mem.f32(local + 8) as f64 * range;
    let blue = e.call(FTOL, &args![blue]).i32();
    let packed = red
        .wrapping_add(green << 8)
        .wrapping_add(blue << 16)
        .wrapping_add(0xff00_0000u32 as i32);
    e.set(
        this,
        CBillboardLeaf::m_lColor,
        u32::from_ne_bytes(packed.to_ne_bytes()),
    );
}

// Typed from 00b405c0
/// `CBillboardLeaf::Parse` (Xbox PDB, `cdecl`): reads a leaf from the tree
/// file: a new leaf, then tagged fields until the end tag 0x1b5d:
///
/// * 0x1b5e the colour (a file word), 0x1b5f the angle index (a byte),
///   0x1b60 the colour scale (a byte), 0x1b62 the normal (`ParseVector3`),
///   0x1b63 the texture index (a byte), 0x1b64 the wind weight (a byte over
///   255), 0x1b65 the wind group (`ParseInt`), 0x1b67 the position
///   (`ParseVector3`), 0x1b68 a float that is read and dropped;
/// * any other tag, the end tag included as a first tag, throws
///   `"malformed billboard leaf"`.
///
/// Returns the leaf.
pub fn cbillboard_leaf_parse(e: &mut Engine, file: Ptr<CTreeFileAccess>) -> Ptr<CBillboardLeaf> {
    // The exe's frame (`EBP` frame, exception record, `SUB ESP,0x198`, the cookie): 0x1a8
    // bytes. The parsed vectors at +0x180 (tag 0x1b62, `EBP-0x28`) and +0x174 (tag 0x1b67,
    // `EBP-0x34`); the message string at +0x130 (`EBP-0x78`) and the exception at +0x14c
    // (`EBP-0x5c`).
    e.with_stack(0x1a8, |e, frame| parse_in_frame(e, file, frame.addr()))
}

/// [`cbillboard_leaf_parse`] in the exe's frame (`frame` is its lowest address).
fn parse_in_frame(e: &mut Engine, file: Ptr<CTreeFileAccess>, frame: u32) -> Ptr<CBillboardLeaf> {
    let memory = e
        .call(OPERATOR_NEW, &args![0x4cu32])
        .ptr::<CBillboardLeaf>();
    let leaf: Ptr<CBillboardLeaf> = if memory.is_null() {
        Ptr::NULL
    } else {
        typed_call!(FAMILY, 0x00b4_0150, fn_00b40150(e, memory))
    };
    let mut tag = e.call(PARSE_INT, &args![file]).u32();
    loop {
        // The compiler's switch: `tag - 0x1b5e` indexes a table of 11
        // entries (`00b407d0`); 0x1b61 and 0x1b66 lead to the throw too.
        match tag.wrapping_sub(0x1b5e) {
            0 => {
                let color = e.call(PARSE_WORD, &args![file]).u32();
                e.set(leaf, CBillboardLeaf::m_lColor, color);
            }
            1 => {
                let angle: u8 = typed_call!(FAMILY, 0x00b4_0800, fn_00b40800(e, file));
                e.set(leaf, CBillboardLeaf::m_ucAngleIndex, angle);
            }
            2 => {
                let scale: u8 = typed_call!(FAMILY, 0x00b4_0800, fn_00b40800(e, file));
                e.set(leaf, CBillboardLeaf::m_ucColorScale, scale);
            }
            4 | 9 => {
                let vector = if tag == 0x1b62 {
                    frame + 0x180
                } else {
                    frame + 0x174
                };
                let parsed = e.call(PARSE_VECTOR3, &args![file, vector]).u32();
                let target = if tag == 0x1b62 { 0x1c } else { 4 };
                copy_vec3(e, parsed, leaf.addr().wrapping_add(target));
            }
            5 => {
                let texture: u8 = typed_call!(FAMILY, 0x00b4_0800, fn_00b40800(e, file));
                e.set(leaf, CBillboardLeaf::m_ucTextureIndex, texture);
            }
            6 => {
                let weight: u8 = typed_call!(FAMILY, 0x00b4_0800, fn_00b40800(e, file));
                let range: f64 = e.global(BYTE_RANGE);
                e.set(
                    leaf,
                    CBillboardLeaf::m_fWindWeight,
                    f32::from_bits(x87_store32(weight as f64 / range)),
                );
            }
            7 => {
                let group = e.call(PARSE_INT, &args![file]).i32();
                e.set(leaf, CBillboardLeaf::m_nWindGroup, group);
            }
            10 => {
                // The float is read and dropped (`FSTP ST0`).
                e.call(PARSE_FLOAT, &args![file]);
            }
            _ => {
                let (text, exception) = (frame + 0x130, frame + 0x14c);
                e.call(STRING_FROM_C_STRING, &args![text, MESSAGE_MALFORMED]);
                e.call(PARSE_ERROR_FROM_STRING, &args![exception, text, 0u32]);
                e.call(CXX_THROW_EXCEPTION, &args![exception, MALFORMED_THROW_INFO]);
                unreachable!("__CxxThrowException does not return (00ec7894)")
            }
        }
        tag = e.call(PARSE_INT, &args![file]).u32();
        if tag == 0x1b5d {
            return leaf;
        }
    }
}

// Typed from 00b40800
/// Reads the next byte of the tree file (unnamed in the engine map): takes
/// the position, advances it, and when the position is not below the
/// vector's size calls the CRT's invalid-parameter handler (the read then
/// goes on, as the exe's does if the handler returns). Returns the byte.
pub fn fn_00b40800(e: &mut Engine, this: Ptr<CTreeFileAccess>) -> u8 {
    let index = e.get(this, CTreeFileAccess::m_nIndex);
    e.set(this, CTreeFileAccess::m_nIndex, index.wrapping_add(1));
    let first = e.get(this, CTreeFileAccess::m_vMemoryFirst).addr();
    let last = e.get(this, CTreeFileAccess::m_vMemoryLast).addr();
    if index >= last.wrapping_sub(first) {
        e.call(INVALID_PARAMETER, &args![]);
    }
    e.mem.u8(first.wrapping_add(index))
}
