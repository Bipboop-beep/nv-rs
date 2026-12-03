//! The Xbox PDB source unit `SpeedTree/treeengine`, native: the tree engine's lifetime (its
//! destructor and deleting destructors, the transient-data release and the 8-byte vector's
//! destructor and tidy), its compute (`Compute`, the branch and leaf reduction and the leaf lod
//! builder) and its setters and getter (the wind strength, size, lod distances and seed).
//!
//! The family runs on both thread kinds ([`super::SPEEDTREE`] is `Threads::Both`). **Floats.**
//! Every x87 step is computed through engine-core's x87 helpers at the running thread's precision
//! and stored as a float where the exe stores one; a float the exe copies through the x87 is
//! quieted as the x87 quiets it. A float becomes an integer through `_ftol2` (the crt family's),
//! never an `as` cast.

use engine_core::ptr::Ptr;
use engine_core::x87::{
    x87_add, x87_div, x87_load32, x87_m32, x87_mul, x87_quiet, x87_quiet_bits, x87_store32, x87_sub,
};
use engine_core::{args, typed_call, Engine};

use super::branch::{vector_len, INVALID_PARAMETER, OPERATOR_DELETE, OPERATOR_NEW};
use super::FAMILY;
use crate::crt;

/// `CTreeEngine`'s fields these functions read (Xbox PDB; the PC offsets of the plan):
const RANDOM: u32 = 0x20;
const TRANSIENT_DATA_INTACT: u32 = 0x21;
const SEED: u32 = 0x48;
const SIZE: u32 = 0x4C;
const SIZE_VARIANCE: u32 = 0x50;
const FLARE_SEED: u32 = 0x54;
const BRANCH: u32 = 0x58;
const BRANCH_GEOMETRY: u32 = 0x5C;
const BRANCH_INFO: u32 = 0x60;
const BRANCH_LOD_LEVELS: u32 = 0x78;
const BILLBOARD_LEAVES: u32 = 0x7C;
const LEAF_INFO: u32 = 0x94;
/// `m_sLeafInfo`'s fields the compute reads: the texture vector (`+0x10`, 0x54-byte elements), the
/// spacing tolerance (`+0x28`), the leaf lod level count (`+0x44`) and (further below) the leaf
/// reduction percentage, which is `CTreeEngine`'s own.
const LEAF_TEXTURES: u32 = 0xA4;
const LEAF_SPACING_TOLERANCE: u32 = 0xBC;
const LEAF_LOD_LEVELS: u32 = 0xD8;
const LEAF_LODS: u32 = 0xEC;
const PARSED_LEAF_LODS: u32 = 0xF0;
const MIN_BRANCH_VOLUME_PERCENT: u32 = 0xF4;
const MAX_BRANCH_VOLUME_PERCENT: u32 = 0xF8;
const LEAF_REDUCTION_PERCENTAGE: u32 = 0xFC;
const BRANCH_REDUCTION_FUZZINESS: u32 = 0x100;
const LARGE_BRANCH_PERCENT: u32 = 0x104;
const BRANCHES_WEIGHT_LEVEL: u32 = 0x108;
const WIND_LEAF_FACTOR_X: u32 = 0x10C;
const WIND_LEAF_FACTOR_Y: u32 = 0x110;
const WIND_OSCILLATION_X: u32 = 0x118;
const WIND_OSCILLATION_Y: u32 = 0x11C;
const WIND_OSCILLATION_Z: u32 = 0x120;
const WIND_STRENGTH: u32 = 0x124;

/// The `std::vector` fields (0x18 bytes on the PC): the proxy and the three pointers.
const VECTOR_FIRST: u32 = 0x0C;
const VECTOR_LAST: u32 = 0x10;
const VECTOR_END: u32 = 0x14;

/// The calls these functions make: the leaf info's destructor (`00b3ce30`), the 32-bit vector
/// tidy (`00b17f50`) and destructor (`00b33370`), the string tidy (`0044a730`), the random
/// generator's destructor (`00aa7830`) and the camera base destructor (`00b3f0a0`), the branch
/// info's destructor (`00b3f620`), the geometry's level preparation (`00b30c80`) and empty fill
/// (`00b2fdc0`), the random generator's constructor (`00b3f100`) and reseed (`00b3f160`), the
/// 32-bit vector helpers (default construct `00b17db0`, assign `00b36330`, iterator advance
/// `00b2e330`, insert one `00b156b0`), the branch vector prepare (`00b138c0`), the erase helper
/// `00b2def0`, the leaf vector copy `00b355d0`, the leaf reducer's constructor (`00b40ad0`) and
/// application (`00b40b30`), `srand` (`00ecada6`) and `_time64` (`00ecadda`).
const LEAF_INFO_DESTRUCT: u32 = 0x00b3_ce30;
const WORD_TIDY: u32 = 0x00b1_7f50;
const WORD_DESTRUCTOR: u32 = 0x00b3_3370;
const STRING_TIDY: u32 = 0x0044_a730;
const RANDOM_DESTRUCT: u32 = 0x00aa_7830;
const CAMERA_DESTRUCT: u32 = 0x00b3_f0a0;
const BRANCH_INFO_DESTRUCT: u32 = 0x00b3_f620;
const GEOMETRY_PREPARE_LEVEL: u32 = 0x00b3_0c80;
const RANDOM_CONSTRUCT: u32 = 0x00b3_f100;
const RANDOM_RESEED: u32 = 0x00b3_f160;
const WORD_DEFAULT_CONSTRUCT: u32 = 0x00b1_7db0;
const WORD_ASSIGN: u32 = 0x00b3_6330;
const ADVANCE_ITERATOR: u32 = 0x00b2_e330;
const WORD_INSERT_ONE: u32 = 0x00b1_56b0;
const ERASE_ONE: u32 = 0x00b2_def0;
const LEAF_VECTOR_COPY: u32 = 0x00b3_55d0;
const LEAF_REDUCER_CONSTRUCT: u32 = 0x00b4_0ad0;
const LEAF_REDUCER_APPLY: u32 = 0x00b4_0b30;
const SRAND: u32 = 0x00ec_ada6;
const TIME64: u32 = 0x00ec_adda;
/// `CIdvRandom::GetUniform` (`this` the generator, a low and a high float).
const GET_UNIFORM: u32 = 0x00b3_f130;
/// `__ehvec_dtor` (`array`, element size, count, destructor) and `__ehvec_ctor` (`array`, element
/// size, count, constructor, destructor).
const EH_VECTOR_DESTRUCT: u32 = 0x00ec_5fce;
const EH_VECTOR_CONSTRUCT: u32 = 0x00ec_782f;

