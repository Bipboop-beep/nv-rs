//! The frond engine's geometry building (the Xbox PDB source unit
//! `SpeedTree/frondengine`), native, sixth group: the blade geometry of frond type 0 and its
//! strip indices, the cross-section geometry of type 1 and its strip indices, the profile points
//! and normals both use, and the upload of a vertex's eight texture-coordinate floats.
//!
//! The family runs on both thread kinds. Every x87 step is the translation's: a float is loaded
//! with `FLD dword` (`x87_load32`), stored with `FSTP dword` (`x87_store32`), a float copied
//! through the x87 stack is quieted, and a float becomes an integer through `_ftol2` (the crt
//! family's) or `FISTP qword` (the truncating control word), never an `as` cast.
//!
//! The game objects stay in guest memory where the game made them. `CFrondEngine` is 0x84 bytes
//! (the PC's `std::vector`s are 0x18), `SFrondGuide` 0x38, `SFrondVertex` 0x38 and
//! `CIndexedGeometry` 0x190.

use super::branch::{copy_float, copy_words, vector_at, vector_len, OPERATOR_NEW};
use super::{frond_b, frond_c, frond_g, idvspline_vector, indexedgeometry, speedtreert_d, FAMILY};
use crate::crt;
use engine_core::ptr::Ptr;
use engine_core::x87::{fistp_chop64, x87_load32, x87_quiet, x87_quiet_bits, x87_store32};
use engine_core::{args, typed_call, Engine};

/// `CFrondEngine`'s fields this group reads.
const ENGINE_GEOMETRY: u32 = 0x00;
const ENGINE_LIGHTING: u32 = 0x04;
const ENGINE_BLADES: u32 = 0x3c;
const ENGINE_PROFILE: u32 = 0x40;
const ENGINE_PROFILE_SEGMENTS: u32 = 0x44;
const ENGINE_LOD_LEVELS: u32 = 0x68;
const ENGINE_MIN_LENGTH_SEGMENTS: u32 = 0x7c;
const ENGINE_MIN_CROSS_SEGMENTS: u32 = 0x80;
/// `SFrondGuide`'s fields.
const GUIDE_RADIUS: u32 = 0x1c;
const GUIDE_MAP_INDEX: u32 = 0x20;
const GUIDE_OFFSET_ANGLE: u32 = 0x24;
const GUIDE_VERTEX_START: u32 = 0x30;
const GUIDE_VERTICES_PER_VERTEX: u32 = 0x34;
/// `SFrondVertex`'s fields.
const VERTEX_SIZE: u32 = 0x38;
const VERTEX_TRANSFORM: u32 = 0x0c;
const VERTEX_CROSS_SECTION_WEIGHT: u32 = 0x30;
const VERTEX_WIND_GROUP: u32 = 0x34;
/// `CIndexedGeometry`'s fields this group reads or writes.
const GEOMETRY_VERTEX_WEIGHTING: u32 = 0x08;
const GEOMETRY_VERTEX_COUNTER: u32 = 0x22;
const GEOMETRY_STRIP_COUNTER: u32 = 0x26;
const GEOMETRY_COORDS: u32 = 0x88;

/// `CVec3::Distance` (`00b04d40`, result in `ST0`).
const VEC3_DISTANCE: u32 = 0x00b0_4d40;
/// The `std::vector<CVec3>` helpers: constructor (`00b1e3e0`), `push_back` (`00b1e4c0`) and the
/// tidy (`00b1fca0`); the `std::vector<float>` constructor (`00449fd0`), `push_back`
/// (`006578e0`), `operator[]` (`006578b0`) and tidy (`0065f240`); the proxy release of those
/// vectors (`0065d6e0`, `00b39460`).
const CVEC3_VECTOR_CONSTRUCT: u32 = 0x00b1_e3e0;
const CVEC3_VECTOR_PUSH: u32 = 0x00b1_e4c0;
const CVEC3_VECTOR_TIDY: u32 = 0x00b1_fca0;
const FLOAT_VECTOR_CONSTRUCT: u32 = 0x0044_9fd0;
const FLOAT_VECTOR_PUSH: u32 = 0x0065_78e0;
const FLOAT_VECTOR_AT: u32 = 0x0065_78b0;
const FLOAT_VECTOR_TIDY: u32 = 0x0065_f240;
const FLOAT_VECTOR_RELEASE: u32 = 0x0065_d6e0;
/// The vectors of float vectors: constructor (`00b31270`) and tidy (`00b1fe80`).
const VECTOR_VECTOR_CONSTRUCT: u32 = 0x00b3_1270;
const FLOAT_VECTOR_VECTOR_TIDY: u32 = 0x00b1_fe80;
/// `CIndexedGeometry`'s address getters: the coordinates (`00b30f80`) and texture coordinates
/// (`00b30fd0`) of a vertex, and `00b31070`, which sets a vertex's eight texture floats.
const GEOMETRY_COORD_POINTER: u32 = 0x00b3_0f80;
const GEOMETRY_TEX_COORD_POINTER: u32 = 0x00b3_0fd0;
const GEOMETRY_SET_TEX_COORDS: u32 = 0x00b3_1070;
/// `CIdvBezierSpline::Evaluate` (`this` = the spline, one float, result in `ST0`).
const SPLINE_EVALUATE: u32 = 0x00b3_7ad0;
/// The C runtime's `atan2` (two doubles, result in `ST0`), `sin`, `cos` and `memcpy`.
const ATAN2: u32 = 0x00ec_9760;
const SIN: u32 = 0x00ec_a060;
const COS: u32 = 0x00ec_9f30;
const MEMCPY: u32 = 0x00ec_44d0;
/// The exe's constants these functions read: the doubles 1.0 and 0.5, the blade angle numerator,
/// the mirroring factor, the minimum normal length, the texture-coordinate scale, the profile
/// angle offset and the half float.
const ONE_DOUBLE: u32 = 0x0101_2070;
const SCALE_DOUBLE: u32 = 0x0101_1588;
const BLADE_ANGLE_NUMERATOR: u32 = 0x0104_ed58;
const MIRROR_FACTOR: u32 = 0x0101_a6b0;
const MINIMUM_NORMAL_LENGTH: u32 = 0x010a_54ec;
const TEXTURE_SCALE: u32 = 0x010a_54e8;
const PROFILE_ANGLE_OFFSET: u32 = 0x011f_8c9c;
const HALF_FLOAT: u32 = 0x0101_6248;

/// `FLD dword`: a float in memory as the x87 value.
#[inline]
fn ld(e: &Engine, at: u32) -> f64 {
    x87_load32(e.mem.u32(at))
}

/// `FSTP dword`: the x87 value stored as a float.
#[inline]
fn st(e: &mut Engine, at: u32, value: f64) {
    e.mem.set_u32(at, x87_store32(value));
}

/// A word read as a signed integer (the same bits).
#[inline]
fn signed(value: u32) -> i32 {
    i32::from_ne_bytes(value.to_ne_bytes())
}

/// A signed integer as its word (the same bits).
#[inline]
fn word(value: i32) -> u32 {
    u32::from_ne_bytes(value.to_ne_bytes())
}

/// The low word, as the exe passes a `WORD`.
#[allow(clippy::cast_possible_truncation)]
#[inline]
fn low16(value: u32) -> u16 {
    value as u16
}

/// The low word read as a signed 16-bit integer (the same bits).
#[inline]
fn low16_signed(value: u32) -> i16 {
    i16::from_ne_bytes(low16(value).to_ne_bytes())
}

/// `_ftol2` of an x87 value (the crt family's), its low word.
#[inline]
fn ftol(e: &mut Engine, value: f64) -> i32 {
    let whole = typed_call!(crt::FAMILY, 0x00ec_62c0, crt::math::ftol2_sse(e, value));
    signed(crt::low_word(whole))
}

/// `FISTP qword` under the truncating rounding control, its low word.
#[inline]
fn truncate_low(value: f64) -> u32 {
    let [a, b, c, d, ..] = fistp_chop64(value).to_le_bytes();
    u32::from_le_bytes([a, b, c, d])
}

