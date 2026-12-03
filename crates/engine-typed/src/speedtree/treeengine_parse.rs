//! The Xbox PDB source unit `SpeedTree/treeengine`, native: the tree engine's file parsing
//! (`CTreeEngine::Parse` and the parsers of its sections: the tree info, the branch infos, the
//! leaf clusters, the engine lod info, the texture controls and the flare info), the branch
//! texture file name's string assignments, the leaf texture vector's assignment and the checked
//! erase of one 32-bit element.
//!
//! The family runs on both thread kinds ([`super::SPEEDTREE`] is `Threads::Both`). **Floats.**
//! Each x87 step is computed through engine-core's x87 helpers at the running thread's precision
//! and stored as a float where the exe stores one.

use engine_core::ptr::Ptr;
use engine_core::x87::{x87_quiet, x87_quiet_bits, x87_store32};
use engine_core::{args, typed_call, Engine};

use super::branch::{INVALID_PARAMETER, OPERATOR_DELETE};
use super::treeengine::{construct_vector_array, first_of, last_of, word_count, word_slot};
use super::FAMILY;

/// `CTreeEngine`'s fields these functions read (Xbox PDB; the PC offsets agree with the
/// translation's plan): the override size and variance, the branch texture file name string,
/// the far and near distances, the seed, the size and its variance, the branch info vector, the
/// branch lod level count, the leaf info, the leaf lod level count and array, the parsed flag,
/// the reduction settings and the wind info.
const OVERRIDE_SIZE: u32 = 0x18;
const OVERRIDE_VARIANCE: u32 = 0x1C;
const BRANCH_TEXTURE_FILENAME: u32 = 0x24;
const FAR: u32 = 0x40;
const NEAR: u32 = 0x44;
const SIZE: u32 = 0x4C;
const SIZE_VARIANCE: u32 = 0x50;
const BRANCH_INFO: u32 = 0x60;
const BRANCH_LOD_LEVELS: u32 = 0x78;
const LEAF_INFO: u32 = 0x94;
/// `m_sLeafInfo`'s texture vector (`+0x10`, 0x54-byte elements).
const LEAF_TEXTURES: u32 = 0xA4;
const LEAF_LOD_LEVELS: u32 = 0xD8;
const LEAF_LODS: u32 = 0xEC;
const PARSED_LEAF_LODS: u32 = 0xF0;
const MIN_BRANCH_VOLUME_PERCENT: u32 = 0xF4;
const MAX_BRANCH_VOLUME_PERCENT: u32 = 0xF8;
const LEAF_REDUCTION_PERCENTAGE: u32 = 0xFC;
const BRANCH_REDUCTION_FUZZINESS: u32 = 0x100;
const LARGE_BRANCH_PERCENT: u32 = 0x104;
const WIND_INFO: u32 = 0x10C;
/// `SIdvBranchInfo`'s fields the texture-control and flare parsers fill.
const BRANCH_INFO_RANDOM_TCOORD: u32 = 0x1E;
const BRANCH_INFO_TWIST: u32 = 0x20;
const BRANCH_INFO_SEGMENT_PACKING: u32 = 0x24;
const BRANCH_INFO_NUM_FLARES: u32 = 0x28;

/// The `std::vector` fields (0x18 bytes on the PC): the proxy and the three pointers.
const VECTOR_LAST: u32 = 0x10;
const VECTOR_END: u32 = 0x14;
/// The leaf texture's size in bytes.
const LEAF_TEXTURE_SIZE: i32 = 0x54;

/// `CTreeFileAccess::ParseInt` (`00b3ed80`), `ParseFloat` (`00b3ed20`), `ParseString`
/// (`00b3ee40`) and the peek of the next tag (`00b3efe0`); `00b06180` reads a `bool`.
const PARSE_INT: u32 = 0x00b3_ed80;
const PARSE_FLOAT: u32 = 0x00b3_ed20;
const PARSE_STRING: u32 = 0x00b3_ee40;
const PEEK_INT: u32 = 0x00b3_efe0;
const PARSE_BOOL: u32 = 0x00b0_6180;
/// `std::basic_string<char>::basic_string(const char*)`, the string tidy (`0044a730`), the
/// assign (`0044a580`) and the compare (`00ac9da0`).
const STRING_FROM_C_STRING: u32 = 0x0044_a4c0;
const STRING_TIDY: u32 = 0x0044_a730;
const STRING_ASSIGN: u32 = 0x0044_a580;
const STRING_COMPARE: u32 = 0x00ac_9da0;
/// `std::string::npos` as the exe reads it (`010173f0`).
const STRING_NPOS: u32 = 0x0101_73f0;
/// `CIdvFilename::NoPath` (`00b09f90`).
const FILENAME_NO_PATH: u32 = 0x00b0_9f90;
/// The exception constructor the parsers throw with (`00b09480`), the throw information of the
/// parse exceptions and `_CxxThrowException`.
const PARSE_ERROR_FROM_STRING: u32 = 0x00b0_9480;
const PARSE_THROW_INFO: u32 = 0x0117_0384;
const CXX_THROW_EXCEPTION: u32 = 0x00ec_7894;
/// The pointer to the text the file's header string is compared with (`011ad36c`).
const HEADER_TEXT_POINTER: u32 = 0x011a_d36c;

