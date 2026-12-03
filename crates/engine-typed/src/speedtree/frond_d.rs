//! The frond engine's constructor and destructor, its file parser, `IdvFormatString`, the profile
//! setter and the two orchestration functions, `Compute` and `BuildGuideLods` (the Xbox PDB source
//! unit `SpeedTree/frondengine`), native, fourth group.
//!
//! The family runs on both thread kinds. `BuildGuideLods` and the guide reduction of `Compute` do
//! x87 work: a float is loaded as the x87 loads it, each step is done in `f64` and stored back as a
//! float exactly where the translation stores one, so both control words give the same results as
//! the translation. A float becomes an integer through the x87's truncating `FISTP` helpers, never
//! an `as` cast.

use super::branch::{self, copy_float, vector_at, vector_len};
use super::{
    frond_a, frond_b, frond_c, frond_e, frond_f, frond_g, frond_h, idvspline, idvspline_vector,
    indexedgeometry, speedtreert_a, speedtreert_k, FAMILY,
};
use engine_core::abi::Ret;
use engine_core::ptr::Ptr;
use engine_core::x87::{x87_load32, x87_quiet, x87_quiet_bits};
use engine_core::{args, typed_call, Engine};

/// `CFrondEngine` (0x84 bytes) fields.
const GEOMETRY: u32 = 0x00;
const LIGHTING_ENGINE: u32 = 0x04;
const GUIDE_VECTOR: u32 = 0x08;
const GUIDE_LOD_VECTOR: u32 = 0x20;
const FROND_TYPE: u32 = 0x38;
const NUM_BLADES: u32 = 0x3c;
const PROFILE: u32 = 0x40;
const PROFILE_SEGMENTS: u32 = 0x44;
const LEVEL: u32 = 0x48;
const ENABLED: u32 = 0x4c;
const TEXTURE_VECTOR: u32 = 0x50;
const LOD_LEVELS: u32 = 0x68;
const MAX_SURFACE_PERCENT: u32 = 0x6c;
const MIN_SURFACE_PERCENT: u32 = 0x70;
const REDUCTION_FUZZINESS: u32 = 0x74;
const LARGE_RETENTION: u32 = 0x78;
const MIN_LENGTH_SEGMENTS: u32 = 0x7c;
const MIN_CROSS_SEGMENTS: u32 = 0x80;

/// `SFrondGuide` fields.
const GUIDE_SURFACE_AREA: u32 = 0x28;
const GUIDE_FUZZY_SURFACE_AREA: u32 = 0x2c;
const GUIDE_VERTEX_START: u32 = 0x30;
const GUIDE_VERTICES_PER_VERTEX: u32 = 0x34;

/// `SFrondTexture` fields.
const TEXTURE_ASPECT: u32 = 0x1c;
const TEXTURE_SIZE_SCALE: u32 = 0x20;
const TEXTURE_MIN_ANGLE: u32 = 0x24;
const TEXTURE_MAX_ANGLE: u32 = 0x28;

/// The guide vector's tidy (`00b1ec70`) and the proxy release of a vector (`00b39460`).
const GUIDE_VECTOR_TIDY: u32 = 0x00b1_ec70;

/// The `std::string` helpers: `_Tidy(built, new size)` (`0044a730`), the constructor from a
/// `char *` (`0044a4c0`), the copy constructor (`0044a500`) and `assign(source, offset, count)`
/// (`0044a580`); `[010173f0]` is the `npos` the assignments pass as their count.
const STRING_TIDY: u32 = 0x0044_a730;
const STRING_FROM_CHARS: u32 = 0x0044_a4c0;
const STRING_COPY: u32 = 0x0044_a500;
const STRING_ASSIGN: u32 = 0x0044_a580;
const STRING_NPOS: u32 = 0x0101_73f0;

/// `CTreeFileAccess::ParseInt`, `ParseFloat` and `ParseString`.
const PARSE_INT: u32 = 0x00b3_ed80;
const PARSE_FLOAT: u32 = 0x00b3_ed20;
const PARSE_STRING: u32 = 0x00b3_ee40;

/// `vsprintf` (`00ec6cc4`).
const VSPRINTF: u32 = 0x00ec_6cc4;

/// The exception object constructor (`00b09480`: this, message string, flag), the base exception
/// constructor (`00ec78e0`) and `_CxxThrowException` (`00ec7894`; it does not return).
const EXCEPTION_CONSTRUCT: u32 = 0x00b0_9480;
const BASE_EXCEPTION_CONSTRUCT: u32 = 0x00ec_78e0;
const THROW: u32 = 0x00ec_7894;

/// The throw information of the file's `throw` statements (`01170384`) and of the "frond
/// vertices exceed" exception (`0117105c`), and that exception's vtable (`010a307c`).
const THROW_INFO: u32 = 0x0117_0384;
const OVERFLOW_THROW_INFO: u32 = 0x0117_105c;
const OVERFLOW_EXCEPTION_VTABLE: u32 = 0x010a_307c;

/// The vector-of-vectors constructor (`00b31270`) and `operator new`.
const VECTOR_VECTOR_CONSTRUCT: u32 = 0x00b3_1270;
const OPERATOR_NEW: u32 = 0x0040_1000;