// Typed from 00b19ad0
/// Writes the blade geometry of one guide (frond type 0): for an engine with a geometry and a
/// lighting engine, the guide's start index becomes the geometry's vertex counter and its
/// vertices per guide vertex 2. For each blade the guide vertex transforms are turned about X by
/// the blade's angle plus the guide's offset angle; each guide vertex gives two geometry
/// vertices (position plus and minus the radius along the blade direction, averaged with the
/// neighbouring ring for the middle ones), their texture coordinates, attributes and wind
/// weights, and finally the accumulated edge lengths rewrite the texture coordinates.
#[allow(clippy::cast_possible_truncation)] // the exe's float stores
pub fn blade_geometry(e: &mut Engine, this: Ptr, guide: Ptr) {
    let g = guide.addr();
    if e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY)) == 0
        || e.mem.u32(this.addr().wrapping_add(ENGINE_LIGHTING)) == 0
    {
        return;
    }
    let blades = e.mem.u32(this.addr().wrapping_add(ENGINE_BLADES));
    let step = (e.global::<f64>(BLADE_ANGLE_NUMERATOR) / f64::from(blades)) as f32;
    let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
    let counter = u32::from(e.mem.u16(geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER)));
    e.mem.set_u32(g.wrapping_add(GUIDE_VERTEX_START), counter);
    e.mem.set_u32(g.wrapping_add(GUIDE_VERTICES_PER_VERTEX), 2);
    e.with_stack(0x200, |e, frame| {
        let f = frame.addr();
        let rotation = f;
        let axis = f.wrapping_add(0x24);
        let direction = f.wrapping_add(0x30);
        let profile = f.wrapping_add(0x3c);
        let point_a = f.wrapping_add(0x48);
        let point_b = f.wrapping_add(0x54);
        let point_c = f.wrapping_add(0x60);
        let binormal = f.wrapping_add(0x6c);
        let texture = f.wrapping_add(0x78);
        let color = f.wrapping_add(0x80);
        let points = f.wrapping_add(0x90);
        let left_lengths = f.wrapping_add(0xa8);
        let right_lengths = f.wrapping_add(0xc0);
        let left_total = f.wrapping_add(0xd8);
        let right_total = f.wrapping_add(0xdc);
        let left_texture = f.wrapping_add(0xe0);
        let right_texture = f.wrapping_add(0xe8);
        let edge_a = f.wrapping_add(0xf0);
        let edge_b = f.wrapping_add(0xfc);
        let scratch = |k: u32| f.wrapping_add(0x108).wrapping_add(0x0c * k);
        let mut blade = 0u32;
        while blade < e.mem.u32(this.addr().wrapping_add(ENGINE_BLADES)) {
            let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
            let start = u32::from(e.mem.u16(geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER)));
            e.call(CVEC3_VECTOR_CONSTRUCT, &args![points]);
            for k in [8u32, 4, 0] {
                e.mem.set_f32(binormal.wrapping_add(k), 0.0);
            }
            let mut i = 0u32;
            while i < vector_len(e, g, 0x38) {
                for (k, value) in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
                    .iter()
                    .enumerate()
                {
                    e.mem.set_f32(rotation.wrapping_add(4 * k as u32), *value);
                }
                if i < vector_len(e, g, 0x38).wrapping_sub(1) {
                    let vertex = vector_at(e, g, i, VERTEX_SIZE);
                    copy_words(e, rotation, vertex.wrapping_add(VERTEX_TRANSFORM), 9);
                } else {
                    let vertex = vector_at(e, g, i.wrapping_sub(1), VERTEX_SIZE);
                    copy_words(e, rotation, vertex.wrapping_add(VERTEX_TRANSFORM), 9);
                }
                let angle = (f64::from(blade) * f64::from(step)
                    + ld(e, g.wrapping_add(GUIDE_OFFSET_ANGLE))) as f32;
                typed_call!(
                    FAMILY,
                    0x00b1_ae00,
                    frond_g::rotate_x(e, Ptr::new(rotation), angle)
                );
                e.mem.set_f32(axis, 0.0);
                e.mem.set_f32(axis.wrapping_add(4), 1.0);
                e.mem.set_f32(axis.wrapping_add(8), 0.0);
                typed_call!(
                    FAMILY,
                    0x00b1_2890,
                    super::branch::vector_times_matrix(
                        e,
                        Ptr::new(axis),
                        Ptr::new(profile),
                        Ptr::new(rotation)
                    )
                );
                e.call(CVEC3_VECTOR_PUSH, &args![points, profile]);
                for k in [8u32, 4, 0] {
                    e.mem.set_f32(direction.wrapping_add(k), 0.0);
                }
                // The direction along the guide: the second vertex minus the first for the
                // first vertex, otherwise this vertex minus the first.
                if i == 0 {
                    let first = vector_at(e, g, 0, VERTEX_SIZE);
                    let second = vector_at(e, g, i.wrapping_add(1), VERTEX_SIZE);
                    let difference = typed_call!(
                        FAMILY,
                        0x00b1_3040,
                        super::branch::difference_of(
                            e,
                            Ptr::new(second),
                            Ptr::new(scratch(0)),
                            Ptr::new(first)
                        )
                    )
                    .addr();
                    copy_words(e, direction, difference, 3);
                } else {
                    let first = vector_at(e, g, 0, VERTEX_SIZE);
                    let current = vector_at(e, g, i, VERTEX_SIZE);
                    let difference = typed_call!(
                        FAMILY,
                        0x00b1_3040,
                        super::branch::difference_of(
                            e,
                            Ptr::new(current),
                            Ptr::new(scratch(0)),
                            Ptr::new(first)
                        )
                    )
                    .addr();
                    copy_words(e, direction, difference, 3);
                }
                typed_call!(
                    FAMILY,
                    0x00b1_2790,
                    super::branch::normalize(e, Ptr::new(direction))
                );
                for k in [8u32, 4, 0] {
                    e.mem.set_f32(point_a.wrapping_add(k), 0.0);
                    e.mem.set_f32(point_b.wrapping_add(k), 0.0);
                }
                let count = vector_len(e, g, 0x38);
                let radius = x87_quiet_bits(e.mem.u32(g.wrapping_add(GUIDE_RADIUS)));
                let half = x87_quiet_bits(e.global::<u32>(HALF_FLOAT));
                if i == count.wrapping_sub(1) && count != 0 {
                    // The last vertex: the previous vertex's direction.
                    let toward = vector_at(e, points, i.wrapping_sub(1), 0x0c);
                    let vertex = vector_at(e, g, i, VERTEX_SIZE);
                    let scaled = typed_call!(
                        FAMILY,
                        0x00b0_cff0,
                        speedtreert_d::vec3_scale(
                            e,
                            Ptr::new(toward),
                            Ptr::new(scratch(1)),
                            f32::from_bits(radius)
                        )
                    )
                    .addr();
                    let sum = typed_call!(
                        FAMILY,
                        0x00b0_cf90,
                        speedtreert_d::vec3_add(
                            e,
                            Ptr::new(vertex),
                            Ptr::new(scratch(2)),
                            Ptr::new(scaled)
                        )
                    )
                    .addr();
                    copy_words(e, point_a, sum, 3);
                    let toward = vector_at(e, points, i.wrapping_sub(1), 0x0c);
                    let vertex = vector_at(e, g, i, VERTEX_SIZE);
                    let scaled = typed_call!(
                        FAMILY,
                        0x00b0_cff0,
                        speedtreert_d::vec3_scale(
                            e,
                            Ptr::new(toward),
                            Ptr::new(scratch(3)),
                            f32::from_bits(radius)
                        )
                    )
                    .addr();
                    let difference = typed_call!(
                        FAMILY,
                        0x00b1_3040,
                        super::branch::difference_of(
                            e,
                            Ptr::new(vertex),
                            Ptr::new(scratch(4)),
                            Ptr::new(scaled)
                        )
                    )
                    .addr();
                    copy_words(e, point_b, difference, 3);
                } else if i > 0 && i < count.wrapping_sub(1) {
                    // A middle vertex: the average of the previous vertex's ring and its own.
                    for k in [8u32, 4, 0] {
                        e.mem.set_f32(point_c.wrapping_add(k), 0.0);
                    }
                    let toward = vector_at(e, points, i.wrapping_sub(1), 0x0c);
                    let vertex = vector_at(e, g, i, VERTEX_SIZE);
                    let scaled = typed_call!(
                        FAMILY,
                        0x00b0_cff0,
                        speedtreert_d::vec3_scale(
                            e,
                            Ptr::new(toward),
                            Ptr::new(scratch(5)),
                            f32::from_bits(radius)
                        )
                    )
                    .addr();
                    let sum = typed_call!(
                        FAMILY,
                        0x00b0_cf90,
                        speedtreert_d::vec3_add(
                            e,
                            Ptr::new(vertex),
                            Ptr::new(scratch(6)),
                            Ptr::new(scaled)
                        )
                    )
                    .addr();
                    copy_words(e, point_c, sum, 3);
                    let vertex = vector_at(e, g, i, VERTEX_SIZE);
                    let scaled = typed_call!(
                        FAMILY,
                        0x00b0_cff0,
                        speedtreert_d::vec3_scale(
                            e,
                            Ptr::new(profile),
                            Ptr::new(scratch(7)),
                            f32::from_bits(radius)
                        )
                    )
                    .addr();
                    let sum = typed_call!(
                        FAMILY,
                        0x00b0_cf90,
                        speedtreert_d::vec3_add(
                            e,
                            Ptr::new(vertex),
                            Ptr::new(scratch(8)),
                            Ptr::new(scaled)
                        )
                    )
                    .addr();
                    copy_words(e, point_a, sum, 3);
                    let total = typed_call!(
                        FAMILY,
                        0x00b0_cf90,
                        speedtreert_d::vec3_add(
                            e,
                            Ptr::new(point_a),
                            Ptr::new(scratch(9)),
                            Ptr::new(point_c)
                        )
                    )
                    .addr();
                    let average = typed_call!(
                        FAMILY,
                        0x00b0_cff0,
                        speedtreert_d::vec3_scale(
                            e,
                            Ptr::new(total),
                            Ptr::new(scratch(10)),
                            f32::from_bits(half)
                        )
                    )
                    .addr();
                    copy_words(e, point_a, average, 3);
                    let toward = vector_at(e, points, i.wrapping_sub(1), 0x0c);
                    let vertex = vector_at(e, g, i, VERTEX_SIZE);
                    let scaled = typed_call!(
                        FAMILY,
                        0x00b0_cff0,
                        speedtreert_d::vec3_scale(
                            e,
                            Ptr::new(toward),
                            Ptr::new(scratch(11)),
                            f32::from_bits(radius)
                        )
                    )
                    .addr();
                    let difference = typed_call!(
                        FAMILY,
                        0x00b1_3040,
                        super::branch::difference_of(
                            e,
                            Ptr::new(vertex),
                            Ptr::new(scratch(12)),
                            Ptr::new(scaled)
                        )
                    )
                    .addr();
                    copy_words(e, point_c, difference, 3);
                    let vertex = vector_at(e, g, i, VERTEX_SIZE);
                    let scaled = typed_call!(
                        FAMILY,
                        0x00b0_cff0,
                        speedtreert_d::vec3_scale(
                            e,
                            Ptr::new(profile),
                            Ptr::new(scratch(13)),
                            f32::from_bits(radius)
                        )
                    )
                    .addr();
                    let difference = typed_call!(
                        FAMILY,
                        0x00b1_3040,
                        super::branch::difference_of(
                            e,
                            Ptr::new(vertex),
                            Ptr::new(scratch(14)),
                            Ptr::new(scaled)
                        )
                    )
                    .addr();
                    copy_words(e, point_b, difference, 3);
                    let total = typed_call!(
                        FAMILY,
                        0x00b0_cf90,
                        speedtreert_d::vec3_add(
                            e,
                            Ptr::new(point_b),
                            Ptr::new(scratch(15)),
                            Ptr::new(point_c)
                        )
                    )
                    .addr();
                    let average = typed_call!(
                        FAMILY,
                        0x00b0_cff0,
                        speedtreert_d::vec3_scale(
                            e,
                            Ptr::new(total),
                            Ptr::new(scratch(16)),
                            f32::from_bits(half)
                        )
                    )
                    .addr();
                    copy_words(e, point_b, average, 3);
                } else {
                    // The first vertex.
                    let vertex = vector_at(e, g, i, VERTEX_SIZE);
                    let scaled = typed_call!(
                        FAMILY,
                        0x00b0_cff0,
                        speedtreert_d::vec3_scale(
                            e,
                            Ptr::new(profile),
                            Ptr::new(scratch(5)),
                            f32::from_bits(radius)
                        )
                    )
                    .addr();
                    let sum = typed_call!(
                        FAMILY,
                        0x00b0_cf90,
                        speedtreert_d::vec3_add(
                            e,
                            Ptr::new(vertex),
                            Ptr::new(scratch(6)),
                            Ptr::new(scaled)
                        )
                    )
                    .addr();
                    copy_words(e, point_a, sum, 3);
                    let vertex = vector_at(e, g, i, VERTEX_SIZE);
                    let scaled = typed_call!(
                        FAMILY,
                        0x00b0_cff0,
                        speedtreert_d::vec3_scale(
                            e,
                            Ptr::new(profile),
                            Ptr::new(scratch(7)),
                            f32::from_bits(radius)
                        )
                    )
                    .addr();
                    let difference = typed_call!(
                        FAMILY,
                        0x00b1_3040,
                        super::branch::difference_of(
                            e,
                            Ptr::new(vertex),
                            Ptr::new(scratch(8)),
                            Ptr::new(scaled)
                        )
                    )
                    .addr();
                    copy_words(e, point_b, difference, 3);
                }
                let along = (f64::from(i)
                    / (f64::from(vector_len(e, g, 0x38)) - e.global::<f64>(ONE_DOUBLE)))
                    as f32;
                let map_index = u32::from(e.mem.u8(g.wrapping_add(GUIDE_MAP_INDEX)));
                let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
                typed_call!(
                    FAMILY,
                    0x00b3_00c0,
                    indexedgeometry::add_position(e, Ptr::new(geometry), Ptr::new(point_a))
                );
                e.mem.set_f32(texture, 1.0);
                e.mem.set_f32(texture.wrapping_add(4), x87_quiet(along));
                typed_call!(
                    FAMILY,
                    0x00b3_01f0,
                    indexedgeometry::add_tex_coords(
                        e,
                        Ptr::new(geometry),
                        Ptr::new(texture),
                        low16_signed(map_index)
                    )
                );
                blade_vertex_tail(
                    e,
                    this,
                    g,
                    i,
                    direction,
                    profile,
                    binormal,
                    color,
                    scratch(0),
                    false,
                );
                let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
                typed_call!(
                    FAMILY,
                    0x00b3_00c0,
                    indexedgeometry::add_position(e, Ptr::new(geometry), Ptr::new(point_b))
                );
                e.mem.set_f32(texture, 0.0);
                let map_index = u32::from(e.mem.u8(g.wrapping_add(GUIDE_MAP_INDEX)));
                typed_call!(
                    FAMILY,
                    0x00b3_01f0,
                    indexedgeometry::add_tex_coords(
                        e,
                        Ptr::new(geometry),
                        Ptr::new(texture),
                        low16_signed(map_index)
                    )
                );
                blade_vertex_tail(
                    e,
                    this,
                    g,
                    i,
                    direction,
                    profile,
                    binormal,
                    color,
                    scratch(1),
                    true,
                );
                i += 1;
            }
            // The accumulated lengths of the two edges of the blade.
            e.mem.set_f32(left_total, 0.0);
            e.mem.set_f32(right_total, 0.0);
            e.call(FLOAT_VECTOR_CONSTRUCT, &args![left_lengths]);
            e.call(FLOAT_VECTOR_CONSTRUCT, &args![right_lengths]);
            let count = vector_len(e, g, 0x38);
            let mut k = 0u32;
            while k < count.wrapping_sub(1) {
                let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
                let first = e.mem.u32(g.wrapping_add(GUIDE_VERTEX_START));
                let pair = first.wrapping_add(k.wrapping_mul(2));
                let near = e.call(GEOMETRY_COORD_POINTER, &args![geometry, pair]).u32();
                let far = e
                    .call(
                        GEOMETRY_COORD_POINTER,
                        &args![
                            geometry,
                            first.wrapping_add(k.wrapping_mul(2)).wrapping_add(2)
                        ],
                    )
                    .u32();
                for axis_index in 0..3u32 {
                    copy_float(
                        e,
                        edge_a.wrapping_add(4 * axis_index),
                        near.wrapping_add(4 * axis_index),
                    );
                }
                typed_call!(
                    FAMILY,
                    0x00b1_ada0,
                    frond_g::vec3_construct(
                        e,
                        Ptr::new(edge_b),
                        x87_quiet(e.mem.f32(far)),
                        x87_quiet(e.mem.f32(far.wrapping_add(4))),
                        x87_quiet(e.mem.f32(far.wrapping_add(8)))
                    )
                );
                let distance = e.call(VEC3_DISTANCE, &args![edge_a, edge_b]).f64();
                let total = distance + ld(e, left_total);
                st(e, left_total, total);
                e.call(FLOAT_VECTOR_PUSH, &args![left_lengths, left_total]);
                let near = e
                    .call(
                        GEOMETRY_COORD_POINTER,
                        &args![
                            geometry,
                            first.wrapping_add(k.wrapping_mul(2)).wrapping_add(1)
                        ],
                    )
                    .u32();
                let far = e
                    .call(
                        GEOMETRY_COORD_POINTER,
                        &args![
                            geometry,
                            first.wrapping_add(k.wrapping_mul(2)).wrapping_add(3)
                        ],
                    )
                    .u32();
                typed_call!(
                    FAMILY,
                    0x00b1_add0,
                    frond_c::vec3_store(
                        e,
                        Ptr::new(edge_a),
                        x87_quiet(e.mem.f32(near)),
                        x87_quiet(e.mem.f32(near.wrapping_add(4))),
                        x87_quiet(e.mem.f32(near.wrapping_add(8)))
                    )
                );
                typed_call!(
                    FAMILY,
                    0x00b1_add0,
                    frond_c::vec3_store(
                        e,
                        Ptr::new(edge_b),
                        x87_quiet(e.mem.f32(far)),
                        x87_quiet(e.mem.f32(far.wrapping_add(4))),
                        x87_quiet(e.mem.f32(far.wrapping_add(8)))
                    )
                );
                let distance = e.call(VEC3_DISTANCE, &args![edge_a, edge_b]).f64();
                let total = distance + ld(e, right_total);
                st(e, right_total, total);
                e.call(FLOAT_VECTOR_PUSH, &args![right_lengths, right_total]);
                k += 1;
            }
            let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
            e.mem.set_u16(
                geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER),
                low16(start.wrapping_add(2)),
            );
            let mut k = 1u32;
            while k < count.wrapping_sub(1) {
                let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
                let first = e.mem.u32(g.wrapping_add(GUIDE_VERTEX_START));
                let pointer = e
                    .call(
                        GEOMETRY_TEX_COORD_POINTER,
                        &args![geometry, first.wrapping_add(k.wrapping_mul(2))],
                    )
                    .u32();
                let u = x87_quiet_bits(e.mem.u32(pointer));
                e.mem.set_u32(left_texture, u);
                let length = e
                    .call(FLOAT_VECTOR_AT, &args![left_lengths, k.wrapping_sub(1)])
                    .u32();
                let v = (f64::from(e.mem.f32(length)) / ld(e, left_total) * ld(e, TEXTURE_SCALE))
                    as f32;
                e.mem.set_f32(left_texture.wrapping_add(4), v);
                let map_index = u32::from(e.mem.u8(g.wrapping_add(GUIDE_MAP_INDEX)));
                typed_call!(
                    FAMILY,
                    0x00b3_01f0,
                    indexedgeometry::add_tex_coords(
                        e,
                        Ptr::new(geometry),
                        Ptr::new(left_texture),
                        low16_signed(map_index)
                    )
                );
                let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
                let counter = u32::from(e.mem.u16(geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER)));
                e.mem.set_u16(
                    geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER),
                    low16(counter.wrapping_add(1)),
                );
                let first = e.mem.u32(g.wrapping_add(GUIDE_VERTEX_START));
                let pointer = e
                    .call(
                        GEOMETRY_TEX_COORD_POINTER,
                        &args![
                            geometry,
                            first.wrapping_add(k.wrapping_mul(2)).wrapping_add(1)
                        ],
                    )
                    .u32();
                let u = x87_quiet_bits(e.mem.u32(pointer));
                e.mem.set_u32(right_texture, u);
                let length = e
                    .call(FLOAT_VECTOR_AT, &args![right_lengths, k.wrapping_sub(1)])
                    .u32();
                let v = (f64::from(e.mem.f32(length)) / ld(e, right_total) * ld(e, TEXTURE_SCALE))
                    as f32;
                e.mem.set_f32(right_texture.wrapping_add(4), v);
                let map_index = u32::from(e.mem.u8(g.wrapping_add(GUIDE_MAP_INDEX)));
                typed_call!(
                    FAMILY,
                    0x00b3_01f0,
                    indexedgeometry::add_tex_coords(
                        e,
                        Ptr::new(geometry),
                        Ptr::new(right_texture),
                        low16_signed(map_index)
                    )
                );
                let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
                let counter = u32::from(e.mem.u16(geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER)));
                e.mem.set_u16(
                    geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER),
                    low16(counter.wrapping_add(1)),
                );
                k += 1;
            }
            for _ in 0..2 {
                let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
                let counter = u32::from(e.mem.u16(geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER)));
                e.mem.set_u16(
                    geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER),
                    low16(counter.wrapping_add(1)),
                );
            }
            e.call(FLOAT_VECTOR_TIDY, &args![right_lengths]);
            e.call(FLOAT_VECTOR_RELEASE, &args![right_lengths]);
            e.call(FLOAT_VECTOR_TIDY, &args![left_lengths]);
            e.call(FLOAT_VECTOR_RELEASE, &args![left_lengths]);
            e.call(CVEC3_VECTOR_TIDY, &args![points]);
            typed_call!(
                FAMILY,
                0x00b3_9460,
                idvspline_vector::vector_proxy_delete(e, Ptr::new(points))
            );
            blade += 1;
        }
    });
}