/// The float constants the code loads: `-1.0f` (`01012054`), `0.0` and `-1.0` as `double`
/// (`01012060`, `0101a6b0`), `1.0` as `double` (`01012070`), the `float` `10.0` (`01017b78`), the
/// `double` the leaf lod scale is multiplied by (`01020758`), the `float` seed range ends
/// (`010162c0`, `0108cb00`) and the two wind constants (`010a5664`, `010a5668`).
const MINUS_ONE_FLOAT: u32 = 0x0101_2054;
const ZERO_DOUBLE: u32 = 0x0101_2060;
const MINUS_ONE_DOUBLE: u32 = 0x0101_a6b0;
const TEN_FLOAT: u32 = 0x0101_7b78;
const LOD_SCALE_DOUBLE: u32 = 0x0102_0758;
const SEED_LOW_FLOAT: u32 = 0x0101_62c0;
const SEED_HIGH_FLOAT: u32 = 0x0108_cb00;
const WIND_SCALE_FIRST: u32 = 0x010a_5664;
const WIND_SCALE_SECOND: u32 = 0x010a_5668;

/// The statics the engine sets: `CIdvBranch`'s flag that lets the last level be expanded
/// (`011ad148`, a byte), the weight level marker (`011ad14c`), the pointer to the leaf info
/// (`011f8bf4`), the vector of branch infos the branches read (`011f8c50`) and the seed counter
/// (`011f8bfc`).
const EXPAND_LAST_FLAG: u32 = 0x011a_d148;
const LEVEL_MARKER: u32 = 0x011a_d14c;
const LEAF_INFO_POINTER: u32 = 0x011f_8bf4;
const BRANCH_INFO_LIST: u32 = 0x011f_8c50;
const BRANCH_COUNTER: u32 = 0x011f_8bfc;

/// The first and last element pointers of the vector at `vector`.
pub(crate) fn first_of(e: &Engine, vector: u32) -> u32 {
    e.mem.u32(vector.wrapping_add(VECTOR_FIRST))
}

pub(crate) fn last_of(e: &Engine, vector: u32) -> u32 {
    e.mem.u32(vector.wrapping_add(VECTOR_LAST))
}

/// The count of 32-bit elements of the vector at `vector`: `(last - first) >> 2` (arithmetic
/// shift), compared unsigned.
pub(crate) fn word_count(e: &Engine, vector: u32) -> u32 {
    (last_of(e, vector).wrapping_sub(first_of(e, vector)) as i32 >> 2) as u32
}

/// The checked element access of a 32-bit element vector: an index not below the count takes the
/// invalid-parameter path. Answers the address of the element.
pub(crate) fn word_slot(e: &mut Engine, vector: u32, index: u32) -> u32 {
    if index >= word_count(e, vector) {
        e.call(INVALID_PARAMETER, &args![]);
    }
    first_of(e, vector).wrapping_add(index.wrapping_mul(4))
}

/// A word read as a signed integer (the same bits).
#[inline]
fn signed(value: u32) -> i32 {
    i32::from_ne_bytes(value.to_ne_bytes())
}

/// The low word of an integer, as the exe stores a `WORD`.
#[allow(clippy::cast_possible_truncation)]
#[inline]
fn low16(value: u32) -> u16 {
    value as u16
}

/// `_ftol2` of an x87 value (the crt family's), its low word.
fn ftol(e: &mut Engine, value: f64) -> i32 {
    let whole = typed_call!(crt::FAMILY, 0x00ec_62c0, crt::math::ftol2_sse(e, value));
    signed(crt::low_word(whole))
}

/// The size in bytes the array allocation asks `operator new` for: `count * 0x18 + 4`, all ones
/// when either step overflows 32 bits (`MUL` with `SETO`, then `ADD` with `SETC`).
fn array_bytes(count: u32) -> u32 {
    u32::try_from(u64::from(count) * 0x18)
        .unwrap_or(u32::MAX)
        .saturating_add(4)
}

/// Allocates the array of `count` empty 32-bit element vectors (0x18 bytes each, the count in the
/// word before the first one, constructed with `__ehvec_ctor`) and answers the address of the
/// first one, or zero when the allocation fails.
pub(crate) fn construct_vector_array(e: &mut Engine, count: u32) -> u32 {
    let block = e.call(OPERATOR_NEW, &args![array_bytes(count)]).u32();
    if block != 0 {
        e.mem.set_u32(block, count);
        e.call(
            EH_VECTOR_CONSTRUCT,
            &args![
                block.wrapping_add(4),
                0x18u32,
                count,
                WORD_DEFAULT_CONSTRUCT,
                WORD_DESTRUCTOR
            ],
        );
        block.wrapping_add(4)
    } else {
        0
    }
}

// Typed from 00b2ae60
/// `CTreeEngine::_scalar_deleting_destructor_` (Xbox PDB): destroys the engine and, when bit 0 of
/// `flags` is set, frees it. Returns `this`.
pub fn scalar_deleting_destructor(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    typed_call!(FAMILY, 0x00b2_ae90, destruct(e, this));
    if flags & 1 != 0 {
        e.call(OPERATOR_DELETE, &args![this]);
    }
    this
}