/// The spline's evaluate (`00b37ad0`) is not reached here; the constants this file reads:
/// the default profile's text (`010a54f0`), the messages (`010a558c`, `010a55ac`, `010a55f8`),
/// the default large-retention percent (`010181bc`), the `0.5` (`01016248`), the mirroring
/// factor (`0101a6b0`), the upper bound of a random draw (`01017130`), the minimum normal length
/// (`010a54ec`), the `double` the length and radius are scaled by (`01011588`) and the `0.0`
/// double (`01012060`).
const DEFAULT_PROFILE_TEXT: u32 = 0x010a_54f0;
const MALFORMED_FROND_MESSAGE: u32 = 0x010a_558c;
const MALFORMED_TEXTURE_MESSAGE: u32 = 0x010a_55ac;
const DEFAULT_REACHED_MESSAGE: u32 = 0x010a_55f8;
const VERTICES_EXCEED_MESSAGE: u32 = 0x010a_55dc;
const LARGE_RETENTION_DEFAULT: u32 = 0x0101_81bc;
const HALF_FLOAT: u32 = 0x0101_6248;
const ZERO_DOUBLE: u32 = 0x0101_2060;

/// `CIdvRandom`'s constructor and `GetUniform`, and the empty destructor shared by many types.
const RANDOM_CONSTRUCT: u32 = 0x00b3_f100;
const GET_UNIFORM: u32 = 0x00b3_f130;
const TRIVIAL_DESTRUCTOR: u32 = 0x00aa_7830;

/// The checked-iterator helpers of the guide vectors: advance an iterator by a count
/// (`00b23460`) and the sort of a range (`00b23cd0`).
const ITERATOR_ADVANCE: u32 = 0x00b2_3460;
const GUIDE_SORT: u32 = 0x00b2_3cd0;

/// `FLD dword`: a float in memory as the x87 value.
#[inline]
fn ld(e: &Engine, at: u32) -> f64 {
    x87_load32(e.mem.u32(at))
}

/// The low 16 bits of a word (the exe stores a `WORD`).
#[inline]
#[allow(clippy::cast_possible_truncation)]
fn low16(value: u32) -> u16 {
    value as u16
}

/// Reads the iterator (proxy at `+0`, position at `+4`) at `iterator`.
fn iterator_words(e: &Engine, iterator: u32) -> (u32, u32) {
    (e.mem.u32(iterator), e.mem.u32(iterator.wrapping_add(4)))
}

/// `std::sort` of a whole guide vector (0x38-byte elements): the iterators at the last and at the
/// first element (`00b42980`), their distance (`00b1ff00`) and the sort itself (`00b23cd0`).
fn sort_guides(e: &mut Engine, vector: u32) {
    e.with_stack(0x10, |e, iterators| {
        let last_iterator = iterators.addr();
        let first_iterator = iterators.addr().wrapping_add(8);
        let last = e.mem.u32(vector.wrapping_add(0x10));
        typed_call!(
            FAMILY,
            0x00b4_2980,
            frond_g::const_iterator(e, Ptr::new(last_iterator), last, Ptr::new(vector))
        );
        let first = e.mem.u32(vector.wrapping_add(0x0c));
        typed_call!(
            FAMILY,
            0x00b4_2980,
            frond_g::const_iterator(e, Ptr::new(first_iterator), first, Ptr::new(vector))
        );
        let count = typed_call!(
            FAMILY,
            0x00b1_ff00,
            frond_h::iterator_difference(e, Ptr::new(last_iterator), Ptr::new(first_iterator))
        );
        let (_, last_position) = iterator_words(e, last_iterator);
        let (_, first_position) = iterator_words(e, first_iterator);
        e.call(
            GUIDE_SORT,
            &args![first_position, last_position, count, 0u32],
        );
    });
}

/// Formats `format` with `value` into a string (`IdvFormatString`) and builds the exception
/// object from it (`00b09480`), then throws it (`00ec7894`); the throw does not return in the exe.
fn throw_formatted(e: &mut Engine, format: u32, value: u32) {
    // The message string at +0, the 0x28-byte exception 00b09480 builds (std::exception and
    // its string at +0xc) at +0x20, so the frame runs to +0x48.
    e.with_stack(0x48, |e, frame| {
        let message = frame;
        let object: Ptr = Ptr::new(frame.addr().wrapping_add(0x20));
        let text = e.call(0x00b1_8860, &args![message, format, value]).u32();
        e.call(EXCEPTION_CONSTRUCT, &args![object, text, 0u32]);
        e.call(THROW, &args![object, THROW_INFO]);
    });
}

/// Throws the "default reached in CFrondEngine::Compute()" exception: the message string is
/// built from its text (`0044a4c0`), the exception object from it (`00b09480`) and thrown; the
/// throw does not return in the exe.
fn throw_default_reached(e: &mut Engine) {
    e.with_stack(0x48, |e, frame| {
        let message = frame;
        let object: Ptr = Ptr::new(frame.addr().wrapping_add(0x20));
        e.call(STRING_FROM_CHARS, &args![message, DEFAULT_REACHED_MESSAGE]);
        e.call(EXCEPTION_CONSTRUCT, &args![object, message, 0u32]);
        e.call(THROW, &args![object, THROW_INFO]);
    });
}