/// The leaf info's parser (`00b3d1b0`), the wind info's (`00b408b0`), the branch info's
/// (`00b3f8e0`) and the billboard leaf's (`00b405c0`).
const LEAF_INFO_PARSE: u32 = 0x00b3_d1b0;
const WIND_INFO_PARSE: u32 = 0x00b4_08b0;
const BRANCH_INFO_PARSE: u32 = 0x00b3_f8e0;
const BILLBOARD_LEAF_PARSE: u32 = 0x00b4_05c0;
/// The leaf texture vector helpers (`thiscall`): the clear `00b2df90`, the destruction of a range
/// `00b2e140`, the buy `00b2e080` (`bool`), and the `cdecl` range copies `00b2e500` and
/// `00b2e3f0` (assigning) and `00b2e570` (constructing).
const TEXTURES_CLEAR: u32 = 0x00b2_df90;
const TEXTURES_DESTROY_RANGE: u32 = 0x00b2_e140;
const TEXTURES_BUY: u32 = 0x00b2_e080;
const TEXTURES_ASSIGN_CHECKED: u32 = 0x00b2_e500;
const TEXTURES_ASSIGN_RANGE: u32 = 0x00b2_e3f0;
const TEXTURES_CONSTRUCT_RANGE: u32 = 0x00b2_e570;
/// `00b42e50`: copies `[first, last)` to `dest` and answers the end (`cdecl`), of 32-bit
/// elements.
const WORD_COPY: u32 = 0x00b4_2e50;

/// The float constants the parsers load: `0.0` and `-1.0` as `double` (`01012060`,
/// `0101a6b0`) and the default of the leaf reduction (`0101e2bc`).
const ZERO_DOUBLE: u32 = 0x0101_2060;
const MINUS_ONE_DOUBLE: u32 = 0x0101_a6b0;
const DEFAULT_LEAF_REDUCTION: u32 = 0x0101_e2bc;

/// The texts the parsers throw with.
const MESSAGE_MISSING_BEGIN: u32 = 0x010a_56b8;
const MESSAGE_NOT_SPT: u32 = 0x010a_5698;
const MESSAGE_MALFORMED_SPT: u32 = 0x010a_5678;
const MESSAGE_MALFORMED_TREE_INFO: u32 = 0x010a_56d4;
const MESSAGE_MALFORMED_BRANCH: u32 = 0x010a_54cc;
const MESSAGE_TOO_MANY_LODS: u32 = 0x010a_5710;
const MESSAGE_MALFORMED_LEAF_LOD: u32 = 0x010a_56f8;
const MESSAGE_MALFORMED_ENGINE_LOD: u32 = 0x010a_572c;
const MESSAGE_MALFORMED_TEXTURES: u32 = 0x010a_5748;
const MESSAGE_MALFORMED_FLARE: u32 = 0x010a_5764;

/// Throws the parse exception for the text at `message`: the string, an exception built from it
/// and a `false` flag, `_CxxThrowException`. Does not return.
fn throw_parse_error(e: &mut Engine, message: u32) -> ! {
    e.with_stack(0x1c, |e, text| {
        e.call(STRING_FROM_C_STRING, &args![text, message]);
        e.with_stack(0x28, |e, exception| {
            e.call(PARSE_ERROR_FROM_STRING, &args![exception, text, 0u32]);
            e.call(CXX_THROW_EXCEPTION, &args![exception, PARSE_THROW_INFO]);
        });
    });
    unreachable!("__CxxThrowException does not return (00ec7894)")
}

