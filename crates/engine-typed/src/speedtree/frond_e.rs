//! The frond engine's guide building (`SpeedTree/frondengine`, the Xbox PDB source unit), native,
//! fifth group: `BeginGuide`, the `SFrondGuide` constructor and destructor, `AddPoint`, the
//! `SFrondVertex` constructor, `EndGuide` and the `SFrondTexture` constructor.
//!
//! The family runs on both thread kinds. `EndGuide` does the x87 work: a float field is loaded
//! and stored as the translation does (`ld`/`st`), a distance is added to the guide's length, and
//! the radius, offset angle and surface area are scaled and stored. A float becomes an integer
//! through `x87::fistp_chop64` (the exe's truncating `FISTP`), never an `as` cast.

use super::branch::{vector_at, vector_len, OPERATOR_DELETE};
use super::{frond_b, frond_g, FAMILY};
use engine_core::ptr::Ptr;
use engine_core::x87::{fistp_chop64, x87_quiet_bits};
use engine_core::{args, typed_call, Engine};

/// `CFrondEngine`'s guide vector and texture vector (Xbox PDB, the PC offsets agree).
const GUIDE_VECTOR: u32 = 0x08;
const TEXTURE_VECTOR: u32 = 0x50;
/// `SFrondGuide`'s fields.
const GUIDE_LENGTH: u32 = 0x18;
const GUIDE_RADIUS: u32 = 0x1c;
const GUIDE_MAP_INDEX: u32 = 0x20;
const GUIDE_OFFSET_ANGLE: u32 = 0x24;
const GUIDE_SURFACE_AREA: u32 = 0x28;
const GUIDE_FUZZY_SURFACE_AREA: u32 = 0x2c;
const GUIDE_VERTEX_START: u32 = 0x30;
const GUIDE_VERTICES_PER_VERTEX: u32 = 0x34;
/// `SFrondVertex`'s fields.
const VERTEX_TRANSFORM: u32 = 0x0c;
const VERTEX_CROSS_SECTION_WEIGHT: u32 = 0x30;
const VERTEX_WIND_GROUP: u32 = 0x34;
/// `SFrondTexture`'s fields.
const TEXTURE_ASPECT: u32 = 0x1c;
const TEXTURE_SIZE_SCALE: u32 = 0x20;
const TEXTURE_MIN_ANGLE: u32 = 0x24;
const TEXTURE_MAX_ANGLE: u32 = 0x28;

/// The vertex vector's tidy (`00b1e970`).
const VERTEX_VECTOR_TIDY: u32 = 0x00b1_e970;
/// `std::string::_Tidy` (`0044a730`): `(0, 0)` makes the string empty, `(1, 0)` destroys it.
const STRING_TIDY: u32 = 0x0044_a730;
/// `CVec3::Distance` (`00b04d40`, result in `ST0`).
const VEC3_DISTANCE: u32 = 0x00b0_4d40;
/// `CIdvRandom`'s constructor and `GetUniform`, and the empty destructor shared by many types.
const RANDOM_CONSTRUCT: u32 = 0x00b3_f100;
const GET_UNIFORM: u32 = 0x00b3_f130;
const TRIVIAL_DESTRUCTOR: u32 = 0x00aa_7830;
/// The constants `EndGuide` reads: the `double` the length and radius are scaled by, the upper
/// bound of the random texture angle and the mirroring factor.
const SCALE_DOUBLE: u32 = 0x0101_1588;
const RANDOM_UPPER_BOUND: u32 = 0x0101_7130;
const MIRROR_FACTOR: u32 = 0x0101_a6b0;

/// `FLD dword`: a float in memory as the x87 value, as the translation's `ld`.
fn ld(e: &Engine, at: u32) -> f64 {
    f64::from(e.mem.f32(at))
}

/// `FSTP dword`: the x87 value stored as a float, as the translation's `st`.
#[allow(clippy::cast_possible_truncation)]
fn st(e: &mut Engine, at: u32, value: f64) {
    e.mem.set_f32(at, value as f32);
}