// Typed from 00b17fd0
/// `CFrondEngine::CFrondEngine` (Xbox PDB): clears the geometry and lighting-engine pointers,
/// constructs the guide, guide-lod and texture vectors, and sets the defaults: frond type 1,
/// 2 blades, 4 profile segments, level 1, disabled, 4 LOD levels, a maximum surface-area percent
/// of 1, minimum percent and fuzziness 0, a large-retention percent copied from `010181bc`,
/// 2 minimum length segments and 1 minimum cross-section segment. The profile is a new 0x84-byte
/// spline constructed from the string at `010a54f0` (none when the allocation fails). Returns
/// `this`.
pub fn frond_engine_construct(e: &mut Engine, this: Ptr) -> Ptr {
    let base = this.addr();
    e.mem.set_u32(base.wrapping_add(GEOMETRY), 0);
    e.mem.set_u32(base.wrapping_add(LIGHTING_ENGINE), 0);
    typed_call!(
        FAMILY,
        0x00b1_d8a0,
        frond_g::guide_vector_construct(e, Ptr::new(base.wrapping_add(GUIDE_VECTOR)))
    );
    e.call(
        VECTOR_VECTOR_CONSTRUCT,
        &args![base.wrapping_add(GUIDE_LOD_VECTOR)],
    );
    e.mem.set_u32(base.wrapping_add(FROND_TYPE), 1);
    e.mem.set_u32(base.wrapping_add(NUM_BLADES), 2);
    e.mem.set_u32(base.wrapping_add(PROFILE_SEGMENTS), 4);
    e.mem.set_u32(base.wrapping_add(LEVEL), 1);
    e.mem.set_u8(base.wrapping_add(ENABLED), 0);
    typed_call!(
        FAMILY,
        0x00b1_e090,
        frond_g::texture_vector_construct(e, Ptr::new(base.wrapping_add(TEXTURE_VECTOR)))
    );
    e.mem.set_u32(base.wrapping_add(LOD_LEVELS), 4);
    e.mem.set_f32(base.wrapping_add(MAX_SURFACE_PERCENT), 1.0);
    e.mem.set_f32(base.wrapping_add(MIN_SURFACE_PERCENT), 0.0);
    e.mem.set_f32(base.wrapping_add(REDUCTION_FUZZINESS), 0.0);
    copy_float(
        e,
        base.wrapping_add(LARGE_RETENTION),
        LARGE_RETENTION_DEFAULT,
    );
    e.mem.set_u32(base.wrapping_add(MIN_LENGTH_SEGMENTS), 2);
    e.mem.set_u32(base.wrapping_add(MIN_CROSS_SEGMENTS), 1);
    let memory = e.call(OPERATOR_NEW, &args![0x84u32]).u32();
    e.with_stack(0x1c, |e, text| {
        let spline = if memory != 0 {
            let text = e
                .call(STRING_FROM_CHARS, &args![text, DEFAULT_PROFILE_TEXT])
                .u32();
            typed_call!(
                FAMILY,
                0x00b3_7660,
                idvspline::construct(e, Ptr::new(memory), Ptr::new(text))
            )
            .addr()
        } else {
            0
        };
        e.mem.set_u32(base.wrapping_add(PROFILE), spline);
        if memory != 0 {
            e.call(STRING_TIDY, &args![text, 1u32, 0u32]);
        }
    });
    this
}

// Typed from 00b181b0
/// The destructor of the frond engine (the engine map gives it no name): destroys the profile
/// spline (`00b37880`, then `operator delete`; the delete flag is the constant 1) and clears the
/// pointer, then tidies and frees the proxies of the texture vector (`00b1f9e0`), the guide-lod
/// vector (`00b1f650`) and the guide vector (`00b1ec70`).
pub fn frond_engine_destruct(e: &mut Engine, this: Ptr) {
    let base = this.addr();
    let spline = e.mem.u32(base.wrapping_add(PROFILE));
    if spline != 0 {
        typed_call!(
            FAMILY,
            0x00b3_7880,
            idvspline::destruct(e, Ptr::new(spline))
        );
        // `MOV EAX,1; AND EAX,1; JZ`: the delete flag is always set.
        e.call(branch::OPERATOR_DELETE, &args![spline]);
    }
    e.mem.set_u32(base.wrapping_add(PROFILE), 0);
    typed_call!(
        FAMILY,
        0x00b1_f9e0,
        frond_h::tidy_textures(e, Ptr::new(base.wrapping_add(TEXTURE_VECTOR)))
    );
    let proxy = e.mem.u32(base.wrapping_add(TEXTURE_VECTOR));
    e.call(branch::OPERATOR_DELETE, &args![proxy]);
    typed_call!(
        FAMILY,
        0x00b1_f650,
        frond_h::tidy_guide_lod(e, Ptr::new(base.wrapping_add(GUIDE_LOD_VECTOR)))
    );
    let proxy = e.mem.u32(base.wrapping_add(GUIDE_LOD_VECTOR));
    e.call(branch::OPERATOR_DELETE, &args![proxy]);
    e.call(GUIDE_VECTOR_TIDY, &args![base.wrapping_add(GUIDE_VECTOR)]);
    let proxy = e.mem.u32(base.wrapping_add(GUIDE_VECTOR));
    e.call(branch::OPERATOR_DELETE, &args![proxy]);
}