/// The tail the two vertices of a blade share: white colour, the guide direction as normal, the
/// blade direction as tangent, their cross product as binormal (normalised unless shorter than
/// the minimum), and the wind weight and vertex counter.
#[allow(clippy::too_many_arguments)]
fn blade_vertex_tail(
    e: &mut Engine,
    this: Ptr,
    guide: u32,
    index: u32,
    direction: u32,
    profile: u32,
    binormal: u32,
    color: u32,
    cross: u32,
    second: bool,
) {
    let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
    for k in 0..4u32 {
        e.mem.set_f32(color.wrapping_add(4 * k), 1.0);
    }
    typed_call!(
        FAMILY,
        0x00b3_0020,
        indexedgeometry::add_color(e, Ptr::new(geometry), Ptr::new(color))
    );
    typed_call!(
        FAMILY,
        0x00b3_0190,
        indexedgeometry::add_normal(e, Ptr::new(geometry), Ptr::new(direction))
    );
    typed_call!(
        FAMILY,
        0x00b3_05f0,
        indexedgeometry::add_tangent(e, Ptr::new(geometry), Ptr::new(profile))
    );
    let product = typed_call!(
        FAMILY,
        0x00b1_2810,
        super::branch::cross(e, Ptr::new(profile), Ptr::new(cross), Ptr::new(direction))
    )
    .addr();
    copy_words(e, binormal, product, 3);
    let length = f64::from(typed_call!(
        FAMILY,
        0x00b1_4230,
        super::branch::fast_length(e, Ptr::new(binormal))
    ));
    let minimum = f64::from(e.global::<f32>(MINIMUM_NORMAL_LENGTH));
    if minimum > length {
        copy_words(e, binormal, direction, 3);
    } else {
        typed_call!(
            FAMILY,
            0x00b1_2790,
            super::branch::normalize(e, Ptr::new(binormal))
        );
    }
    typed_call!(
        FAMILY,
        0x00b3_0660,
        indexedgeometry::add_binormal(e, Ptr::new(geometry), Ptr::new(binormal))
    );
    if e.mem.u8(geometry.wrapping_add(GEOMETRY_VERTEX_WEIGHTING)) != 0 {
        if second {
            let vertex = vector_at(e, guide, index, VERTEX_SIZE);
            let group = e.mem.u8(vertex.wrapping_add(VERTEX_WIND_GROUP));
            let element = typed_call!(
                FAMILY,
                0x00b1_db00,
                frond_b::element_at(e, Ptr::new(guide), index)
            )
            .addr();
            let weight =
                x87_quiet_bits(e.mem.u32(element.wrapping_add(VERTEX_CROSS_SECTION_WEIGHT)));
            typed_call!(
                FAMILY,
                0x00b3_0560,
                indexedgeometry::add_wind(e, Ptr::new(geometry), f32::from_bits(weight), group)
            );
        } else {
            let vertex = vector_at(e, guide, index, VERTEX_SIZE);
            let _ = vector_at(e, guide, index, VERTEX_SIZE);
            let group = e.mem.u8(vertex.wrapping_add(VERTEX_WIND_GROUP));
            let first = e.mem.u32(guide.wrapping_add(0x0c));
            let weight = x87_quiet_bits(
                e.mem.u32(
                    first
                        .wrapping_add(index.wrapping_mul(VERTEX_SIZE))
                        .wrapping_add(VERTEX_CROSS_SECTION_WEIGHT),
                ),
            );
            typed_call!(
                FAMILY,
                0x00b3_0560,
                indexedgeometry::add_wind(e, Ptr::new(geometry), f32::from_bits(weight), group)
            );
        }
    }
    let counter = u32::from(e.mem.u16(geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER)));
    e.mem.set_u16(
        geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER),
        low16(counter.wrapping_add(1)),
    );
}