/// The low word of `FISTP qword` under the truncating rounding control: the integer indefinite
/// `0x8000000000000000` of a NaN or an out-of-range value has a zero low word.
fn truncate_low(value: f64) -> u32 {
    let [a, b, c, d, ..] = fistp_chop64(value).to_le_bytes();
    u32::from_le_bytes([a, b, c, d])
}

/// The low byte of a word.
#[allow(clippy::cast_possible_truncation)]
fn low8(value: u32) -> u8 {
    value as u8
}

// Typed from 00b188d0
/// `CFrondEngine::BeginGuide` (name unconfirmed; the engine map gives it none): appends a new,
/// default-constructed guide to the guide vector (`+8`): builds a temporary `SFrondGuide`
/// (`00b18970`), pushes it (`00b1db40`), then destroys the temporary (its vertex vector is
/// tidied with `00b1e970` and the proxy freed).
pub fn begin_guide(e: &mut Engine, this: Ptr) {
    e.with_stack(0x38, |e, guide| {
        typed_call!(FAMILY, 0x00b1_8970, guide_construct(e, guide));
        typed_call!(
            FAMILY,
            0x00b1_db40,
            frond_b::push_guide(e, Ptr::new(this.addr().wrapping_add(GUIDE_VECTOR)), guide)
        );
        e.call(VERTEX_VECTOR_TIDY, &args![guide]);
        let proxy = e.mem.u32(guide.addr());
        e.call(OPERATOR_DELETE, &args![proxy]);
    });
}

// Typed from 00b18970
/// `SFrondGuide::SFrondGuide` (the engine map gives it no name): constructs the vertex vector
/// (`00b1d8a0`) and zeroes length, radius, map index, offset angle, the two surface areas, the
/// vertex start index and the vertices per guide vertex. Returns `this`.
pub fn guide_construct(e: &mut Engine, this: Ptr) -> Ptr {
    typed_call!(
        FAMILY,
        0x00b1_d8a0,
        frond_g::guide_vector_construct(e, this)
    );
    let base = this.addr();
    e.mem.set_f32(base.wrapping_add(GUIDE_LENGTH), 0.0);
    e.mem.set_f32(base.wrapping_add(GUIDE_RADIUS), 0.0);
    e.mem.set_u8(base.wrapping_add(GUIDE_MAP_INDEX), 0);
    e.mem.set_f32(base.wrapping_add(GUIDE_OFFSET_ANGLE), 0.0);
    e.mem.set_f32(base.wrapping_add(GUIDE_SURFACE_AREA), 0.0);
    e.mem
        .set_f32(base.wrapping_add(GUIDE_FUZZY_SURFACE_AREA), 0.0);
    e.mem.set_u32(base.wrapping_add(GUIDE_VERTEX_START), 0);
    e.mem
        .set_u32(base.wrapping_add(GUIDE_VERTICES_PER_VERTEX), 0);
    this
}

// Typed from 00b189f0
/// `SFrondGuide`'s destructor (the engine map gives it no name): tidies the vertex vector
/// (`00b1e970`) and frees its proxy.
pub fn guide_destruct(e: &mut Engine, this: Ptr) {
    e.call(VERTEX_VECTOR_TIDY, &args![this]);
    let proxy = e.mem.u32(this.addr());
    e.call(OPERATOR_DELETE, &args![proxy]);
}