// Typed from 00b18340
/// `CFrondEngine::Parse` (Xbox PDB): reads tokens from the tree file until `0x32C9` and stores
/// each setting: `0x32CA` level, `0x32CB` frond type, `0x32CC` number of blades, `0x32CD` the
/// profile spline (`ParseBranchParameter`, then `SetProfile`), `0x32CE` profile segments,
/// `0x32CF` the enabled flag, `0x32D0` the texture list, `0x32D1` number of LOD levels,
/// `0x32D2`..`0x32D5` the four surface-area floats, `0x36B7` and `0x36B8` the minimum length and
/// cross-section segments. An unknown token throws a formatted exception.
pub fn parse(e: &mut Engine, this: Ptr, file: Ptr) {
    let mut token = e.call(PARSE_INT, &args![file]).i32();
    loop {
        match token {
            0x32ca => {
                let value = e.call(PARSE_INT, &args![file]).u32();
                e.mem.set_u32(this.addr().wrapping_add(LEVEL), value);
            }
            0x32cb => {
                let value = e.call(PARSE_INT, &args![file]).u32();
                e.mem.set_u32(this.addr().wrapping_add(FROND_TYPE), value);
            }
            0x32cc => {
                let value = e.call(PARSE_INT, &args![file]).u32();
                e.mem.set_u32(this.addr().wrapping_add(NUM_BLADES), value);
            }
            0x32cd => {
                let spline =
                    typed_call!(FAMILY, 0x00b1_3970, branch::parse_branch_parameter(e, file));
                typed_call!(FAMILY, 0x00b1_8f60, set_profile(e, this, spline));
            }
            0x32ce => {
                let value = e.call(PARSE_INT, &args![file]).u32();
                e.mem
                    .set_u32(this.addr().wrapping_add(PROFILE_SEGMENTS), value);
            }
            0x32cf => {
                let value = typed_call!(FAMILY, 0x00b0_6180, speedtreert_a::parse_bool(e, file));
                e.mem
                    .set_u8(this.addr().wrapping_add(ENABLED), u8::from(value));
            }
            0x32d0 => {
                if !parse_textures(e, this, file) {
                    return;
                }
            }
            0x32d1 => {
                let value = e.call(PARSE_INT, &args![file]).u32();
                e.mem.set_u32(this.addr().wrapping_add(LOD_LEVELS), value);
            }
            0x32d2 => {
                let value = e.call(PARSE_FLOAT, &args![file]).f32();
                e.mem
                    .set_f32(this.addr().wrapping_add(MAX_SURFACE_PERCENT), value);
            }
            0x32d3 => {
                let value = e.call(PARSE_FLOAT, &args![file]).f32();
                e.mem
                    .set_f32(this.addr().wrapping_add(MIN_SURFACE_PERCENT), value);
            }
            0x32d4 => {
                let value = e.call(PARSE_FLOAT, &args![file]).f32();
                e.mem
                    .set_f32(this.addr().wrapping_add(REDUCTION_FUZZINESS), value);
            }
            0x32d5 => {
                let value = e.call(PARSE_FLOAT, &args![file]).f32();
                e.mem
                    .set_f32(this.addr().wrapping_add(LARGE_RETENTION), value);
            }
            0x36b7 => {
                let value = e.call(PARSE_INT, &args![file]).u32();
                e.mem
                    .set_u32(this.addr().wrapping_add(MIN_LENGTH_SEGMENTS), value);
            }
            0x36b8 => {
                let value = e.call(PARSE_INT, &args![file]).u32();
                e.mem
                    .set_u32(this.addr().wrapping_add(MIN_CROSS_SEGMENTS), value);
            }
            _ => {
                throw_formatted(e, MALFORMED_FROND_MESSAGE, token as u32);
                return;
            }
        }
        token = e.call(PARSE_INT, &args![file]).i32();
        if token == 0x32c9 {
            return;
        }
    }
}