// Typed from 00b1aed0
/// For every blade of an engine that has a geometry: builds the triangle-strip index list of one
/// guide's vertex vector, `2 * vertices` indices of the form `(blade * 2) * vertices + offset +
/// i`, in a new buffer, registers it as a strip of detail level `level` in the geometry and
/// increments the geometry's strip counter.
#[allow(clippy::cast_possible_truncation)] // the exe's float stores
pub fn blade_strips(e: &mut Engine, this: Ptr, level: u16, offset: u32, vertices: Ptr) {
    if e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY)) == 0 {
        return;
    }
    let mut blade = 0u32;
    while blade < e.mem.u32(this.addr().wrapping_add(ENGINE_BLADES)) {
        let length = low16(vector_len(e, vertices.addr(), 0x38) << 1);
        let bytes = u32::from(length).saturating_mul(2);
        let buffer = e.call(OPERATOR_NEW, &args![bytes]).u32();
        let mut written = 0u32;
        let mut index = 0u32;
        while index < vector_len(e, vertices.addr(), 0x38) << 1 {
            let per_blade = vector_len(e, vertices.addr(), 0x38);
            let value = (blade << 1)
                .wrapping_mul(per_blade)
                .wrapping_add(offset)
                .wrapping_add(index);
            e.mem
                .set_u16(buffer.wrapping_add(written * 2), low16(value));
            written += 1;
            index += 1;
        }
        let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
        typed_call!(
            FAMILY,
            0x00b2_fdc0,
            indexedgeometry::add_strip(e, Ptr::new(geometry), level, buffer, length)
        );
        let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
        let strips = u32::from(e.mem.u16(geometry.wrapping_add(GEOMETRY_STRIP_COUNTER)));
        e.mem.set_u16(
            geometry.wrapping_add(GEOMETRY_STRIP_COUNTER),
            low16(strips.wrapping_add(1)),
        );
        blade += 1;
    }
}