// Typed from 00b18a60
/// `CFrondEngine::AddPoint` (name unconfirmed; the engine map gives it none): appends a vertex
/// to the last guide of the guide vector (`+8`): builds an `SFrondVertex` on the stack from the
/// position (three words), the nine matrix words, the cross-section weight (copied through the
/// x87 stack) and the wind group, and pushes it onto the vertex vector of the last guide
/// (`00b1d980`); an empty guide vector takes the invalid-parameter path.
#[allow(clippy::too_many_arguments)]
pub fn add_point(
    e: &mut Engine,
    this: Ptr,
    x: u32,
    y: u32,
    z: u32,
    m0: u32,
    m1: u32,
    m2: u32,
    m3: u32,
    m4: u32,
    m5: u32,
    m6: u32,
    m7: u32,
    m8: u32,
    weight: f32,
    wind_group: u32,
) {
    e.with_stack(0x38, |e, vertex| {
        typed_call!(FAMILY, 0x00b1_8b20, vertex_construct(e, vertex));
        let v = vertex.addr();
        e.mem.set_u32(v, x);
        e.mem.set_u32(v.wrapping_add(4), y);
        e.mem.set_u32(v.wrapping_add(8), z);
        for (i, word) in (0u32..).zip([m0, m1, m2, m3, m4, m5, m6, m7, m8]) {
            e.mem
                .set_u32(v.wrapping_add(0x0c).wrapping_add(4 * i), word);
        }
        e.mem.set_u32(
            v.wrapping_add(VERTEX_CROSS_SECTION_WEIGHT),
            x87_quiet_bits(weight.to_bits()),
        );
        e.mem.set_u32(v.wrapping_add(VERTEX_WIND_GROUP), wind_group);
        let guides = this.addr().wrapping_add(GUIDE_VECTOR);
        let last = vector_len(e, guides, 0x38).wrapping_sub(1);
        let guide = vector_at(e, guides, last, 0x38);
        typed_call!(
            FAMILY,
            0x00b1_d980,
            frond_b::push_vertex(e, Ptr::new(guide), vertex)
        );
    });
}

// Typed from 00b18b20
/// `SFrondVertex::SFrondVertex` (the engine map gives it no name): zeroes the position, builds
/// the identity transform (`00b12af0`), zeroes the cross-section weight and the wind group.
/// Returns `this`.
pub fn vertex_construct(e: &mut Engine, this: Ptr) -> Ptr {
    let base = this.addr();
    for offset in [8, 4, 0] {
        e.mem.set_f32(base.wrapping_add(offset), 0.0);
    }
    typed_call!(
        FAMILY,
        0x00b1_2af0,
        super::branch::identity(e, Ptr::new(base.wrapping_add(VERTEX_TRANSFORM)))
    );
    e.mem
        .set_f32(base.wrapping_add(VERTEX_CROSS_SECTION_WEIGHT), 0.0);
    e.mem.set_u32(base.wrapping_add(VERTEX_WIND_GROUP), 0);
    this
}