/// The texture list of `Parse` (token `0x32D0`): clears the texture vector, reads the count and
/// for each texture a run of tokens up to `0x36B1`, then appends it. Returns false when a
/// malformed token threw (the exe does not come back from that).
fn parse_textures(e: &mut Engine, this: Ptr, file: Ptr) -> bool {
    let textures = Ptr::<()>::new(this.addr().wrapping_add(TEXTURE_VECTOR));
    typed_call!(
        FAMILY,
        0x00b1_e2f0,
        frond_a::clear_texture_vector(e, textures)
    );
    let count = e.call(PARSE_INT, &args![file]).i32();
    e.with_stack(0xa0, |e, frame| {
        let parsed = frame.addr();
        let copy = frame.addr().wrapping_add(0x20);
        let no_path = frame.addr().wrapping_add(0x40);
        let texture = frame.addr().wrapping_add(0x60);
        let mut index = 0i32;
        while index < count {
            typed_call!(
                FAMILY,
                0x00b1_d100,
                frond_e::texture_construct(e, Ptr::new(texture))
            );
            copy_float(e, texture.wrapping_add(TEXTURE_ASPECT), HALF_FLOAT);
            e.mem.set_f32(texture.wrapping_add(TEXTURE_SIZE_SCALE), 1.0);
            e.mem.set_f32(texture.wrapping_add(TEXTURE_MIN_ANGLE), 0.0);
            e.mem.set_f32(texture.wrapping_add(TEXTURE_MAX_ANGLE), 0.0);
            // The first token read is dropped, the second one decides.
            e.call(PARSE_INT, &args![file]);
            let mut token = e.call(PARSE_INT, &args![file]).i32();
            loop {
                match token {
                    0x36b2 => {
                        e.call(PARSE_STRING, &args![file, parsed]);
                        e.call(STRING_TIDY, &args![copy, 0u32, 0u32]);
                        let npos: u32 = e.global(STRING_NPOS);
                        e.call(STRING_ASSIGN, &args![copy, parsed, 0u32, npos]);
                        e.call(STRING_TIDY, &args![parsed, 1u32, 0u32]);
                        let npos: u32 = e.global(STRING_NPOS);
                        e.call(STRING_ASSIGN, &args![texture, copy, 0u32, npos]);
                        e.call(STRING_TIDY, &args![copy, 1u32, 0u32]);
                        let stripped = typed_call!(
                            FAMILY,
                            0x00b0_9f90,
                            speedtreert_k::filename_no_path(
                                e,
                                Ptr::new(texture),
                                Ptr::new(no_path)
                            )
                        )
                        .addr();
                        let npos: u32 = e.global(STRING_NPOS);
                        e.call(STRING_ASSIGN, &args![texture, stripped, 0u32, npos]);
                        e.call(STRING_TIDY, &args![no_path, 1u32, 0u32]);
                    }
                    0x36b3..=0x36b6 => {
                        let value = e.call(PARSE_FLOAT, &args![file]).f32();
                        e.mem.set_f32(
                            texture.wrapping_add(TEXTURE_ASPECT).wrapping_add(
                                4u32.wrapping_mul((token as u32).wrapping_sub(0x36b3)),
                            ),
                            value,
                        );
                    }
                    _ => {
                        throw_formatted(e, MALFORMED_TEXTURE_MESSAGE, token as u32);
                        return false;
                    }
                }
                token = e.call(PARSE_INT, &args![file]).i32();
                if token == 0x36b1 {
                    break;
                }
            }
            typed_call!(
                FAMILY,
                0x00b1_e1e0,
                frond_c::push_texture(e, textures, Ptr::new(texture))
            );
            e.call(STRING_TIDY, &args![texture, 1u32, 0u32]);
            index += 1;
        }
        true
    })
}

/// `IdvFormatString` (engine map; `cdecl`, variable arguments): formats `format` into a
/// 0x400-byte stack buffer with `vsprintf` and constructs the string `out` from the buffer
/// (`0044a4c0`). Returns `out`.
pub fn idv_format_string(e: &mut Engine, out: Ptr, format: Ptr, arguments: &[u32]) -> Ptr {
    let argument_words = u32::try_from(arguments.len().max(1)).unwrap_or(u32::MAX);
    e.with_stack(0x400 + 4 * argument_words, |e, frame| {
        let buffer = frame.addr();
        let list = frame.addr().wrapping_add(0x400);
        for (i, word) in arguments.iter().enumerate() {
            let offset = u32::try_from(i).unwrap_or(u32::MAX).wrapping_mul(4);
            e.mem.set_u32(list.wrapping_add(offset), *word);
        }
        e.call(VSPRINTF, &args![buffer, format, list]);
        e.call(STRING_FROM_CHARS, &args![out, buffer]);
    });
    out
}

// Typed from 00b18860
/// The registered form of `IdvFormatString`: two fixed words (the string to build and the
/// format), then however many arguments the caller pushed.
pub fn idv_format_string_entry(e: &mut Engine, words: &[u32]) -> Ret {
    assert!(
        words.len() >= 2,
        "IdvFormatString needs 2 argument words, got {}",
        words.len()
    );
    let out = idv_format_string(e, Ptr::new(words[0]), Ptr::new(words[1]), &words[2..]);
    Ret {
        eax: out.addr(),
        ..Ret::default()
    }
}

// Typed from 00b18f60
/// `CFrondEngine::SetProfile` (Xbox PDB): when `spline` is not the current profile, destroys the
/// current one (`00b37880`, then `operator delete`; the delete flag is the constant 1) and
/// stores the new one.
pub fn set_profile(e: &mut Engine, this: Ptr, spline: Ptr) {
    let base = this.addr();
    let current = e.mem.u32(base.wrapping_add(PROFILE));
    if current != spline.addr() {
        let old = e.mem.u32(base.wrapping_add(PROFILE));
        if old != 0 {
            typed_call!(FAMILY, 0x00b3_7880, idvspline::destruct(e, Ptr::new(old)));
            // `MOV EDX,1; AND EDX,1; JZ`: the delete flag is always set.
            e.call(branch::OPERATOR_DELETE, &args![old]);
        }
        e.mem.set_u32(base.wrapping_add(PROFILE), spline.addr());
    }
}