// Typed from 00b1b000
/// Writes the cross-section geometry of one guide (frond type 1): builds the profile points and
/// normals of the guide's radius, then for each guide vertex and profile point averages the
/// profile point turned by the vertex's transform and by the previous vertex's, adds the vertex
/// position, and writes the position, texture coordinates, colour, normal, tangent, binormal and
/// wind weight. The second pass rewrites the second texture coordinate from the accumulated
/// length of each profile column.
#[allow(clippy::cast_possible_truncation)] // the exe's float stores
pub fn cross_section_geometry(e: &mut Engine, this: Ptr, guide: Ptr) {
    let g = guide.addr();
    if e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY)) == 0
        || e.mem.u32(this.addr().wrapping_add(ENGINE_LIGHTING)) == 0
    {
        return;
    }
    e.with_stack(0x280, |e, frame| {
        let f = frame.addr();
        let normals = f;
        let column_lengths = f.wrapping_add(0x18);
        let column_totals = f.wrapping_add(0x30);
        let points = f.wrapping_add(0x48);
        let first_matrix = f.wrapping_add(0x60);
        let second_matrix = f.wrapping_add(0x84);
        let first_point = f.wrapping_add(0xa8);
        let second_point = f.wrapping_add(0xb4);
        let position = f.wrapping_add(0xc0);
        let tangent = f.wrapping_add(0xcc);
        let normal = f.wrapping_add(0xd8);
        let first_normal = f.wrapping_add(0xe4);
        let second_normal = f.wrapping_add(0xf0);
        let binormal = f.wrapping_add(0xfc);
        let texture = f.wrapping_add(0x108);
        let color = f.wrapping_add(0x110);
        let column = f.wrapping_add(0x120);
        let accumulated = f.wrapping_add(0x138);
        let zero = f.wrapping_add(0x13c);
        let edge_a = f.wrapping_add(0x140);
        let edge_b = f.wrapping_add(0x14c);
        let column_texture = f.wrapping_add(0x158);
        let scratch = |k: u32| f.wrapping_add(0x160).wrapping_add(0x0c * k);
        e.call(CVEC3_VECTOR_CONSTRUCT, &args![points]);
        e.call(CVEC3_VECTOR_CONSTRUCT, &args![normals]);
        typed_call!(
            FAMILY,
            0x00b1_be50,
            profile_points(e, this, guide, Ptr::new(points), Ptr::new(normals))
        );
        let per_vertex = vector_len(e, points, 0x0c);
        e.mem
            .set_u32(g.wrapping_add(GUIDE_VERTICES_PER_VERTEX), per_vertex);
        let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
        let start = u32::from(e.mem.u16(geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER)));
        e.mem.set_u32(g.wrapping_add(GUIDE_VERTEX_START), start);
        let one = e.global::<f64>(ONE_DOUBLE);
        let mut i = 0u32;
        while i < vector_len(e, g, 0x38) {
            let along = (f64::from(i) / (f64::from(vector_len(e, g, 0x38)) - one)) as f32;
            let mut j = 0u32;
            while j < e.mem.u32(g.wrapping_add(GUIDE_VERTICES_PER_VERTEX)) {
                let across = (f64::from(j)
                    / (f64::from(e.mem.u32(g.wrapping_add(GUIDE_VERTICES_PER_VERTEX))) - one))
                    as f32;
                let vertex = vector_at(e, g, i, VERTEX_SIZE);
                copy_words(e, first_matrix, vertex.wrapping_add(VERTEX_TRANSFORM), 9);
                let previous = if i == 0 {
                    first_matrix
                } else {
                    vector_at(e, g, i.wrapping_sub(1), VERTEX_SIZE).wrapping_add(VERTEX_TRANSFORM)
                };
                copy_words(e, second_matrix, previous, 9);
                let offset_angle = x87_quiet(e.mem.f32(g.wrapping_add(GUIDE_OFFSET_ANGLE)));
                typed_call!(
                    FAMILY,
                    0x00b1_ae00,
                    frond_g::rotate_x(e, Ptr::new(first_matrix), offset_angle)
                );
                let offset_angle = x87_quiet(e.mem.f32(g.wrapping_add(GUIDE_OFFSET_ANGLE)));
                typed_call!(
                    FAMILY,
                    0x00b1_ae00,
                    frond_g::rotate_x(e, Ptr::new(second_matrix), offset_angle)
                );
                let point = vector_at(e, points, j, 0x0c);
                typed_call!(
                    FAMILY,
                    0x00b1_2890,
                    super::branch::vector_times_matrix(
                        e,
                        Ptr::new(point),
                        Ptr::new(first_point),
                        Ptr::new(first_matrix)
                    )
                );
                let point = vector_at(e, points, j, 0x0c);
                typed_call!(
                    FAMILY,
                    0x00b1_2890,
                    super::branch::vector_times_matrix(
                        e,
                        Ptr::new(point),
                        Ptr::new(second_point),
                        Ptr::new(second_matrix)
                    )
                );
                let vertex = vector_at(e, g, i, VERTEX_SIZE);
                let half = x87_quiet_bits(e.global::<u32>(HALF_FLOAT));
                let sum = typed_call!(
                    FAMILY,
                    0x00b0_cf90,
                    speedtreert_d::vec3_add(
                        e,
                        Ptr::new(first_point),
                        Ptr::new(scratch(0)),
                        Ptr::new(second_point)
                    )
                )
                .addr();
                let average = typed_call!(
                    FAMILY,
                    0x00b0_cff0,
                    speedtreert_d::vec3_scale(
                        e,
                        Ptr::new(sum),
                        Ptr::new(scratch(1)),
                        f32::from_bits(half)
                    )
                )
                .addr();
                typed_call!(
                    FAMILY,
                    0x00b0_cf90,
                    speedtreert_d::vec3_add(
                        e,
                        Ptr::new(vertex),
                        Ptr::new(position),
                        Ptr::new(average)
                    )
                );
                typed_call!(
                    FAMILY,
                    0x00b0_cf90,
                    speedtreert_d::vec3_add(
                        e,
                        Ptr::new(first_point),
                        Ptr::new(tangent),
                        Ptr::new(second_point)
                    )
                );
                typed_call!(
                    FAMILY,
                    0x00b1_2790,
                    super::branch::normalize(e, Ptr::new(tangent))
                );
                let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
                typed_call!(
                    FAMILY,
                    0x00b3_00c0,
                    indexedgeometry::add_position(e, Ptr::new(geometry), Ptr::new(position))
                );
                e.mem.set_f32(texture, x87_quiet(across));
                e.mem.set_f32(texture.wrapping_add(4), x87_quiet(along));
                let map_index = u32::from(e.mem.u8(g.wrapping_add(GUIDE_MAP_INDEX)));
                typed_call!(
                    FAMILY,
                    0x00b3_01f0,
                    indexedgeometry::add_tex_coords(
                        e,
                        Ptr::new(geometry),
                        Ptr::new(texture),
                        low16_signed(map_index)
                    )
                );
                let element = vector_at(e, normals, j, 0x0c);
                typed_call!(
                    FAMILY,
                    0x00b1_2890,
                    super::branch::vector_times_matrix(
                        e,
                        Ptr::new(element),
                        Ptr::new(first_normal),
                        Ptr::new(first_matrix)
                    )
                );
                let element = vector_at(e, normals, j, 0x0c);
                typed_call!(
                    FAMILY,
                    0x00b1_2890,
                    super::branch::vector_times_matrix(
                        e,
                        Ptr::new(element),
                        Ptr::new(second_normal),
                        Ptr::new(second_matrix)
                    )
                );
                let half = x87_quiet_bits(e.global::<u32>(HALF_FLOAT));
                let sum = typed_call!(
                    FAMILY,
                    0x00b0_cf90,
                    speedtreert_d::vec3_add(
                        e,
                        Ptr::new(first_normal),
                        Ptr::new(scratch(2)),
                        Ptr::new(second_normal)
                    )
                )
                .addr();
                typed_call!(
                    FAMILY,
                    0x00b0_cff0,
                    speedtreert_d::vec3_scale(
                        e,
                        Ptr::new(sum),
                        Ptr::new(normal),
                        f32::from_bits(half)
                    )
                );
                typed_call!(
                    FAMILY,
                    0x00b1_2790,
                    super::branch::normalize(e, Ptr::new(normal))
                );
                for k in 0..4u32 {
                    e.mem.set_f32(color.wrapping_add(4 * k), 1.0);
                }
                typed_call!(
                    FAMILY,
                    0x00b3_0020,
                    indexedgeometry::add_color(e, Ptr::new(geometry), Ptr::new(color))
                );
                typed_call!(
                    FAMILY,
                    0x00b3_0190,
                    indexedgeometry::add_normal(e, Ptr::new(geometry), Ptr::new(normal))
                );
                typed_call!(
                    FAMILY,
                    0x00b3_05f0,
                    indexedgeometry::add_tangent(e, Ptr::new(geometry), Ptr::new(tangent))
                );
                typed_call!(
                    FAMILY,
                    0x00b1_2810,
                    super::branch::cross(
                        e,
                        Ptr::new(normal),
                        Ptr::new(binormal),
                        Ptr::new(tangent)
                    )
                );
                typed_call!(
                    FAMILY,
                    0x00b1_2790,
                    super::branch::normalize(e, Ptr::new(binormal))
                );
                typed_call!(
                    FAMILY,
                    0x00b3_0660,
                    indexedgeometry::add_binormal(e, Ptr::new(geometry), Ptr::new(binormal))
                );
                if e.mem.u8(geometry.wrapping_add(GEOMETRY_VERTEX_WEIGHTING)) != 0 {
                    let element =
                        typed_call!(FAMILY, 0x00b1_db00, frond_b::element_at(e, guide, i)).addr();
                    let group = e.mem.u8(element.wrapping_add(VERTEX_WIND_GROUP));
                    let element =
                        typed_call!(FAMILY, 0x00b1_db00, frond_b::element_at(e, guide, i)).addr();
                    let weight = x87_quiet_bits(
                        e.mem.u32(element.wrapping_add(VERTEX_CROSS_SECTION_WEIGHT)),
                    );
                    typed_call!(
                        FAMILY,
                        0x00b3_0560,
                        indexedgeometry::add_wind(
                            e,
                            Ptr::new(geometry),
                            f32::from_bits(weight),
                            group
                        )
                    );
                }
                let counter = u32::from(e.mem.u16(geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER)));
                e.mem.set_u16(
                    geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER),
                    low16(counter.wrapping_add(1)),
                );
                j += 1;
            }
            i += 1;
        }
        // The accumulated length of every profile column.
        e.call(FLOAT_VECTOR_CONSTRUCT, &args![column_totals]);
        e.call(VECTOR_VECTOR_CONSTRUCT, &args![column_lengths]);
        let mut c = 0u32;
        while c < e.mem.u32(g.wrapping_add(GUIDE_VERTICES_PER_VERTEX)) {
            e.mem.set_f32(accumulated, 0.0);
            e.call(FLOAT_VECTOR_CONSTRUCT, &args![column]);
            e.mem.set_f32(zero, 0.0);
            e.call(FLOAT_VECTOR_PUSH, &args![column, zero]);
            let mut r = 1u32;
            while r < vector_len(e, g, 0x38) {
                let per_vertex = e.mem.u32(g.wrapping_add(GUIDE_VERTICES_PER_VERTEX));
                let start = e.mem.u32(g.wrapping_add(GUIDE_VERTEX_START));
                let index_a = start
                    .wrapping_add(r.wrapping_mul(per_vertex))
                    .wrapping_add(c);
                let index_b = start
                    .wrapping_add(r.wrapping_sub(1).wrapping_mul(per_vertex))
                    .wrapping_add(c);
                let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
                let pointer_a = e
                    .call(GEOMETRY_COORD_POINTER, &args![geometry, index_a])
                    .u32();
                let pointer_b = e
                    .call(GEOMETRY_COORD_POINTER, &args![geometry, index_b])
                    .u32();
                typed_call!(
                    FAMILY,
                    0x00b1_ada0,
                    frond_g::vec3_construct(
                        e,
                        Ptr::new(edge_a),
                        x87_quiet(e.mem.f32(pointer_a)),
                        x87_quiet(e.mem.f32(pointer_a.wrapping_add(4))),
                        x87_quiet(e.mem.f32(pointer_a.wrapping_add(8)))
                    )
                );
                typed_call!(
                    FAMILY,
                    0x00b1_ada0,
                    frond_g::vec3_construct(
                        e,
                        Ptr::new(edge_b),
                        x87_quiet(e.mem.f32(pointer_b)),
                        x87_quiet(e.mem.f32(pointer_b.wrapping_add(4))),
                        x87_quiet(e.mem.f32(pointer_b.wrapping_add(8)))
                    )
                );
                let distance = e.call(VEC3_DISTANCE, &args![edge_a, edge_b]).f64();
                let total = distance + ld(e, accumulated);
                st(e, accumulated, total);
                e.call(FLOAT_VECTOR_PUSH, &args![column, accumulated]);
                r += 1;
            }
            typed_call!(
                FAMILY,
                0x00b1_e640,
                frond_c::push_float_vector(e, Ptr::new(column_lengths), Ptr::new(column))
            );
            e.call(FLOAT_VECTOR_PUSH, &args![column_totals, accumulated]);
            e.call(FLOAT_VECTOR_TIDY, &args![column]);
            e.call(FLOAT_VECTOR_RELEASE, &args![column]);
            c += 1;
        }
        let mut c = 0u32;
        while c < e.mem.u32(g.wrapping_add(GUIDE_VERTICES_PER_VERTEX)) {
            let mut r = 1u32;
            while r < vector_len(e, g, 0x38) {
                let per_vertex = e.mem.u32(g.wrapping_add(GUIDE_VERTICES_PER_VERTEX));
                let start = e.mem.u32(g.wrapping_add(GUIDE_VERTEX_START));
                let index = low16(
                    start
                        .wrapping_add(r.wrapping_mul(per_vertex))
                        .wrapping_add(c),
                );
                let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
                e.mem
                    .set_u16(geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER), index);
                let pointer = e
                    .call(
                        GEOMETRY_TEX_COORD_POINTER,
                        &args![geometry, u32::from(index)],
                    )
                    .u32();
                let across = x87_quiet_bits(e.mem.u32(pointer));
                e.mem.set_u32(column_texture, across);
                let row = vector_at(e, column_lengths, c, 0x18);
                let length = e.call(FLOAT_VECTOR_AT, &args![row, r]).u32();
                let total = e.call(FLOAT_VECTOR_AT, &args![column_totals, c]).u32();
                let along = (f64::from(e.mem.f32(length)) / f64::from(e.mem.f32(total))
                    * f64::from(e.global::<f32>(TEXTURE_SCALE))) as f32;
                e.mem.set_f32(column_texture.wrapping_add(4), along);
                let map_index = u32::from(e.mem.u8(g.wrapping_add(GUIDE_MAP_INDEX)));
                typed_call!(
                    FAMILY,
                    0x00b3_01f0,
                    indexedgeometry::add_tex_coords(
                        e,
                        Ptr::new(geometry),
                        Ptr::new(column_texture),
                        low16_signed(map_index)
                    )
                );
                let counter = u32::from(e.mem.u16(geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER)));
                e.mem.set_u16(
                    geometry.wrapping_add(GEOMETRY_VERTEX_COUNTER),
                    low16(counter.wrapping_add(1)),
                );
                r += 1;
            }
            c += 1;
        }
        e.call(FLOAT_VECTOR_VECTOR_TIDY, &args![column_lengths]);
        typed_call!(
            FAMILY,
            0x00b3_9460,
            idvspline_vector::vector_proxy_delete(e, Ptr::new(column_lengths))
        );
        e.call(FLOAT_VECTOR_TIDY, &args![column_totals]);
        e.call(FLOAT_VECTOR_RELEASE, &args![column_totals]);
        e.call(CVEC3_VECTOR_TIDY, &args![normals]);
        typed_call!(
            FAMILY,
            0x00b3_9460,
            idvspline_vector::vector_proxy_delete(e, Ptr::new(normals))
        );
        e.call(CVEC3_VECTOR_TIDY, &args![points]);
        typed_call!(
            FAMILY,
            0x00b3_9460,
            idvspline_vector::vector_proxy_delete(e, Ptr::new(points))
        );
    });
}