// Typed from 00b2ae90
/// The destructor of `CTreeEngine` (the engine map gives it no name): destroys the leaf info,
/// tidies the billboard leaf vector and frees its proxy, does the same for the branch info
/// vector, tidies the branch texture file name string, runs the `CIdvRandom` destructor and the
/// `CIdvCamera` base destructor.
pub fn destruct(e: &mut Engine, this: Ptr) {
    let t = this.addr();
    e.call(LEAF_INFO_DESTRUCT, &args![t.wrapping_add(LEAF_INFO)]);
    e.call(WORD_TIDY, &args![t.wrapping_add(BILLBOARD_LEAVES)]);
    let leaves_proxy = e.mem.u32(t.wrapping_add(BILLBOARD_LEAVES));
    e.call(OPERATOR_DELETE, &args![leaves_proxy]);
    e.call(WORD_TIDY, &args![t.wrapping_add(BRANCH_INFO)]);
    let infos_proxy = e.mem.u32(t.wrapping_add(BRANCH_INFO));
    e.call(OPERATOR_DELETE, &args![infos_proxy]);
    e.call(STRING_TIDY, &args![t.wrapping_add(0x24), 1u32, 0u32]);
    e.call(RANDOM_DESTRUCT, &args![t.wrapping_add(RANDOM)]);
    e.call(CAMERA_DESTRUCT, &args![this]);
}