// Typed from 00b18fd0
/// `CFrondEngine::Compute` (Xbox PDB): stores the geometry and the lighting engine, builds the
/// guide lods (`BuildGuideLods`), then counts the vertices the geometry will receive and throws
/// when the type is unknown or the count exceeds 0xFFFF. It sets the geometry's lod count and
/// writes every guide of every lod (`00b19ad0`/`00b1aed0` for blades,
/// `00b1b000`/`00b1b960` for cross sections).
pub fn compute(e: &mut Engine, this: Ptr, geometry: Ptr, lighting: Ptr) {
    let base = this.addr();
    let lods = base.wrapping_add(GUIDE_LOD_VECTOR);
    e.mem.set_u32(base.wrapping_add(GEOMETRY), geometry.addr());
    e.mem
        .set_u32(base.wrapping_add(LIGHTING_ENGINE), lighting.addr());
    let mut total = 0i32;
    typed_call!(FAMILY, 0x00b1_c850, build_guide_lods(e, this));
    let mut guide_index = 0u32;
    loop {
        let first_lod = vector_at(e, lods, 0, 0x18);
        if guide_index >= vector_len(e, first_lod, 0x38) {
            break;
        }
        match e.mem.u32(base.wrapping_add(FROND_TYPE)) {
            0 => {
                let lod = vector_at(e, lods, 0, 0x18);
                let guide = vector_at(e, lod, guide_index, 0x38);
                let vertices = (vector_len(e, guide, 0x38) << 1) as i32;
                let blades = e.mem.u32(base.wrapping_add(NUM_BLADES)) as i32;
                total = vertices.wrapping_mul(blades).wrapping_add(total);
            }
            1 => {
                let lod = vector_at(e, lods, 0, 0x18);
                let guide = vector_at(e, lod, guide_index, 0x38);
                let segments = e.mem.u32(base.wrapping_add(PROFILE_SEGMENTS)) as i32;
                let per_vertex = segments.wrapping_add(segments).wrapping_sub(1);
                let vertices = vector_len(e, guide, 0x38) as i32;
                total = vertices.wrapping_mul(per_vertex).wrapping_add(total);
            }
            _ => {
                throw_default_reached(e);
                return;
            }
        }
        guide_index += 1;
    }
    if total > 0xFFFF {
        e.with_stack(0x60, |e, frame| {
            let text = e
                .call(
                    0x00b1_8860,
                    &args![frame, VERTICES_EXCEED_MESSAGE, 0xFFFFu32],
                )
                .u32();
            let exception = frame.addr().wrapping_add(0x20);
            e.call(BASE_EXCEPTION_CONSTRUCT, &args![exception]);
            e.mem.set_u32(exception, OVERFLOW_EXCEPTION_VTABLE);
            e.call(STRING_COPY, &args![exception.wrapping_add(0x0c), text]);
            e.call(THROW, &args![exception, OVERFLOW_THROW_INFO]);
        });
        return;
    }
    let lod_levels = e.mem.u32(base.wrapping_add(LOD_LEVELS)) & 0xFFFF;
    typed_call!(
        FAMILY,
        0x00b2_fb30,
        indexedgeometry::set_num_lod_levels(e, geometry, low16(lod_levels))
    );
    match e.mem.u32(base.wrapping_add(FROND_TYPE)) {
        0 => {
            let mut guide_index = 0u32;
            loop {
                let first_lod = vector_at(e, lods, 0, 0x18);
                if guide_index >= vector_len(e, first_lod, 0x38) {
                    break;
                }
                let lod = vector_at(e, lods, 0, 0x18);
                let guide = vector_at(e, lod, guide_index, 0x38);
                typed_call!(
                    FAMILY,
                    0x00b1_9ad0,
                    frond_f::blade_geometry(e, this, Ptr::new(guide))
                );
                guide_index += 1;
            }
            let mut level = 0u16;
            while u32::from(level) < vector_len(e, lods, 0x18) {
                let current = Ptr::new(e.mem.u32(base.wrapping_add(GEOMETRY)));
                typed_call!(
                    FAMILY,
                    0x00b3_06d0,
                    indexedgeometry::reset_strip_counter(e, current, level)
                );
                let mut guide_index = 0u32;
                loop {
                    let lod = vector_at(e, lods, u32::from(level), 0x18);
                    if guide_index >= vector_len(e, lod, 0x38) {
                        break;
                    }
                    let lod = vector_at(e, lods, u32::from(level), 0x18);
                    let guide = vector_at(e, lod, guide_index, 0x38);
                    let first_lod = vector_at(e, lods, 0, 0x18);
                    let first_guide = vector_at(e, first_lod, guide_index, 0x38);
                    let start = e.mem.u32(first_guide.wrapping_add(GUIDE_VERTEX_START));
                    typed_call!(
                        FAMILY,
                        0x00b1_aed0,
                        frond_f::blade_strips(e, this, level, start, Ptr::new(guide))
                    );
                    guide_index += 1;
                }
                level = level.wrapping_add(1);
            }
        }
        1 => {
            let mut guide_index = 0u32;
            loop {
                let first_lod = vector_at(e, lods, 0, 0x18);
                if guide_index >= vector_len(e, first_lod, 0x38) {
                    break;
                }
                let lod = vector_at(e, lods, 0, 0x18);
                let guide = vector_at(e, lod, guide_index, 0x38);
                typed_call!(
                    FAMILY,
                    0x00b1_b000,
                    frond_f::cross_section_geometry(e, this, Ptr::new(guide))
                );
                guide_index += 1;
            }
            let mut level = 0u16;
            while u32::from(level) < vector_len(e, lods, 0x18) {
                let current = Ptr::new(e.mem.u32(base.wrapping_add(GEOMETRY)));
                typed_call!(
                    FAMILY,
                    0x00b3_06d0,
                    indexedgeometry::reset_strip_counter(e, current, level)
                );
                let mut guide_index = 0u32;
                loop {
                    let lod = vector_at(e, lods, u32::from(level), 0x18);
                    if guide_index >= vector_len(e, lod, 0x38) {
                        break;
                    }
                    let first_lod = vector_at(e, lods, 0, 0x18);
                    let first_guide = vector_at(e, first_lod, guide_index, 0x38);
                    let lod = vector_at(e, lods, u32::from(level), 0x18);
                    let guide = vector_at(e, lod, guide_index, 0x38);
                    let per_vertex = e
                        .mem
                        .u32(first_guide.wrapping_add(GUIDE_VERTICES_PER_VERTEX));
                    e.mem
                        .set_u32(guide.wrapping_add(GUIDE_VERTICES_PER_VERTEX), per_vertex);
                    let lod = vector_at(e, lods, u32::from(level), 0x18);
                    let guide = vector_at(e, lod, guide_index, 0x38);
                    let first_lod = vector_at(e, lods, 0, 0x18);
                    let first_guide = typed_call!(
                        FAMILY,
                        0x00b1_db00,
                        frond_b::element_at(e, Ptr::new(first_lod), guide_index)
                    );
                    let start = e
                        .mem
                        .u32(first_guide.addr().wrapping_add(GUIDE_VERTEX_START));
                    typed_call!(
                        FAMILY,
                        0x00b1_b960,
                        frond_f::cross_section_strips(
                            e,
                            this,
                            u32::from(level),
                            start,
                            Ptr::new(guide)
                        )
                    );
                    guide_index += 1;
                }
                level = level.wrapping_add(1);
            }
        }
        _ => throw_default_reached(e),
    }
}