// Typed from 00b1b960
/// Builds the triangle-strip indices of one guide for the cross-section frond (type 1) at detail
/// level `level`: the length and cross segment counts scaled down with the level, rows of ring
/// pairs zigzagging left to right on even rows and back on odd ones, each row joined to the next
/// by a repeated index; the list is registered as a strip of the level and the strip counter
/// incremented.
#[allow(clippy::cast_possible_truncation)] // the exe's float stores
pub fn cross_section_strips(e: &mut Engine, this: Ptr, level: u32, offset: u32, guide: Ptr) {
    let g = guide.addr();
    if e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY)) == 0 {
        return;
    }
    let lod_count = e.mem.u32(this.addr().wrapping_add(ENGINE_LOD_LEVELS));
    let scale = if lod_count == 1 {
        1.0f32
    } else {
        let ratio = f64::from(level) / (f64::from(lod_count) - e.global::<f64>(ONE_DOUBLE));
        (1.0 - ratio) as f32
    };
    let vertex_count = vector_len(e, g, 0x38);
    let minimum_length = f64::from(
        e.mem
            .u32(this.addr().wrapping_add(ENGINE_MIN_LENGTH_SEGMENTS))
            .wrapping_add(1),
    ) as f32;
    let length_value = (f64::from(scale) * (f64::from(vertex_count) - f64::from(minimum_length))
        + f64::from(minimum_length)) as f32;
    let length_count = ftol(e, f64::from(length_value));
    let length_step =
        (f64::from(vector_len(e, g, 0x38)) / f64::from(length_count.wrapping_sub(1))) as f32;
    let minimum_cross = f64::from(
        e.mem
            .u32(this.addr().wrapping_add(ENGINE_MIN_CROSS_SEGMENTS))
            .wrapping_mul(2)
            .wrapping_add(1),
    ) as f32;
    let per_vertex = e.mem.u32(g.wrapping_add(GUIDE_VERTICES_PER_VERTEX));
    let cross_value = (f64::from(scale) * (f64::from(per_vertex) - f64::from(minimum_cross))
        + f64::from(minimum_cross)) as f32;
    let cross_count = ftol(e, f64::from(cross_value));
    let cross_step = (f64::from(e.mem.u32(g.wrapping_add(GUIDE_VERTICES_PER_VERTEX)))
        / f64::from(cross_count.wrapping_sub(1))) as f32;
    let rows = length_count.wrapping_sub(1);
    let total = cross_count
        .wrapping_mul(2)
        .wrapping_add(1)
        .wrapping_mul(rows)
        .wrapping_sub(1);
    let bytes = word(total).saturating_mul(2);
    let buffer = e.call(OPERATOR_NEW, &args![bytes]).u32();
    let mut written = 0u32;
    let mut row = 0i32;
    while row < length_count.wrapping_sub(1) {
        let near = ftol(e, f64::from(row) * f64::from(length_step));
        let mut far = ftol(e, f64::from(row.wrapping_add(1)) * f64::from(length_step));
        let last_vertex = (vector_len(e, g, 0x38) as i32).wrapping_sub(1);
        if row == length_count.wrapping_sub(2) || far > last_vertex {
            far = (vector_len(e, g, 0x38) as i32).wrapping_sub(1);
        }
        let gap = far.wrapping_sub(near);
        let per_vertex = e.mem.u32(g.wrapping_add(GUIDE_VERTICES_PER_VERTEX));
        let base = word(near).wrapping_mul(per_vertex);
        if row % 2 == 0 {
            let mut column = 0i32;
            while column < cross_count {
                let index = strip_column_index(e, g, column, cross_count, cross_step);
                let first = offset.wrapping_add(base).wrapping_add(index);
                e.mem
                    .set_u16(buffer.wrapping_add(2 * written), low16(first));
                written += 1;
                let across =
                    word(gap).wrapping_mul(e.mem.u32(g.wrapping_add(GUIDE_VERTICES_PER_VERTEX)));
                let second = offset
                    .wrapping_add(base)
                    .wrapping_add(index)
                    .wrapping_add(across);
                e.mem
                    .set_u16(buffer.wrapping_add(2 * written), low16(second));
                written += 1;
                column += 1;
            }
        } else {
            let mut column = cross_count.wrapping_sub(1);
            while column >= 0 {
                let index = strip_column_index(e, g, column, cross_count, cross_step);
                let first = offset.wrapping_add(base).wrapping_add(index);
                e.mem
                    .set_u16(buffer.wrapping_add(2 * written), low16(first));
                written += 1;
                let across =
                    word(gap).wrapping_mul(e.mem.u32(g.wrapping_add(GUIDE_VERTICES_PER_VERTEX)));
                let second = offset
                    .wrapping_add(base)
                    .wrapping_add(index)
                    .wrapping_add(across);
                e.mem
                    .set_u16(buffer.wrapping_add(2 * written), low16(second));
                written += 1;
                column -= 1;
            }
        }
        if row < length_count.wrapping_sub(2) {
            let previous = e.mem.u16(buffer.wrapping_add(2 * written.wrapping_sub(1)));
            e.mem.set_u16(buffer.wrapping_add(2 * written), previous);
            written += 1;
        }
        row += 1;
    }
    let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
    typed_call!(
        FAMILY,
        0x00b2_fdc0,
        indexedgeometry::add_strip(
            e,
            Ptr::new(geometry),
            low16(level),
            buffer,
            low16(word(total))
        )
    );
    let geometry = e.mem.u32(this.addr().wrapping_add(ENGINE_GEOMETRY));
    let strips = u32::from(e.mem.u16(geometry.wrapping_add(GEOMETRY_STRIP_COUNTER)));
    e.mem.set_u16(
        geometry.wrapping_add(GEOMETRY_STRIP_COUNTER),
        low16(strips.wrapping_add(1)),
    );
}