/// `ParseInt` of the tree file.
fn parse_int(e: &mut Engine, file: Ptr) -> i32 {
    e.call(PARSE_INT, &args![file]).i32()
}

/// `ParseFloat` of the tree file (the value `ST0` holds, as the next `FSTP dword` stores it).
fn parse_float(e: &mut Engine, file: Ptr) -> f32 {
    e.call(PARSE_FLOAT, &args![file]).f32()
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

/// The element count of a `std::vector` whose elements are `size` bytes: `(last - first) / size`,
/// as the compiler's signed `IDIV` (an arithmetic shift for a power of two).
fn vector_len(e: &Engine, vector: u32, size: i32) -> u32 {
    span(e, vector, 0x10, size)
}

// Typed from 00b2b550
/// `CTreeEngine::Parse` (Xbox PDB): parses a tree file. The first tag must be `0x3E8` (else
/// `"missing begin_file token"` is thrown); the file's header string must equal the text
/// `011ad36c` points at (else `"not a valid SpeedTree SPT file"`). Then tags until `0x3E9`:
/// `0x3EA` the tree info, `0x3EC` the leaf info, `0x3F3` the wind info; any other tag throws
/// `"malformed SpeedTree SPT file"`. When the file has more bytes and the next tag is `7000`
/// (`0x1B58`) the leaf clusters are read. The branch texture file name is then reassigned
/// through a copy, the leaf texture vector is assigned to itself and, when the override tree
/// size is above -1, the size is set. Returns true.
pub fn parse(e: &mut Engine, this: Ptr, file: Ptr) -> bool {
    let t = this.addr();
    let f = file.addr();
    e.with_stack(0x1c, |e, header| {
        if parse_int(e, file) != 0x3e8 {
            throw_parse_error(e, MESSAGE_MISSING_BEGIN);
        }
        e.call(PARSE_STRING, &args![file, header]);
        let different = e.with_stack(0x1c, |e, expected| {
            let text = e.mem.u32(HEADER_TEXT_POINTER);
            e.call(STRING_FROM_C_STRING, &args![expected, text]);
            let result = e.call(STRING_COMPARE, &args![header, expected]).i32() != 0;
            e.call(STRING_TIDY, &args![expected, 1u32, 0u32]);
            result
        });
        if different {
            throw_parse_error(e, MESSAGE_NOT_SPT);
        }
        let mut tag = parse_int(e, file);
        loop {
            match tag {
                0x3ea => typed_call!(FAMILY, 0x00b2_bde0, parse_tree_info(e, this, file)),
                0x3ec => {
                    e.call(LEAF_INFO_PARSE, &args![t.wrapping_add(LEAF_INFO), file]);
                }
                0x3f3 => {
                    e.call(WIND_INFO_PARSE, &args![t.wrapping_add(WIND_INFO), file]);
                }
                _ => throw_parse_error(e, MESSAGE_MALFORMED_SPT),
            }
            tag = parse_int(e, file);
            if tag == 0x3e9 {
                break;
            }
        }
        let size = last_of(e, f.wrapping_add(4)).wrapping_sub(first_of(e, f.wrapping_add(4)));
        if e.mem.u32(f) < size && e.call(PEEK_INT, &args![file]).i32() == 0x1b58 {
            parse_int(e, file);
            typed_call!(FAMILY, 0x00b2_cbc0, parse_leaf_cluster(e, this, file));
        }
        e.with_stack(0x1c, |e, copy| {
            let copy = typed_call!(
                FAMILY,
                0x00b2_b8d0,
                assign_after_empty(e, copy, Ptr::new(t.wrapping_add(BRANCH_TEXTURE_FILENAME)))
            );
            typed_call!(
                FAMILY,
                0x00b2_b910,
                assign(e, Ptr::new(t.wrapping_add(BRANCH_TEXTURE_FILENAME)), copy)
            );
            e.call(STRING_TIDY, &args![copy, 1u32, 0u32]);
        });
        typed_call!(
            FAMILY,
            0x00b2_db10,
            assign_textures(
                e,
                Ptr::new(t.wrapping_add(LEAF_TEXTURES)),
                Ptr::new(t.wrapping_add(LEAF_TEXTURES))
            )
        );
        let override_size = f64::from(f32::from_bits(e.mem.u32(t.wrapping_add(OVERRIDE_SIZE))));
        if override_size > e.global::<f64>(MINUS_ONE_DOUBLE) {
            let size = x87_quiet(e.mem.f32(t.wrapping_add(OVERRIDE_SIZE)));
            let variance = x87_quiet(e.mem.f32(t.wrapping_add(OVERRIDE_VARIANCE)));
            typed_call!(
                FAMILY,
                0x00b2_bd20,
                super::treeengine::set_size(e, this, size, variance)
            );
        }
        e.call(STRING_TIDY, &args![header, 1u32, 0u32]);
    });
    true
}

// Typed from 00b2b8d0
/// Assigns the string `other` to the string `this` after emptying `this` (the engine map gives
/// it no name): tidies `this` (flag 0, size 0) and assigns all of `other` (from position 0 to
/// `npos`). Returns `this`.
pub fn assign_after_empty(e: &mut Engine, this: Ptr, other: Ptr) -> Ptr {
    e.call(STRING_TIDY, &args![this, 0u32, 0u32]);
    let npos = e.mem.u32(STRING_NPOS);
    e.call(STRING_ASSIGN, &args![this, other, 0u32, npos]);
    this
}

// Typed from 00b2b910
/// Assigns all of the string `other` to the string `this` (from position 0 to `npos`; the engine
/// map gives it no name). Returns `this`.
pub fn assign(e: &mut Engine, this: Ptr, other: Ptr) -> Ptr {
    let npos = e.mem.u32(STRING_NPOS);
    e.call(STRING_ASSIGN, &args![this, other, 0u32, npos]);
    this
}

// Typed from 00b2bde0
/// `CTreeEngine::ParseTreeInfo` (Xbox PDB): reads the tree info section tag by tag until
/// `0x3EB`. `2000` (`0x7D0`) the branch texture file name (a string, copied through two
/// temporaries, then reduced with `CIdvFilename::NoPath` and assigned to
/// `m_strBranchTextureFilename`); `0x3F6` the branch infos; `0x7D1` a float into the far
/// distance; `0x7D2` a skipped `bool`; `0x7D3` a float into the near distance; `0x7D4` a skipped
/// int; `0x7D5` the seed; `0x7D6`, `0x7D7` floats into the size and its variance; any other tag
/// throws `"malformed general tree information"`.
pub fn parse_tree_info(e: &mut Engine, this: Ptr, file: Ptr) {
    let t = this.addr();
    let mut tag = parse_int(e, file);
    loop {
        if tag > 0x7d0 {
            match (tag - 0x7d1) as u32 {
                0 => {
                    let value = parse_float(e, file);
                    e.mem.set_f32(t.wrapping_add(FAR), value);
                }
                1 => {
                    e.call(PARSE_BOOL, &args![file]);
                }
                2 => {
                    let value = parse_float(e, file);
                    e.mem.set_f32(t.wrapping_add(NEAR), value);
                }
                3 => {
                    parse_int(e, file);
                }
                4 => {
                    let seed = parse_int(e, file);
                    typed_call!(
                        FAMILY,
                        0x00b2_c0c0,
                        super::treeengine::set_seed(e, this, seed as u32)
                    );
                }
                5 => {
                    let value = parse_float(e, file);
                    e.mem.set_f32(t.wrapping_add(SIZE), value);
                }
                6 => {
                    let value = parse_float(e, file);
                    e.mem.set_f32(t.wrapping_add(SIZE_VARIANCE), value);
                }
                _ => throw_parse_error(e, MESSAGE_MALFORMED_TREE_INFO),
            }
        } else if tag == 0x7d0 {
            e.with_stack(0x1c, |e, parsed| {
                e.call(PARSE_STRING, &args![file, parsed]);
                e.with_stack(0x1c, |e, copy| {
                    e.call(STRING_TIDY, &args![copy, 0u32, 0u32]);
                    let npos = e.mem.u32(STRING_NPOS);
                    e.call(STRING_ASSIGN, &args![copy, parsed, 0u32, npos]);
                    e.call(STRING_TIDY, &args![parsed, 1u32, 0u32]);
                    let npos = e.mem.u32(STRING_NPOS);
                    e.call(
                        STRING_ASSIGN,
                        &args![t.wrapping_add(BRANCH_TEXTURE_FILENAME), copy, 0u32, npos],
                    );
                    e.call(STRING_TIDY, &args![copy, 1u32, 0u32]);
                });
            });
            e.with_stack(0x1c, |e, trimmed| {
                let trimmed_name = e
                    .call(
                        FILENAME_NO_PATH,
                        &args![t.wrapping_add(BRANCH_TEXTURE_FILENAME), trimmed],
                    )
                    .u32();
                let npos = e.mem.u32(STRING_NPOS);
                e.call(
                    STRING_ASSIGN,
                    &args![
                        t.wrapping_add(BRANCH_TEXTURE_FILENAME),
                        trimmed_name,
                        0u32,
                        npos
                    ],
                );
                e.call(STRING_TIDY, &args![trimmed, 1u32, 0u32]);
            });
        } else if tag == 0x3f6 {
            typed_call!(FAMILY, 0x00b2_c790, parse_branch_info(e, this, file));
        } else {
            throw_parse_error(e, MESSAGE_MALFORMED_TREE_INFO);
        }
        tag = parse_int(e, file);
        if tag == 0x3eb {
            return;
        }
    }
}

// Typed from 00b2c790
/// The branch info section of `CTreeEngine::ParseTreeInfo` (the engine map gives it no name):
/// clears `m_vBranchInfo`, reads a count and that many branch infos (appended), then the end tag
/// `0x3F7` (else `"malformed branch data"` is thrown).
pub fn parse_branch_info(e: &mut Engine, this: Ptr, file: Ptr) {
    let t = this.addr();
    typed_call!(
        FAMILY,
        0x00b3_2350,
        super::branch::clear_ints(e, Ptr::new(t.wrapping_add(BRANCH_INFO)))
    );
    let count = parse_int(e, file);
    let mut index = 0i32;
    while index < count {
        let info = e.call(BRANCH_INFO_PARSE, &args![file]).u32();
        e.with_stack(4, |e, slot| {
            e.mem.set_u32(slot.addr(), info);
            typed_call!(
                FAMILY,
                0x00b1_5390,
                super::branch::push_int(e, Ptr::new(t.wrapping_add(BRANCH_INFO)), slot)
            );
        });
        index += 1;
    }
    if parse_int(e, file) != 0x3f7 {
        throw_parse_error(e, MESSAGE_MALFORMED_BRANCH);
    }
}

// Typed from 00b2cbc0
/// `CTreeEngine::ParseLeafCluster` (Xbox PDB): reads the number of leaf lod levels into
/// `m_sLeafInfo.m_nNumLeafLodLevels`, deletes the old leaf lod array (flags 3) and makes a new
/// one (an array of that many empty vectors). Then tags until `0x1B59`: `0x1B5A` starts a level
/// (more levels than announced throw `"too many leaf lod levels"`), `0x1B5C` is a leaf
/// (`CBillboardLeaf::Parse`, appended to the level's vector) until `0x1B5B` ends the level;
/// anything else throws `"malformed leaf lod data"`. The end sets `m_bParsedLeafLods`.
pub fn parse_leaf_cluster(e: &mut Engine, this: Ptr, file: Ptr) {
    let t = this.addr();
    let mut level = 0i32;
    let count = parse_int(e, file);
    e.mem.set_i32(t.wrapping_add(LEAF_LOD_LEVELS), count);
    let old = e.mem.u32(t.wrapping_add(LEAF_LODS));
    if old != 0 {
        typed_call!(
            FAMILY,
            0x00b2_b490,
            super::treeengine::vector_deleting_destructor(e, Ptr::new(old), 3)
        );
    }
    let count = e.mem.u32(t.wrapping_add(LEAF_LOD_LEVELS));
    let array = construct_vector_array(e, count);
    e.mem.set_u32(t.wrapping_add(LEAF_LODS), array);
    let mut tag = parse_int(e, file);
    loop {
        if tag == 0x1b59 {
            e.mem.set_u8(t.wrapping_add(PARSED_LEAF_LODS), 1);
            return;
        }
        if level >= e.mem.i32(t.wrapping_add(LEAF_LOD_LEVELS)) {
            throw_parse_error(e, MESSAGE_TOO_MANY_LODS);
        }
        if tag != 0x1b5a {
            throw_parse_error(e, MESSAGE_MALFORMED_LEAF_LOD);
        }
        tag = parse_int(e, file);
        while tag != 0x1b5b {
            if tag != 0x1b5c {
                throw_parse_error(e, MESSAGE_MALFORMED_LEAF_LOD);
            }
            let leaf = e.call(BILLBOARD_LEAF_PARSE, &args![file]).u32();
            let list = (level as u32)
                .wrapping_mul(0x18)
                .wrapping_add(e.mem.u32(t.wrapping_add(LEAF_LODS)));
            e.with_stack(4, |e, slot| {
                e.mem.set_u32(slot.addr(), leaf);
                typed_call!(
                    FAMILY,
                    0x00b1_5390,
                    super::branch::push_int(e, Ptr::new(list), slot)
                );
            });
            tag = parse_int(e, file);
        }
        level += 1;
        tag = parse_int(e, file);
    }
}

// Typed from 00b2ceb0
/// `CTreeEngine::ParseLodInfo` (Xbox PDB; the stack argument is the tree file): reads tags until
/// `0x232E`: `0x232F` `m_nNumBranchLodLevels`, `0x2330` `m_fMinBranchVolumePercent`, `0x2332`
/// `m_fLeafReductionPercentage` (a value of zero becomes the default), `0x2333` the leaf lod
/// level count, `0x2334` `m_fMaxBranchVolumePercent`, `0x2335` `m_fBranchReductionFuzziness`,
/// `0x2336` `m_fLargeBranchPercent`; any other tag throws `"malformed engine lod data"`.
pub fn parse_lod_info(e: &mut Engine, this: Ptr, file: Ptr) {
    let t = this.addr();
    let mut tag = parse_int(e, file);
    loop {
        match tag.wrapping_sub(0x232f) as u32 {
            0 => {
                let value = parse_int(e, file);
                e.mem.set_i32(t.wrapping_add(BRANCH_LOD_LEVELS), value);
            }
            1 => {
                let value = parse_float(e, file);
                e.mem
                    .set_f32(t.wrapping_add(MIN_BRANCH_VOLUME_PERCENT), value);
            }
            3 => {
                let value = parse_float(e, file);
                e.mem
                    .set_f32(t.wrapping_add(LEAF_REDUCTION_PERCENTAGE), value);
                if f64::from(e.mem.f32(t.wrapping_add(LEAF_REDUCTION_PERCENTAGE)))
                    == e.global::<f64>(ZERO_DOUBLE)
                {
                    let default = x87_quiet_bits(e.mem.u32(DEFAULT_LEAF_REDUCTION));
                    e.mem
                        .set_u32(t.wrapping_add(LEAF_REDUCTION_PERCENTAGE), default);
                }
            }
            4 => {
                let value = parse_int(e, file);
                e.mem.set_i32(t.wrapping_add(LEAF_LOD_LEVELS), value);
            }
            5 => {
                let value = parse_float(e, file);
                e.mem
                    .set_f32(t.wrapping_add(MAX_BRANCH_VOLUME_PERCENT), value);
            }
            6 => {
                let value = parse_float(e, file);
                e.mem
                    .set_f32(t.wrapping_add(BRANCH_REDUCTION_FUZZINESS), value);
            }
            7 => {
                let value = parse_float(e, file);
                e.mem.set_f32(t.wrapping_add(LARGE_BRANCH_PERCENT), value);
            }
            _ => throw_parse_error(e, MESSAGE_MALFORMED_ENGINE_LOD),
        }
        tag = parse_int(e, file);
        if tag == 0x232e {
            return;
        }
    }
}

// Typed from 00b2d090
/// `CTreeEngine::ParseTextureControls` (Xbox PDB; the stack argument is the tree file): for each
/// branch info the tag `0x3A9A`, a `bool` into `m_bRandomTCoordOffset`, the tag `0x3A9B` and a
/// float into `m_fTwist`; then the end tag `0x3A99`. Any other tag throws `"malformed texture
/// controls"`.
pub fn parse_texture_controls(e: &mut Engine, this: Ptr, file: Ptr) {
    let t = this.addr();
    let mut index = 0u32;
    loop {
        if index >= word_count(e, t.wrapping_add(BRANCH_INFO)) {
            if parse_int(e, file) != 0x3a99 {
                throw_parse_error(e, MESSAGE_MALFORMED_TEXTURES);
            }
            return;
        }
        if parse_int(e, file) != 0x3a9a {
            throw_parse_error(e, MESSAGE_MALFORMED_TEXTURES);
        }
        let slot = word_slot(e, t.wrapping_add(BRANCH_INFO), index);
        let flag = e.call(PARSE_BOOL, &args![file]).u8();
        let info = e.mem.u32(slot);
        e.mem
            .set_u8(info.wrapping_add(BRANCH_INFO_RANDOM_TCOORD), flag);
        if parse_int(e, file) != 0x3a9b {
            throw_parse_error(e, MESSAGE_MALFORMED_TEXTURES);
        }
        let slot = word_slot(e, t.wrapping_add(BRANCH_INFO), index);
        let value = parse_float(e, file);
        let info = e.mem.u32(slot);
        e.mem.set_f32(info.wrapping_add(BRANCH_INFO_TWIST), value);
        index += 1;
    }
}

// Typed from 00b2d2e0
/// `CTreeEngine::ParseFlareInfo` (Xbox PDB; the stack argument is the tree file): for each
/// branch info the tags `0x3E82` (a float into `+0x24`), `0x3E83` (an int into `+0x28`),
/// `0x3E84` (`+0x2C`), `0x3E85` (`+0x30`), `0x3E86` (`+0x34`), `0x3E87` (`+0x38`), `0x3E88`
/// (`+0x3C`), `0x3E89` (`+0x40`), `0x3E8A` (`+0x44`), `0x3E8B` (`+0x48`) and `0x3E8C` (`+0x4C`),
/// each followed by a float (the first seven stored through the element slot taken before the
/// read, the last four through the checked access taken after it); then the end tag `0x3E81`.
/// Any other tag throws `"malformed flare info"`.
pub fn parse_flare_info(e: &mut Engine, this: Ptr, file: Ptr) {
    let t = this.addr();
    let mut index = 0u32;
    loop {
        if index >= word_count(e, t.wrapping_add(BRANCH_INFO)) {
            if parse_int(e, file) != 0x3e81 {
                throw_parse_error(e, MESSAGE_MALFORMED_FLARE);
            }
            return;
        }
        if parse_int(e, file) != 0x3e82 {
            throw_parse_error(e, MESSAGE_MALFORMED_FLARE);
        }
        let slot = word_slot(e, t.wrapping_add(BRANCH_INFO), index);
        let value = parse_float(e, file);
        let info = e.mem.u32(slot);
        e.mem
            .set_f32(info.wrapping_add(BRANCH_INFO_SEGMENT_PACKING), value);
        if parse_int(e, file) != 0x3e83 {
            throw_parse_error(e, MESSAGE_MALFORMED_FLARE);
        }
        let slot = word_slot(e, t.wrapping_add(BRANCH_INFO), index);
        let count = parse_int(e, file);
        let info = e.mem.u32(slot);
        e.mem
            .set_i32(info.wrapping_add(BRANCH_INFO_NUM_FLARES), count);
        // The flare floats with their tags: the first five through a slot taken before the read.
        if parse_int(e, file) != 0x3e84 {
            throw_parse_error(e, MESSAGE_MALFORMED_FLARE);
        }
        for (field, next_tag) in [
            (0x2cu32, 0x3e85),
            (0x30, 0x3e86),
            (0x34, 0x3e87),
            (0x38, 0x3e88),
            (0x3c, 0x3e89),
        ] {
            let slot = word_slot(e, t.wrapping_add(BRANCH_INFO), index);
            let value = parse_float(e, file);
            let info = e.mem.u32(slot);
            e.mem.set_f32(info.wrapping_add(field), value);
            if parse_int(e, file) != next_tag {
                throw_parse_error(e, MESSAGE_MALFORMED_FLARE);
            }
        }
        for (field, next_tag) in [(0x40u32, 0x3e8a), (0x44, 0x3e8b), (0x48, 0x3e8c)] {
            let value = parse_float(e, file);
            let stored = x87_store32(f64::from(value));
            let slot = word_slot(e, t.wrapping_add(BRANCH_INFO), index);
            let info = e.mem.u32(slot);
            e.mem
                .set_u32(info.wrapping_add(field), x87_quiet_bits(stored));
            if parse_int(e, file) != next_tag {
                throw_parse_error(e, MESSAGE_MALFORMED_FLARE);
            }
        }
        let value = parse_float(e, file);
        let stored = x87_store32(f64::from(value));
        let slot = word_slot(e, t.wrapping_add(BRANCH_INFO), index);
        let info = e.mem.u32(slot);
        e.mem
            .set_u32(info.wrapping_add(0x4C), x87_quiet_bits(stored));
        index += 1;
    }
}

// Typed from 00b2db10
/// The assignment of the leaf texture vector (`std::vector<SIdvLeafTexture>::operator=`; the
/// elements are 0x54 bytes; the engine map gives it no name): nothing for itself; an empty
/// source clears; a source with more elements than the destination either fits the capacity
/// (the first part is assigned over the existing elements, the rest constructed after them) or
/// needs new storage (the old elements destroyed and freed, the buy and the construction); a
/// source no larger is assigned over the start, the surplus destroyed and the end set. Returns
/// `this`.
pub fn assign_textures(e: &mut Engine, this: Ptr, other: Ptr) -> Ptr {
    let v = this.addr();
    let o = other.addr();
    if v == o {
        return this;
    }
    let other_count = vector_len(e, o, LEAF_TEXTURE_SIZE);
    if other_count == 0 {
        e.call(TEXTURES_CLEAR, &args![this]);
        return this;
    }
    if vector_len(e, v, LEAF_TEXTURE_SIZE) < other_count {
        let capacity = if first_of(e, v) == 0 {
            0
        } else {
            span(e, v, VECTOR_END, LEAF_TEXTURE_SIZE)
        };
        if other_count <= capacity {
            let middle = vector_len(e, v, LEAF_TEXTURE_SIZE)
                .wrapping_mul(0x54)
                .wrapping_add(first_of(e, o));
            let (other_first, dest) = (first_of(e, o), first_of(e, v));
            e.call(TEXTURES_ASSIGN_RANGE, &args![other_first, middle, dest]);
            let (other_last, last) = (last_of(e, o), last_of(e, v));
            let end = e
                .call(
                    TEXTURES_CONSTRUCT_RANGE,
                    &args![middle, other_last, last, v.wrapping_add(8), 0u32, 0u32],
                )
                .u32();
            e.mem.set_u32(v.wrapping_add(VECTOR_LAST), end);
        } else {
            if first_of(e, v) != 0 {
                let (first, last) = (first_of(e, v), last_of(e, v));
                e.call(TEXTURES_DESTROY_RANGE, &args![this, first, last]);
                let block = first_of(e, v);
                e.call(OPERATOR_DELETE, &args![block]);
            }
            let count = vector_len(e, o, LEAF_TEXTURE_SIZE);
            if e.call(TEXTURES_BUY, &args![this, count]).bool() {
                let (other_first, other_last) = (first_of(e, o), last_of(e, o));
                let dest = first_of(e, v);
                let end = e
                    .call(
                        TEXTURES_CONSTRUCT_RANGE,
                        &args![other_first, other_last, dest, v.wrapping_add(8), 0u32, 0u32],
                    )
                    .u32();
                e.mem.set_u32(v.wrapping_add(VECTOR_LAST), end);
            }
        }
    } else {
        let (other_first, other_last, dest) = (first_of(e, o), last_of(e, o), first_of(e, v));
        let end = e
            .call(
                TEXTURES_ASSIGN_CHECKED,
                &args![other_first, other_last, dest, 0u32, 0u32, 0u32],
            )
            .u32();
        let last = last_of(e, v);
        e.call(TEXTURES_DESTROY_RANGE, &args![this, end, last]);
        let new_last = vector_len(e, o, LEAF_TEXTURE_SIZE)
            .wrapping_mul(0x54)
            .wrapping_add(first_of(e, v));
        e.mem.set_u32(v.wrapping_add(VECTOR_LAST), new_last);
    }
    this
}

// Typed from 00b2def0
/// The checked erase of the one 32-bit element at the iterator position `position` (the engine
/// map gives it no name; the iterator's proxy word, at word 2, is not read): moves the later
/// elements down (from `position + 4` to the end, to `position`), shortens the vector by one
/// element and writes the iterator at the same position to `out` (a position outside the
/// shortened vector takes the invalid-parameter path). Returns `out`.
pub fn erase_one(e: &mut Engine, this: Ptr, out: Ptr, _unused_2: u32, position: u32) -> Ptr {
    let v = this.addr();
    let end = last_of(e, v);
    e.call(WORD_COPY, &args![position.wrapping_add(4), end, position]);
    let end = last_of(e, v);
    e.mem
        .set_u32(v.wrapping_add(VECTOR_LAST), end.wrapping_sub(4));
    e.mem.set_u32(out.addr(), 0);
    if v == 0 || first_of(e, v) > position || position > last_of(e, v) {
        e.call(INVALID_PARAMETER, &args![]);
    }
    let proxy = e.mem.u32(v);
    e.mem.set_u32(out.addr(), proxy);
    e.mem.set_u32(out.addr().wrapping_add(4), position);
    out
}