// Typed from 00b2af80
/// `CTreeEngine::Compute` (Xbox PDB; the one stack argument is the step the leaf lod scale grows
/// by): sets the expand-last-level flag (set when the leaf lods are not parsed), makes the root
/// `CIdvBranch`, unless the leaf lods were parsed makes the array of leaf lod vectors, sets the
/// weight level marker, refills the static branch info list from `m_vBranchInfo` and points the
/// static leaf info at `m_sLeafInfo`. Then it seeds the random generator, draws the tree size from
/// `size - variance` to `size + variance`, seeds `srand` with the flare seed and, for a positive
/// size, scales the size and the used size of every leaf texture. It reseeds again, sets the
/// geometry's lod level count and strip counter, stores the seed in the static counter, computes
/// the branch tree, reduces the branches and leaves and, unless the leaf lods were parsed, builds
/// the leaf lods. Finally `srand(time(0))`.
pub fn compute(e: &mut Engine, this: Ptr, lod_step: f32) {
    let t = this.addr();
    let expand = u8::from(e.mem.u8(t.wrapping_add(PARSED_LEAF_LODS)) == 0);
    e.mem.set_u8(EXPAND_LAST_FLAG, expand);
    let block = e.call(OPERATOR_NEW, &args![0x50u32]).u32();
    let branch = if block != 0 {
        typed_call!(
            FAMILY,
            0x00b1_0dc0,
            super::branch::construct(e, Ptr::new(block), Ptr::new(0))
        )
        .addr()
    } else {
        0
    };
    e.mem.set_u32(t.wrapping_add(BRANCH), branch);
    if e.mem.u8(t.wrapping_add(PARSED_LEAF_LODS)) == 0 {
        let count = e.mem.u32(t.wrapping_add(LEAF_LOD_LEVELS));
        let array = construct_vector_array(e, count);
        e.mem.set_u32(t.wrapping_add(LEAF_LODS), array);
    }
    let level = e.mem.u32(t.wrapping_add(BRANCHES_WEIGHT_LEVEL));
    e.mem.set_u32(LEVEL_MARKER, level);
    typed_call!(
        FAMILY,
        0x00b3_2350,
        super::branch::clear_ints(e, Ptr::new(BRANCH_INFO_LIST))
    );
    e.mem.set_u32(LEAF_INFO_POINTER, t.wrapping_add(LEAF_INFO));
    let mut index = 0u32;
    while index < word_count(e, t.wrapping_add(BRANCH_INFO)) {
        let slot = word_slot(e, t.wrapping_add(BRANCH_INFO), index);
        let info = e.mem.u32(slot);
        e.with_stack(4, |e, copy| {
            e.mem.set_u32(copy.addr(), info);
            typed_call!(
                FAMILY,
                0x00b1_5390,
                super::branch::push_int(e, Ptr::new(BRANCH_INFO_LIST), copy)
            );
        });
        index += 1;
    }
    let seed = e.mem.u32(t.wrapping_add(SEED));
    e.call(RANDOM_RESEED, &args![t.wrapping_add(RANDOM), seed]);
    let size_bits = e.mem.u32(t.wrapping_add(SIZE));
    let variance_bits = e.mem.u32(t.wrapping_add(SIZE_VARIANCE));
    let high = x87_store32(x87_add(x87_load32(size_bits), x87_m32(variance_bits)));
    let low = x87_store32(x87_sub(x87_load32(size_bits), x87_m32(variance_bits)));
    let drawn = e
        .call(
            GET_UNIFORM,
            &args![
                t.wrapping_add(RANDOM),
                f32::from_bits(x87_quiet_bits(low)),
                f32::from_bits(x87_quiet_bits(high))
            ],
        )
        .f64();
    let tree_size = x87_store32(drawn);
    let flare_seed = e.mem.u32(t.wrapping_add(FLARE_SEED));
    e.call(SRAND, &args![flare_seed]);
    let size = f64::from(f32::from_bits(e.mem.u32(t.wrapping_add(SIZE))));
    if size > e.global::<f64>(ZERO_DOUBLE) {
        let mut texture = 0u32;
        while texture < vector_len(e, t.wrapping_add(LEAF_TEXTURES), 0x54) {
            if texture >= vector_len(e, t.wrapping_add(LEAF_TEXTURES), 0x54) {
                e.call(INVALID_PARAMETER, &args![]);
            }
            let element = texture
                .wrapping_mul(0x54)
                .wrapping_add(first_of(e, t.wrapping_add(LEAF_TEXTURES)));
            let size_bits = e.mem.u32(t.wrapping_add(SIZE));
            let scaled_x = x87_store32(x87_mul(
                x87_load32(size_bits),
                x87_m32(e.mem.u32(element.wrapping_add(0x3C))),
            ));
            e.mem
                .set_u32(element.wrapping_add(0x48), x87_quiet_bits(scaled_x));
            let scaled_y = x87_store32(x87_mul(
                x87_load32(size_bits),
                x87_m32(e.mem.u32(element.wrapping_add(0x40))),
            ));
            e.mem
                .set_u32(element.wrapping_add(0x4C), x87_quiet_bits(scaled_y));
            texture += 1;
        }
    }
    let seed = e.mem.u32(t.wrapping_add(SEED));
    e.call(RANDOM_RESEED, &args![t.wrapping_add(RANDOM), seed]);
    let geometry = e.mem.u32(t.wrapping_add(BRANCH_GEOMETRY));
    let lod_levels = e.mem.u32(t.wrapping_add(BRANCH_LOD_LEVELS)) & 0xffff;
    typed_call!(
        FAMILY,
        0x00b2_fb30,
        super::indexedgeometry::set_num_lod_levels(e, Ptr::new(geometry), low16(lod_levels))
    );
    let geometry = e.mem.u32(t.wrapping_add(BRANCH_GEOMETRY));
    typed_call!(
        FAMILY,
        0x00b3_06d0,
        super::indexedgeometry::reset_strip_counter(e, Ptr::new(geometry), 0)
    );
    let seed = e.mem.u32(t.wrapping_add(SEED));
    e.mem.set_u32(BRANCH_COUNTER, seed);
    e.with_stack(0x24, |e, matrix| {
        e.with_stack(0xC, |e, direction| {
            let identity = [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
            for (i, value) in identity.iter().enumerate() {
                e.mem.set_f32(
                    matrix.addr().wrapping_add(4 * u32::try_from(i).unwrap()),
                    *value,
                );
            }
            e.mem.set_f32(direction.addr(), 0.0);
            e.mem.set_f32(direction.addr().wrapping_add(4), 0.0);
            e.mem.set_f32(direction.addr().wrapping_add(8), 1.0);
            let minus_one = x87_quiet(e.global::<f32>(MINUS_ONE_FLOAT));
            let seed = e.mem.u32(t.wrapping_add(SEED));
            let geometry = e.mem.u32(t.wrapping_add(BRANCH_GEOMETRY));
            let branch = e.mem.u32(t.wrapping_add(BRANCH));
            typed_call!(
                FAMILY,
                0x00b1_1050,
                super::branch::compute(
                    e,
                    Ptr::new(branch),
                    signed(seed),
                    f32::from_bits(x87_quiet_bits(tree_size)),
                    0,
                    Ptr::new(t.wrapping_add(4)),
                    0.0f32,
                    0.0f32,
                    matrix,
                    direction,
                    Ptr::new(geometry),
                    Ptr::new(t.wrapping_add(BILLBOARD_LEAVES)),
                    1.0f32,
                    signed(seed),
                    minus_one
                )
            );
        });
    });
    typed_call!(FAMILY, 0x00b2_c130, reduce(e, this));
    if e.mem.u8(t.wrapping_add(PARSED_LEAF_LODS)) == 0 {
        typed_call!(
            FAMILY,
            0x00b2_c890,
            build_leaf_lods(e, this, x87_quiet(lod_step))
        );
    }
    let now = e.call(TIME64, &args![0u32]).u32();
    e.call(SRAND, &args![now]);
}

// Typed from 00b2b490
/// `std::vector<CBillboardLeaf *>::_vector_deleting_destructor_` (Xbox PDB name; the body is the
/// vector deleting destructor of the 0x18-byte `std::vector` of 32-bit elements): with bit 1 of
/// `flags` set `this` is the first of an array whose count is the word before it, so each element
/// is destroyed (`__ehvec_dtor`, 0x18 bytes each) and, with bit 0 also set, the block is freed;
/// the answer is the array start. Without bit 1 the one vector is tidied, its proxy freed and,
/// with bit 0, the vector itself. Returns the (adjusted) pointer.
pub fn vector_deleting_destructor(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    let v = this.addr();
    if flags & 2 != 0 {
        let count = e.mem.u32(v.wrapping_sub(4));
        e.call(
            EH_VECTOR_DESTRUCT,
            &args![this, 0x18u32, count, WORD_DESTRUCTOR],
        );
        if flags & 1 != 0 {
            e.call(OPERATOR_DELETE, &args![v.wrapping_sub(4)]);
        }
        Ptr::new(v.wrapping_sub(4))
    } else {
        e.call(WORD_TIDY, &args![this]);
        let proxy = e.mem.u32(v);
        e.call(OPERATOR_DELETE, &args![proxy]);
        if flags & 1 != 0 {
            e.call(OPERATOR_DELETE, &args![this]);
        }
        this
    }
}

// Typed from 00b2b940
/// `CTreeEngine::FreeTransientData` (Xbox PDB): when the transient data is intact, destroys and
/// frees the root branch and clears the pointer; for each leaf lod level (when the leaf lod array
/// exists) deletes every billboard leaf through its virtual destructor (slot 0 with flag 1), nulls
/// the entries and clears the vector; then deletes the leaf lod array (with flags 3) and clears
/// its pointer, destroys and frees every branch info, nulls the entries, clears `m_vBranchInfo`
/// and clears the flag.
pub fn free_transient_data(e: &mut Engine, this: Ptr) {
    let t = this.addr();
    if e.mem.u8(t.wrapping_add(TRANSIENT_DATA_INTACT)) == 0 {
        return;
    }
    let branch = e.mem.u32(t.wrapping_add(BRANCH));
    if branch != 0 {
        typed_call!(
            FAMILY,
            0x00b1_0e90,
            super::branch::destruct(e, Ptr::new(branch))
        );
        e.call(OPERATOR_DELETE, &args![branch]);
    }
    e.mem.set_u32(t.wrapping_add(BRANCH), 0);
    let mut level = 0i32;
    while level < e.mem.i32(t.wrapping_add(LEAF_LOD_LEVELS)) {
        if e.mem.u32(t.wrapping_add(LEAF_LODS)) != 0 {
            let mut leaf_index = 0u32;
            loop {
                let list = (level as u32)
                    .wrapping_mul(0x18)
                    .wrapping_add(e.mem.u32(t.wrapping_add(LEAF_LODS)));
                if leaf_index >= word_count(e, list) {
                    break;
                }
                let slot = word_slot(e, list, leaf_index);
                let leaf = e.mem.u32(slot);
                if leaf != 0 {
                    e.vcall(leaf, 0, &args![1u32]);
                }
                let list = (level as u32)
                    .wrapping_mul(0x18)
                    .wrapping_add(e.mem.u32(t.wrapping_add(LEAF_LODS)));
                let slot = word_slot(e, list, leaf_index);
                e.mem.set_u32(slot, 0);
                leaf_index += 1;
            }
            let list = (level as u32)
                .wrapping_mul(0x18)
                .wrapping_add(e.mem.u32(t.wrapping_add(LEAF_LODS)));
            typed_call!(
                FAMILY,
                0x00b3_2350,
                super::branch::clear_ints(e, Ptr::new(list))
            );
        }
        level += 1;
    }
    let array = e.mem.u32(t.wrapping_add(LEAF_LODS));
    if array != 0 {
        typed_call!(
            FAMILY,
            0x00b2_b490,
            vector_deleting_destructor(e, Ptr::new(array), 3)
        );
    }
    e.mem.set_u32(t.wrapping_add(LEAF_LODS), 0);
    let mut info_index = 0u32;
    while info_index < word_count(e, t.wrapping_add(BRANCH_INFO)) {
        let slot = word_slot(e, t.wrapping_add(BRANCH_INFO), info_index);
        let info = e.mem.u32(slot);
        if info != 0 {
            e.call(BRANCH_INFO_DESTRUCT, &args![info]);
            e.call(OPERATOR_DELETE, &args![info]);
        }
        let slot = word_slot(e, t.wrapping_add(BRANCH_INFO), info_index);
        e.mem.set_u32(slot, 0);
        info_index += 1;
    }
    typed_call!(
        FAMILY,
        0x00b3_2350,
        super::branch::clear_ints(e, Ptr::new(t.wrapping_add(BRANCH_INFO)))
    );
    e.mem.set_u8(t.wrapping_add(TRANSIENT_DATA_INTACT), 0);
}

// Typed from 00b2bc70
/// A wind strength setter of `CTreeEngine` (the engine map gives it no name): stores the strength
/// in `m_sWindInfo.m_fStrength` (`+0x124`) and sets the leaf oscillation vector (`+0x118`):
/// `x = -(c1 * strength * leafFactors.x)`, `y = c1 * strength * leafFactors.x` (both from the
/// constant at `010a5668`) and `z = c0 * strength * leafFactors.y` (the constant at `010a5664`);
/// the sign flip is the x87 `FCHS` of the stored product.
pub fn set_wind_strength(e: &mut Engine, this: Ptr, strength: f32) {
    let t = this.addr();
    let strength_bits = strength.to_bits();
    e.mem
        .set_u32(t.wrapping_add(WIND_STRENGTH), x87_quiet_bits(strength_bits));
    let scale = x87_load32(e.mem.u32(WIND_SCALE_FIRST));
    let z = x87_store32(x87_mul(
        x87_mul(scale, x87_m32(strength_bits)),
        x87_m32(e.mem.u32(t.wrapping_add(WIND_LEAF_FACTOR_Y))),
    ));
    let scale = x87_load32(e.mem.u32(WIND_SCALE_SECOND));
    let y = x87_store32(x87_mul(
        x87_mul(scale, x87_m32(strength_bits)),
        x87_m32(e.mem.u32(t.wrapping_add(WIND_LEAF_FACTOR_X))),
    ));
    e.mem.set_u32(
        t.wrapping_add(WIND_OSCILLATION_X),
        x87_quiet_bits(y) ^ 0x8000_0000,
    );
    e.mem
        .set_u32(t.wrapping_add(WIND_OSCILLATION_Y), x87_quiet_bits(y));
    e.mem
        .set_u32(t.wrapping_add(WIND_OSCILLATION_Z), x87_quiet_bits(z));
}

// Typed from 00b2bcf0
/// The getter matching `CTreeEngine::SetSize` (the engine map gives it no name): writes the tree
/// size (`+0x4C`) to `size` and the size variance (`+0x50`) to `variance`, copying the floats
/// through the x87 stack.
pub fn size_outputs(e: &mut Engine, this: Ptr, size: Ptr, variance: Ptr) {
    let t = this.addr();
    let size_bits = x87_quiet_bits(e.mem.u32(t.wrapping_add(SIZE)));
    e.mem.set_u32(size.addr(), size_bits);
    let variance_bits = x87_quiet_bits(e.mem.u32(t.wrapping_add(SIZE_VARIANCE)));
    e.mem.set_u32(variance.addr(), variance_bits);
}

// Typed from 00b2bd20
/// `CTreeEngine::SetSize` (Xbox PDB): stores the tree size (`+0x4C`) and the size variance
/// (`+0x50`), copying the floats through the x87 stack.
pub fn set_size(e: &mut Engine, this: Ptr, size: f32, variance: f32) {
    let t = this.addr();
    e.mem
        .set_u32(t.wrapping_add(SIZE), x87_quiet_bits(size.to_bits()));
    e.mem.set_u32(
        t.wrapping_add(SIZE_VARIANCE),
        x87_quiet_bits(variance.to_bits()),
    );
}

// Typed from 00b2bdc0
/// The setter of the lod distances of `CTreeEngine` (the engine map gives it no name): the first
/// argument becomes the near distance (`+0x44`), the second the far distance (`+0x40`), copied
/// through the x87 stack.
pub fn set_lod_distances(e: &mut Engine, this: Ptr, near: f32, far: f32) {
    let t = this.addr();
    e.mem
        .set_u32(t.wrapping_add(0x44), x87_quiet_bits(near.to_bits()));
    e.mem
        .set_u32(t.wrapping_add(0x40), x87_quiet_bits(far.to_bits()));
}

// Typed from 00b2c0c0
/// `CTreeEngine::SetSeed` (Xbox PDB): a seed of 0 draws one (the generator reseeded with -1, then
/// a uniform float between the constants at `010162c0` and `0108cb00`, truncated with `_ftol2`)
/// into `m_nSeed` (`+0x48`); 1 leaves it unchanged; any other value is stored.
pub fn set_seed(e: &mut Engine, this: Ptr, seed: u32) {
    let t = this.addr();
    if seed == 0 {
        e.call(
            RANDOM_RESEED,
            &args![t.wrapping_add(RANDOM), 0xffff_ffffu32],
        );
        let high = x87_quiet(e.global::<f32>(SEED_HIGH_FLOAT));
        let low = x87_quiet(e.global::<f32>(SEED_LOW_FLOAT));
        let drawn = e
            .call(GET_UNIFORM, &args![t.wrapping_add(RANDOM), low, high])
            .f64();
        let drawn = ftol(e, drawn);
        e.mem.set_i32(t.wrapping_add(SEED), drawn);
    } else if seed != 1 {
        e.mem.set_u32(t.wrapping_add(SEED), seed);
    }
}

// Typed from 00b2c130
/// The branch and leaf reduction of `CTreeEngine::Compute` (the engine map gives it no name).
/// Collects the branches under the root (when the geometry holds at least one triangle's worth of
/// the 16-bit count `(last - first) / 3` of its `+0x88` vector) into a vector, sums their volumes
/// (`+0x30`) and finds the largest. Then every branch whose volume is above `largest * (1 -
/// m_fLargeBranchPercent)` is moved to a second vector (and erased from the first), while each
/// other branch gets the reduction volume `max(0, (1 - r) * volume + r * largest)` (`+0x34`) for
/// `r` a random draw below `m_fBranchReductionFuzziness`. The moved branches are put back at the
/// front of the first vector. Finally for each branch lod level, the lod's share of the total
/// volume selects how many leading branches are placed in the level, after the geometry's strip
/// counter is reset; an empty first level is filled with the empty level fill.
pub fn reduce(e: &mut Engine, this: Ptr) {
    let t = this.addr();
    e.with_stack(0x18, |e, branches| {
        e.with_stack(0x18, |e, moved| {
            e.with_stack(8, |e, random| {
                let a = branches.addr();
                let b = moved.addr();
                let r = random.addr();
                e.call(WORD_DEFAULT_CONSTRUCT, &args![branches]);
                if e.mem.u32(t.wrapping_add(BRANCH)) != 0 {
                    let geometry = e.mem.u32(t.wrapping_add(BRANCH_GEOMETRY));
                    let triangles = (last_of(e, geometry.wrapping_add(0x88))
                        .wrapping_sub(first_of(e, geometry.wrapping_add(0x88)))
                        as i32
                        >> 2) as u32
                        / 3;
                    if low16(triangles) != 0 {
                        let root = e.mem.u32(t.wrapping_add(BRANCH));
                        typed_call!(
                            FAMILY,
                            0x00b1_3820,
                            super::branch::collect_branches(e, Ptr::new(root), branches)
                        );
                    }
                }
                let mut total = 0u32;
                let mut largest = 0u32;
                let mut index = 0u32;
                while index < word_count(e, a) {
                    let slot = word_slot(e, a, index);
                    let branch = e.mem.u32(slot);
                    let volume = x87_quiet_bits(e.mem.u32(branch.wrapping_add(0x30)));
                    total = x87_store32(x87_add(x87_load32(total), x87_m32(volume)));
                    if f64::from(f32::from_bits(largest)) < f64::from(f32::from_bits(volume)) {
                        largest = x87_quiet_bits(volume);
                    }
                    index += 1;
                }
                e.call(RANDOM_CONSTRUCT, &args![random]);
                let fuzz_complement = x87_store32(x87_sub(
                    1.0,
                    x87_load32(e.mem.u32(t.wrapping_add(LARGE_BRANCH_PERCENT))),
                ));
                e.call(WORD_DEFAULT_CONSTRUCT, &args![moved]);
                let mut index = 0u32;
                while index < word_count(e, a) {
                    let slot = word_slot(e, a, index);
                    let branch = e.mem.u32(slot);
                    let volume =
                        x87_quiet_bits(x87_quiet_bits(e.mem.u32(branch.wrapping_add(0x30))));
                    let limit = x87_mul(x87_load32(largest), x87_m32(fuzz_complement));
                    if f64::from(f32::from_bits(volume)) > limit {
                        let slot = word_slot(e, a, index);
                        typed_call!(
                            FAMILY,
                            0x00b1_5390,
                            super::branch::push_int(e, moved, Ptr::new(slot))
                        );
                        let begin = first_of(e, a);
                        let (proxy, position) = e.with_stack(8, |e, iterator| {
                            typed_call!(
                                FAMILY,
                                0x00b4_2980,
                                super::frond_g::const_iterator(e, iterator, begin, branches)
                            );
                            e.call(ADVANCE_ITERATOR, &args![iterator, index]);
                            (
                                e.mem.u32(iterator.addr()),
                                e.mem.u32(iterator.addr().wrapping_add(4)),
                            )
                        });
                        e.with_stack(8, |e, out| {
                            e.call(ERASE_ONE, &args![branches, out, proxy, position]);
                        });
                        index = index.wrapping_sub(1);
                    } else {
                        let fuzziness =
                            x87_quiet(e.mem.f32(t.wrapping_add(BRANCH_REDUCTION_FUZZINESS)));
                        let drawn = e.call(GET_UNIFORM, &args![r, 0.0f32, fuzziness]).f64();
                        let u = x87_store32(drawn);
                        let w = x87_store32(x87_sub(1.0, x87_load32(u)));
                        let blended = x87_store32(x87_add(
                            x87_mul(x87_load32(w), x87_m32(volume)),
                            x87_mul(x87_load32(u), x87_m32(largest)),
                        ));
                        let blended_value = f64::from(f32::from_bits(blended));
                        let clamped = if 0.0 <= blended_value || blended_value.is_nan() {
                            blended
                        } else {
                            0.0f32.to_bits()
                        };
                        let clamped = x87_quiet_bits(clamped);
                        let slot = word_slot(e, a, index);
                        let branch = e.mem.u32(slot);
                        e.mem
                            .set_u32(branch.wrapping_add(0x34), x87_quiet_bits(clamped));
                    }
                    index = index.wrapping_add(1);
                }
                typed_call!(
                    FAMILY,
                    0x00b1_38c0,
                    super::branch::whole_int_range(e, branches)
                );
                typed_call!(
                    FAMILY,
                    0x00b1_38c0,
                    super::branch::whole_int_range(e, moved)
                );
                let mut pending = 0u32;
                while pending < word_count(e, b) {
                    let begin = first_of(e, a);
                    let (proxy, position) = e.with_stack(8, |e, iterator| {
                        typed_call!(
                            FAMILY,
                            0x00b4_2980,
                            super::frond_g::const_iterator(e, iterator, begin, branches)
                        );
                        (
                            e.mem.u32(iterator.addr()),
                            e.mem.u32(iterator.addr().wrapping_add(4)),
                        )
                    });
                    let slot = word_slot(e, b, pending);
                    e.with_stack(8, |e, out| {
                        e.call(
                            WORD_INSERT_ONE,
                            &args![branches, out, proxy, position, slot],
                        );
                    });
                    pending += 1;
                }
                let levels = e.mem.u32(t.wrapping_add(BRANCH_LOD_LEVELS));
                let mut level = 0u32;
                while level < levels {
                    if level == 0 {
                        let geometry = e.mem.u32(t.wrapping_add(BRANCH_GEOMETRY));
                        e.call(GEOMETRY_PREPARE_LEVEL, &args![geometry, 0u32]);
                    }
                    let factor = if (levels as i32) < 2 {
                        1.0f32.to_bits()
                    } else {
                        let low = e.mem.u32(t.wrapping_add(MAX_BRANCH_VOLUME_PERCENT));
                        let ratio = x87_store32(x87_div(
                            f64::from(level),
                            f64::from(signed(levels.wrapping_sub(1))),
                        ));
                        let span = x87_sub(
                            x87_m32(e.mem.u32(t.wrapping_add(MIN_BRANCH_VOLUME_PERCENT))),
                            x87_load32(low),
                        );
                        x87_store32(x87_add(x87_mul(x87_load32(ratio), span), x87_load32(low)))
                    };
                    let share = x87_quiet_bits(factor);
                    let target = x87_store32(x87_mul(x87_load32(share), x87_m32(total)));
                    let mut count = 0i32;
                    let mut accumulated = 0u32;
                    let mut taken = 0u32;
                    while taken < word_count(e, a)
                        && f64::from(f32::from_bits(accumulated))
                            < f64::from(f32::from_bits(target))
                    {
                        let slot = word_slot(e, a, taken);
                        let branch = e.mem.u32(slot);
                        let volume = x87_quiet_bits(e.mem.u32(branch.wrapping_add(0x30)));
                        accumulated =
                            x87_store32(x87_add(x87_load32(accumulated), x87_m32(volume)));
                        count += 1;
                        taken += 1;
                    }
                    let geometry = e.mem.u32(t.wrapping_add(BRANCH_GEOMETRY));
                    typed_call!(
                        FAMILY,
                        0x00b3_06d0,
                        super::indexedgeometry::reset_strip_counter(
                            e,
                            Ptr::new(geometry),
                            low16(level)
                        )
                    );
                    if level == 0 && count == 0 {
                        let geometry = e.mem.u32(t.wrapping_add(BRANCH_GEOMETRY));
                        typed_call!(
                            FAMILY,
                            0x00b2_fdc0,
                            super::indexedgeometry::add_strip(e, Ptr::new(geometry), 0, 0, 0)
                        );
                    } else {
                        let mut placed = 0i32;
                        while placed < count {
                            let slot = word_slot(e, a, placed as u32);
                            let branch = e.mem.u32(slot);
                            let geometry = e.mem.u32(t.wrapping_add(BRANCH_GEOMETRY));
                            typed_call!(
                                FAMILY,
                                0x00b1_35a0,
                                super::branch::build_strips(
                                    e,
                                    Ptr::new(branch),
                                    low16(level),
                                    Ptr::new(geometry)
                                )
                            );
                            placed += 1;
                        }
                    }
                    level += 1;
                }
                e.call(WORD_TIDY, &args![moved]);
                let moved_proxy = e.mem.u32(b);
                e.call(OPERATOR_DELETE, &args![moved_proxy]);
                e.call(RANDOM_DESTRUCT, &args![random]);
                e.call(WORD_TIDY, &args![branches]);
                let branches_proxy = e.mem.u32(a);
                e.call(OPERATOR_DELETE, &args![branches_proxy]);
            });
        });
    });
}

// Typed from 00b2c890
/// The leaf lod builder of `CTreeEngine::Compute` (the engine map gives it no name; the one stack
/// argument is the lod step): finds the largest leaf size (the larger of each leaf texture's used
/// size `+0x48`, `+0x4C`, times the leaf info's spacing tolerance `+0xBC`; 10 when none is found,
/// the value stays -1). Then, when the leaf lod array exists, copies the billboard leaves into its
/// first vector and for each further lod level builds a leaf reducer from the leaf info and `1 +
/// level * step`, the leaf reduction percentage (`+0xFC`) and the largest size times the constant
/// at `01020758`, applies it to a copy of the previous level's vector and assigns the result to
/// the level's vector.
pub fn build_leaf_lods(e: &mut Engine, this: Ptr, lod_step: f32) {
    let t = this.addr();
    let mut largest = x87_quiet_bits(e.mem.u32(MINUS_ONE_FLOAT));
    let mut index = 0u32;
    while index < vector_len(e, t.wrapping_add(LEAF_TEXTURES), 0x54) {
        if index >= vector_len(e, t.wrapping_add(LEAF_TEXTURES), 0x54) {
            e.call(INVALID_PARAMETER, &args![]);
        }
        let element = index
            .wrapping_mul(0x54)
            .wrapping_add(first_of(e, t.wrapping_add(LEAF_TEXTURES)));
        let width = e.mem.u32(element.wrapping_add(0x48));
        let height = e.mem.u32(element.wrapping_add(0x4C));
        let chosen = if f64::from(f32::from_bits(height)) < f64::from(f32::from_bits(width)) {
            width
        } else {
            height
        };
        let chosen = x87_quiet_bits(x87_quiet_bits(chosen));
        let product = x87_mul(
            x87_load32(chosen),
            x87_m32(e.mem.u32(t.wrapping_add(LEAF_SPACING_TOLERANCE))),
        );
        if f64::from(f32::from_bits(largest)) < product {
            largest = x87_store32(product);
        }
        index += 1;
    }
    if f64::from(f32::from_bits(largest)) == e.global::<f64>(MINUS_ONE_DOUBLE) {
        largest = x87_quiet_bits(e.mem.u32(TEN_FLOAT));
    }
    if e.mem.u32(t.wrapping_add(LEAF_LODS)) != 0 {
        let lods = e.mem.u32(t.wrapping_add(LEAF_LODS));
        e.call(WORD_ASSIGN, &args![lods, t.wrapping_add(BILLBOARD_LEAVES)]);
        let mut level = 1i32;
        while level < e.mem.i32(t.wrapping_add(LEAF_LOD_LEVELS)) {
            let step_bits = lod_step.to_bits();
            let level_scale =
                x87_store32(x87_add(x87_mul(f64::from(level), x87_m32(step_bits)), 1.0));
            let reduction = x87_quiet_bits(e.mem.u32(t.wrapping_add(LEAF_REDUCTION_PERCENTAGE)));
            let scaled_size = x87_store32(x87_mul(
                x87_load32(largest),
                e.global::<f64>(LOD_SCALE_DOUBLE),
            ));
            e.with_stack(0x28, |e, reducer| {
                e.call(
                    LEAF_REDUCER_CONSTRUCT,
                    &args![
                        reducer,
                        t.wrapping_add(LEAF_INFO),
                        f32::from_bits(x87_quiet_bits(scaled_size)),
                        f32::from_bits(reduction),
                        f32::from_bits(x87_quiet_bits(level_scale))
                    ],
                );
                e.with_stack(0x18, |e, previous| {
                    let source = ((level - 1) as u32)
                        .wrapping_mul(0x18)
                        .wrapping_add(e.mem.u32(t.wrapping_add(LEAF_LODS)));
                    e.call(LEAF_VECTOR_COPY, &args![previous, source]);
                    e.with_stack(0x18, |e, result| {
                        let words = [
                            e.mem.u32(previous.addr()),
                            e.mem.u32(previous.addr().wrapping_add(4)),
                            e.mem.u32(previous.addr().wrapping_add(8)),
                            e.mem.u32(previous.addr().wrapping_add(0xC)),
                            e.mem.u32(previous.addr().wrapping_add(0x10)),
                            e.mem.u32(previous.addr().wrapping_add(0x14)),
                        ];
                        let produced = e
                            .call(
                                LEAF_REDUCER_APPLY,
                                &args![
                                    reducer, result, words[0], words[1], words[2], words[3],
                                    words[4], words[5]
                                ],
                            )
                            .u32();
                        let target = (level as u32)
                            .wrapping_mul(0x18)
                            .wrapping_add(e.mem.u32(t.wrapping_add(LEAF_LODS)));
                        e.call(WORD_ASSIGN, &args![target, produced]);
                        e.call(WORD_TIDY, &args![result]);
                        let result_proxy = e.mem.u32(result.addr());
                        e.call(OPERATOR_DELETE, &args![result_proxy]);
                    });
                });
                typed_call!(FAMILY, 0x00b2_e1b0, tidy_8_byte_vector(e, reducer));
                let reducer_proxy = e.mem.u32(reducer.addr());
                e.call(OPERATOR_DELETE, &args![reducer_proxy]);
            });
            level += 1;
        }
    }
}

// Typed from 00b2cb50
/// The destructor of a vector of 8-byte elements (the engine map gives it no name): tidies it and
/// frees its proxy block.
pub fn vector_8_byte_destruct(e: &mut Engine, this: Ptr) {
    typed_call!(FAMILY, 0x00b2_e1b0, tidy_8_byte_vector(e, this));
    let proxy = e.mem.u32(this.addr());
    e.call(OPERATOR_DELETE, &args![proxy]);
}

// Typed from 00b2e1b0
/// The tidy of a vector of 8-byte elements (the engine map gives it no name): with storage, walks
/// the elements (nothing to destroy) and frees the block, then zeroes the first, last and end
/// pointers. (The element count the exe also computes is not used.)
pub fn tidy_8_byte_vector(e: &mut Engine, this: Ptr) {
    let v = this.addr();
    if first_of(e, v) != 0 {
        let mut cursor = first_of(e, v);
        while cursor != last_of(e, v) {
            cursor = cursor.wrapping_add(8);
        }
        let block = first_of(e, v);
        e.call(OPERATOR_DELETE, &args![block]);
    }
    e.mem.set_u32(v.wrapping_add(VECTOR_FIRST), 0);
    e.mem.set_u32(v.wrapping_add(VECTOR_LAST), 0);
    e.mem.set_u32(v.wrapping_add(VECTOR_END), 0);
}