/// The index of a strip column of [`cross_section_strips`]: `column * cross_step` truncated, the
/// last column and anything above the largest index (`verticesPerGuideVertex - 1`) clamped to it.
fn strip_column_index(
    e: &Engine,
    guide: u32,
    column: i32,
    cross_count: i32,
    cross_step: f32,
) -> u32 {
    let last = e
        .mem
        .u32(guide.wrapping_add(GUIDE_VERTICES_PER_VERTEX))
        .wrapping_sub(1);
    let mut index = truncate_low(f64::from(column) * f64::from(cross_step));
    if column == cross_count.wrapping_sub(1) {
        index = last;
    }
    if index > last {
        index = last;
    }
    index
}

/// The direction (as an angle) of the profile between two of its points: `atan2(dz, dy)` of the
/// float differences of their Z and Y components, to, from.
#[allow(clippy::cast_possible_truncation)] // the exe's float stores
fn profile_slope(e: &mut Engine, points: u32, from: u32, to: u32) -> f32 {
    let to_y = vector_at(e, points, to, 0x0c);
    let from_y = vector_at(e, points, from, 0x0c);
    let to_z = vector_at(e, points, to, 0x0c);
    let from_z = vector_at(e, points, from, 0x0c);
    let dz = (ld(e, to_z.wrapping_add(8)) - ld(e, from_z.wrapping_add(8))) as f32;
    let dy = (ld(e, to_y.wrapping_add(4)) - ld(e, from_y.wrapping_add(4))) as f32;
    e.call(ATAN2, &args![f64::from(dz), f64::from(dy)]).f32()
}