// Typed from 00b18b70
/// `CFrondEngine::EndGuide` (Xbox PDB): finishes the last guide of the guide vector. Its
/// length (`+0x18`) is the sum of the distances between consecutive vertices (`Distance`,
/// `00b04d40`). Without frond textures the guide vector's element at the loop's final index (the
/// exe indexes the guide vector, not the guide's vertices, with it) has its map index (`+0x20`)
/// cleared, the radius (`+0x1C`) is half the length and the offset angle (`+0x24`) is zero. With
/// textures a random texture is chosen (`GetUniform(0, 100000.0)` truncated, modulo the texture
/// count, stored as the map index), the radius is half the length times the texture's aspect
/// ratio and size scale, and the offset angle is a random value between the texture's two angle
/// offsets, mirrored for odd guide counts. The surface area (`+0x28`) is the length times
/// `area_scale`.
pub fn end_guide(e: &mut Engine, this: Ptr, area_scale: f32) {
    let base = this.addr();
    let guides = base.wrapping_add(GUIDE_VECTOR);
    let last_index = vector_len(e, guides, 0x38).wrapping_sub(1);
    let guide = vector_at(e, guides, last_index, 0x38);
    let mut i = 0u32;
    while i < vector_len(e, guide, 0x38).wrapping_sub(1) {
        let next = vector_at(e, guide, i.wrapping_add(1), 0x38);
        let current = vector_at(e, guide, i, 0x38);
        let distance = e.call(VEC3_DISTANCE, &args![current, next]).f64();
        let length = ld(e, guide.wrapping_add(GUIDE_LENGTH));
        st(e, guide.wrapping_add(GUIDE_LENGTH), distance + length);
        i += 1;
    }
    e.with_stack(4, |e, random| {
        e.call(RANDOM_CONSTRUCT, &args![random]);
        let textures = base.wrapping_add(TEXTURE_VECTOR);
        if vector_len(e, textures, 0x2c) == 0 {
            let element = vector_at(e, guides, i, 0x38);
            e.mem.set_u8(element.wrapping_add(GUIDE_MAP_INDEX), 0);
            let radius = ld(e, guide.wrapping_add(GUIDE_LENGTH)) * e.global::<f64>(SCALE_DOUBLE);
            st(e, guide.wrapping_add(GUIDE_RADIUS), radius);
            e.mem.set_f32(guide.wrapping_add(GUIDE_OFFSET_ANGLE), 0.0);
        } else {
            let texture_count = vector_len(e, textures, 0x2c);
            let high = x87_quiet_bits(e.global::<u32>(RANDOM_UPPER_BOUND));
            let draw = e.call(GET_UNIFORM, &args![random, 0u32, high]).f64();
            let choice = truncate_low(draw) % texture_count;
            e.mem
                .set_u8(guide.wrapping_add(GUIDE_MAP_INDEX), low8(choice));
            let index = u32::from(e.mem.u8(guide.wrapping_add(GUIDE_MAP_INDEX)));
            let texture = vector_at(e, textures, index, 0x2c);
            let radius = ld(e, guide.wrapping_add(GUIDE_LENGTH))
                * ld(e, texture.wrapping_add(TEXTURE_ASPECT))
                * e.global::<f64>(SCALE_DOUBLE);
            st(e, guide.wrapping_add(GUIDE_RADIUS), radius);
            let index = u32::from(e.mem.u8(guide.wrapping_add(GUIDE_MAP_INDEX)));
            let texture = vector_at(e, textures, index, 0x2c);
            let radius = ld(e, guide.wrapping_add(GUIDE_RADIUS))
                * ld(e, texture.wrapping_add(TEXTURE_SIZE_SCALE));
            st(e, guide.wrapping_add(GUIDE_RADIUS), radius);
            let index = u32::from(e.mem.u8(guide.wrapping_add(GUIDE_MAP_INDEX)));
            let high_texture = vector_at(e, textures, index, 0x2c);
            let index = u32::from(e.mem.u8(guide.wrapping_add(GUIDE_MAP_INDEX)));
            let low_texture = vector_at(e, textures, index, 0x2c);
            let low = x87_quiet_bits(e.mem.u32(low_texture.wrapping_add(TEXTURE_MIN_ANGLE)));
            let high = x87_quiet_bits(e.mem.u32(high_texture.wrapping_add(TEXTURE_MAX_ANGLE)));
            let angle = e.call(GET_UNIFORM, &args![random, low, high]).f64();
            st(e, guide.wrapping_add(GUIDE_OFFSET_ANGLE), angle);
            if vector_len(e, guides, 0x38) % 2 == 1 {
                let mirrored =
                    ld(e, guide.wrapping_add(GUIDE_OFFSET_ANGLE)) * e.global::<f64>(MIRROR_FACTOR);
                st(e, guide.wrapping_add(GUIDE_OFFSET_ANGLE), mirrored);
            }
        }
        let area = ld(e, guide.wrapping_add(GUIDE_LENGTH)) * f64::from(area_scale);
        st(e, guide.wrapping_add(GUIDE_SURFACE_AREA), area);
        e.call(TRIVIAL_DESTRUCTOR, &args![random]);
    });
}

// Typed from 00b1d100
/// `SFrondTexture::SFrondTexture` (the engine map gives it no name): makes the file-name string
/// empty (`_Tidy(false, 0)`, `0044a730`); the other fields are left as they are. Returns `this`.
pub fn texture_construct(e: &mut Engine, this: Ptr) -> Ptr {
    e.call(STRING_TIDY, &args![this, 0u32, 0u32]);
    this
}