// Typed from 00b1c850
/// `CFrondEngine::BuildGuideLods` (Xbox PDB; `fastcall`, `this` in ECX): reduces the guide
/// vector (`+8`) to the guide lists of every level of detail (`m_vGuideLods`, `+0x20`). It sums
/// the guides' surface areas and finds the largest. A guide whose area is at most the largest
/// times `1 - largeRetentionPercent` keeps a fuzzy area, `r * largest^2 + (1 - r) * area` with
/// `r = GetUniform(0, fuzziness)`; any other guide is copied to a local list and erased from the
/// guide vector. Both lists are sorted and the removed guides inserted at the front. For each
/// lod level the area budget is the total times
/// `max% + (min% - max%) * l / (levels - 1)` (`max%` alone for a single level); the guides are
/// copied to a list while the sum of their areas does not exceed the budget, and the list is
/// appended to the guide-lod vector.
#[allow(clippy::cast_possible_truncation)] // the exe's float stores
pub fn build_guide_lods(e: &mut Engine, this: Ptr) {
    let base = this.addr();
    let guides = base.wrapping_add(GUIDE_VECTOR);
    let mut total = 0.0f32;
    let mut largest = 0.0f32;
    let mut i = 0u32;
    while i < vector_len(e, guides, 0x38) {
        let guide = vector_at(e, guides, i, 0x38);
        total = (f64::from(total) + ld(e, guide.wrapping_add(GUIDE_SURFACE_AREA))) as f32;
        let guide = vector_at(e, guides, i, 0x38);
        let area = e.mem.f32(guide.wrapping_add(GUIDE_SURFACE_AREA));
        if largest < area {
            let guide = vector_at(e, guides, i, 0x38);
            largest = x87_quiet(e.mem.f32(guide.wrapping_add(GUIDE_SURFACE_AREA)));
        }
        i += 1;
    }
    let largest_squared = (f64::from(largest) * f64::from(largest)) as f32;
    e.with_stack(0x20, |e, frame| {
        let removed = frame.addr();
        let random = frame.addr().wrapping_add(0x18);
        e.call(RANDOM_CONSTRUCT, &args![random]);
        let retention_gap = (1.0 - ld(e, base.wrapping_add(LARGE_RETENTION))) as f32;
        typed_call!(
            FAMILY,
            0x00b1_d8a0,
            frond_g::guide_vector_construct(e, Ptr::new(removed))
        );
        let mut i = 0u32;
        while i < vector_len(e, guides, 0x38) {
            let guide = vector_at(e, guides, i, 0x38);
            let area = x87_quiet(e.mem.f32(guide.wrapping_add(GUIDE_SURFACE_AREA)));
            let threshold = f64::from(largest) * f64::from(retention_gap);
            if f64::from(area) > threshold {
                // Too small to keep: copy it to the removed list and erase it.
                let guide = vector_at(e, guides, i, 0x38);
                typed_call!(
                    FAMILY,
                    0x00b1_db40,
                    frond_b::push_guide(e, Ptr::new(removed), Ptr::new(guide))
                );
                let first = e.mem.u32(guides.wrapping_add(0x0c));
                e.with_stack(0x20, |e, iterators| {
                    let at = iterators.addr();
                    typed_call!(
                        FAMILY,
                        0x00b4_2980,
                        frond_g::const_iterator(e, Ptr::new(at), first, Ptr::new(guides))
                    );
                    let (proxy, position) = iterator_words(e, at);
                    e.mem.set_u32(at.wrapping_add(8), proxy);
                    e.mem.set_u32(at.wrapping_add(12), position);
                    e.call(ITERATOR_ADVANCE, &args![at + 8, i]);
                    let (proxy, position) = iterator_words(e, at.wrapping_add(8));
                    typed_call!(
                        FAMILY,
                        0x00b1_dd80,
                        frond_h::erase_guide(
                            e,
                            Ptr::new(guides),
                            Ptr::new(at.wrapping_add(0x10)),
                            proxy,
                            position
                        )
                    );
                });
                i = i.wrapping_sub(1);
            } else {
                let high = x87_quiet_bits(e.mem.u32(base.wrapping_add(REDUCTION_FUZZINESS)));
                let draw = e.call(GET_UNIFORM, &args![random, 0u32, high]).f32();
                let complement = (1.0 - f64::from(draw)) as f32;
                let fuzzy = (f64::from(complement) * f64::from(area)
                    + f64::from(draw) * f64::from(largest_squared))
                    as f32;
                let guide = vector_at(e, guides, i, 0x38);
                e.mem.set_f32(
                    guide.wrapping_add(GUIDE_FUZZY_SURFACE_AREA),
                    x87_quiet(fuzzy),
                );
            }
            i = i.wrapping_add(1);
        }
        sort_guides(e, guides);
        sort_guides(e, removed);
        let mut k = 0u32;
        while k < vector_len(e, removed, 0x38) {
            e.with_stack(0x20, |e, iterators| {
                let at = iterators.addr();
                let first = e.mem.u32(guides.wrapping_add(0x0c));
                typed_call!(
                    FAMILY,
                    0x00b4_2980,
                    frond_g::const_iterator(e, Ptr::new(at), first, Ptr::new(guides))
                );
                let (proxy, position) = iterator_words(e, at);
                let element = vector_at(e, removed, k, 0x38);
                typed_call!(
                    FAMILY,
                    0x00b1_dc50,
                    frond_h::insert_guide(
                        e,
                        Ptr::new(guides),
                        Ptr::new(at.wrapping_add(8)),
                        proxy,
                        position,
                        Ptr::new(element)
                    )
                );
            });
            k += 1;
        }
        let mut level = 0u32;
        while level < e.mem.u32(base.wrapping_add(LOD_LEVELS)) {
            let percent = if e.mem.u32(base.wrapping_add(LOD_LEVELS)) == 1 {
                x87_quiet(e.mem.f32(base.wrapping_add(MAX_SURFACE_PERCENT)))
            } else {
                let maximum = x87_quiet(e.mem.f32(base.wrapping_add(MAX_SURFACE_PERCENT)));
                let last_level = e.mem.u32(base.wrapping_add(LOD_LEVELS)).wrapping_sub(1);
                let t = (f64::from(level) / f64::from(last_level)) as f32;
                let minimum = ld(e, base.wrapping_add(MIN_SURFACE_PERCENT));
                (f64::from(t) * (minimum - f64::from(maximum)) + f64::from(maximum)) as f32
            };
            let budget = (f64::from(percent) * f64::from(total)) as f32;
            let mut accumulated = 0.0f32;
            e.with_stack(0x20, |e, lod| {
                let list = lod.addr();
                typed_call!(
                    FAMILY,
                    0x00b1_d8a0,
                    frond_g::guide_vector_construct(e, Ptr::new(list))
                );
                if f64::from(budget) > e.global::<f64>(ZERO_DOUBLE) {
                    let mut j = 0u32;
                    while j < vector_len(e, guides, 0x38)
                        && f64::from(accumulated) <= f64::from(budget)
                    {
                        let guide = vector_at(e, guides, j, 0x38);
                        accumulated = (f64::from(accumulated)
                            + ld(e, guide.wrapping_add(GUIDE_SURFACE_AREA)))
                            as f32;
                        let guide = vector_at(e, guides, j, 0x38);
                        typed_call!(
                            FAMILY,
                            0x00b1_db40,
                            frond_b::push_guide(e, Ptr::new(list), Ptr::new(guide))
                        );
                        j += 1;
                    }
                }
                typed_call!(
                    FAMILY,
                    0x00b1_df80,
                    frond_b::push_guide_lod(
                        e,
                        Ptr::new(base.wrapping_add(GUIDE_LOD_VECTOR)),
                        Ptr::new(list)
                    )
                );
                e.call(GUIDE_VECTOR_TIDY, &args![list]);
                typed_call!(
                    FAMILY,
                    0x00b3_9460,
                    idvspline_vector::vector_proxy_delete(e, Ptr::new(list))
                );
            });
            level += 1;
        }
        e.call(GUIDE_VECTOR_TIDY, &args![removed]);
        typed_call!(
            FAMILY,
            0x00b3_9460,
            idvspline_vector::vector_proxy_delete(e, Ptr::new(removed))
        );
        e.call(TRIVIAL_DESTRUCTOR, &args![random]);
    });
}