// Typed from 00b1be50
/// Builds the profile of a cross-section frond for `guide`: `points` receives, for each profile
/// segment with `t = 1 - i / (segments - 1)`, the point `(0, -t * radius, spline(t) * radius -
/// spline(0) * radius)`, then the same points mirrored from the second to last back to the first.
/// `normals` receives one normal per point, `(0, cos a, sin a)` normalised, where `a` is the
/// profile direction at the point plus the angle offset.
#[allow(clippy::cast_possible_truncation)] // the exe's float stores
pub fn profile_points(e: &mut Engine, this: Ptr, guide: Ptr, points: Ptr, normals: Ptr) {
    let g = guide.addr();
    let p = points.addr();
    let profile = e.mem.u32(this.addr().wrapping_add(ENGINE_PROFILE));
    let radius = ld(e, g.wrapping_add(GUIDE_RADIUS));
    let offset = (e.call(SPLINE_EVALUATE, &args![profile, 0u32]).f64() * radius) as f32;
    let one = e.global::<f64>(ONE_DOUBLE);
    let mut i = 0u32;
    while i < e.mem.u32(this.addr().wrapping_add(ENGINE_PROFILE_SEGMENTS)) {
        let segments = e.mem.u32(this.addr().wrapping_add(ENGINE_PROFILE_SEGMENTS));
        let t = (1.0 - f64::from(i) / (f64::from(segments) - one)) as f32;
        e.with_stack(0x0c, |e, point| {
            let at = point.addr();
            for k in [8u32, 4, 0] {
                e.mem.set_f32(at.wrapping_add(k), 0.0);
            }
            e.mem.set_f32(at, 0.0);
            let y = (-f64::from(t) * ld(e, g.wrapping_add(GUIDE_RADIUS))) as f32;
            e.mem.set_f32(at.wrapping_add(4), y);
            let spline = e.mem.u32(this.addr().wrapping_add(ENGINE_PROFILE));
            let value = e
                .call(SPLINE_EVALUATE, &args![spline, x87_quiet_bits(t.to_bits())])
                .f64();
            let z = (value * ld(e, g.wrapping_add(GUIDE_RADIUS)) - f64::from(offset)) as f32;
            e.mem.set_f32(at.wrapping_add(8), z);
            e.call(CVEC3_VECTOR_PUSH, &args![points, point]);
        });
        i += 1;
    }
    let mut k = e
        .mem
        .u32(this.addr().wrapping_add(ENGINE_PROFILE_SEGMENTS))
        .wrapping_sub(2) as i32;
    while k >= 0 {
        let element = vector_at(e, p, k as u32, 0x0c);
        e.with_stack(0x0c, |e, copy| {
            copy_words(e, copy.addr(), element, 3);
            let mirrored = ld(e, copy.addr().wrapping_add(4)) * e.global::<f64>(MIRROR_FACTOR);
            st(e, copy.addr().wrapping_add(4), mirrored);
            e.call(CVEC3_VECTOR_PUSH, &args![points, copy]);
        });
        k -= 1;
    }
    let mut i = 0u32;
    while i < vector_len(e, p, 0x0c) {
        let segments = e.mem.u32(this.addr().wrapping_add(ENGINE_PROFILE_SEGMENTS));
        let angle = if i == segments.wrapping_sub(1) {
            x87_quiet(e.global::<f32>(PROFILE_ANGLE_OFFSET))
        } else if i == 0 {
            let slope = profile_slope(e, p, 0, i.wrapping_add(1));
            (f64::from(slope) + f64::from(e.global::<f32>(PROFILE_ANGLE_OFFSET))) as f32
        } else if i == vector_len(e, p, 0x0c).wrapping_sub(1) {
            let slope = profile_slope(e, p, i.wrapping_sub(1), i);
            (f64::from(slope) + f64::from(e.global::<f32>(PROFILE_ANGLE_OFFSET))) as f32
        } else {
            let forward = profile_slope(e, p, i, i.wrapping_add(1));
            let backward = profile_slope(e, p, i.wrapping_sub(1), i);
            ((f64::from(backward) + f64::from(forward)) * e.global::<f64>(SCALE_DOUBLE)
                + f64::from(e.global::<f32>(PROFILE_ANGLE_OFFSET))) as f32
        };
        let sine = e.call(SIN, &args![f64::from(angle)]).f32();
        let cosine = e.call(COS, &args![f64::from(angle)]).f32();
        e.with_stack(0x0c, |e, normal| {
            let at = normal.addr();
            e.mem.set_f32(at, 0.0);
            e.mem.set_f32(at.wrapping_add(4), cosine);
            e.mem.set_f32(at.wrapping_add(8), sine);
            typed_call!(FAMILY, 0x00b1_2790, super::branch::normalize(e, normal));
            e.call(CVEC3_VECTOR_PUSH, &args![normals, normal]);
        });
        i += 1;
    }
}

// Typed from 00b1c6d0
/// Sets the texture coordinates of every vertex of `geometry` (`this` is not read): copies the
/// eight floats at `coords`, negates the odd ones when `flip` is set, resets the geometry's
/// vertex counter and for each vertex (the coordinate vector's float count over three) calls
/// `00b31070` with the texture index and the floats, counting the vertex counter up.
#[allow(clippy::cast_possible_truncation)] // the exe's float stores
pub fn upload_tex_coords(
    e: &mut Engine,
    _this: Ptr,
    geometry: Ptr,
    texture_index: u8,
    coords: Ptr,
    flip: u8,
) {
    e.with_stack(0x20, |e, local| {
        e.call(MEMCPY, &args![local, coords, 0x20u32]);
        if flip != 0 {
            let mut k = 1u32;
            while k < 8 {
                let bits =
                    x87_quiet_bits(e.mem.u32(local.addr().wrapping_add(4 * k))) ^ 0x8000_0000;
                e.mem.set_u32(local.addr().wrapping_add(4 * k), bits);
                k += 2;
            }
        }
        e.mem
            .set_u16(geometry.addr().wrapping_add(GEOMETRY_VERTEX_COUNTER), 0);
        let mut vertex = 0i32;
        loop {
            let floats = (e
                .mem
                .u32(
                    geometry
                        .addr()
                        .wrapping_add(GEOMETRY_COORDS)
                        .wrapping_add(0x10),
                )
                .wrapping_sub(
                    e.mem.u32(
                        geometry
                            .addr()
                            .wrapping_add(GEOMETRY_COORDS)
                            .wrapping_add(0x0c),
                    ),
                ) as i32
                >> 2) as u32;
            let count = i32::from(low16(floats / 3));
            if vertex >= count {
                break;
            }
            e.call(
                GEOMETRY_SET_TEX_COORDS,
                &args![geometry, u32::from(texture_index), local],
            );
            let counter = u32::from(
                e.mem
                    .u16(geometry.addr().wrapping_add(GEOMETRY_VERTEX_COUNTER)),
            );
            e.mem.set_u16(
                geometry.addr().wrapping_add(GEOMETRY_VERTEX_COUNTER),
                low16(counter.wrapping_add(1)),
            );
            vertex += 1;
        }
    });
}
