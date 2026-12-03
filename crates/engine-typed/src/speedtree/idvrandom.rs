//! The Xbox PDB unit `SpeedTree/idvrandom`, native: IDV's random-number front end for SpeedTree.
//! `CIdvRandom` seeds the shared `Uniform` generator (`011f8ebc`, [`super::random`]) from the clock
//! and draws uniform floats from it, and the base `Random` and `Uniform` classes' small virtual
//! functions live here too.
//!
//! **Threads.** The tree loaders and the main thread both draw from the generator
//! ([`engine_core::typed::Threads::Both`], see [`super`]). **Floats.** Each step keeps the
//! translation's x87 sequencing: the helpers (`x87_quiet`, `x87_mul`, ...) where the translation
//! uses them, so every operation rounds at the running thread's precision, and a float the exe
//! copies through the x87 is quieted as the x87 quiets it.

use super::{random, FAMILY};
use crate::crt;
use engine_core::prelude::*;

/// `__time64(0)` (LIBCMT, `cdecl`; the code keeps the low word of the 64-bit result).
const TIME64: u32 = 0x00ec_adda;
/// `operator delete(pointer)` (`cdecl`).
const OPERATOR_DELETE: u32 = 0x0040_1030;
/// Byte flag: the shared generator has been seeded.
const SEEDED: u32 = 0x011f_8eb8;
/// The shared generator object `CIdvRandom::GetUniform` draws from.
const SHARED_RANDOM: u32 = 0x011f_8ebc;
/// `2147483648.0f`: the upper end of the range `Reseed` draws its time seed from.
const SEED_RANGE_END: u32 = 0x0107_dd24;
/// `0.5f`: `Random::Mean`.
const MEAN: u32 = 0x0101_6248;
/// `1/12 = 0.0833333f` (`3daaaaab`): `Random::Variance`.
const VARIANCE: u32 = 0x010a_58ec;
/// `0.0` (`double`): `Uniform::Density`'s lower bound.
const ZERO: u32 = 0x0101_2060;
/// `1.0` (`double`): `Uniform::Density`'s upper bound.
const ONE: u32 = 0x0101_2070;
/// The `Random` vtable (RTTI `.?AVRandom@@`).
const RANDOM_VTABLE: u32 = 0x010a_58c8;

// Typed from 00b3f100
/// `CIdvRandom::CIdvRandom` (Xbox PDB): seeds the shared generator from the clock the first time
/// any `CIdvRandom` is made. Returns `this`.
pub fn cidv_random_constructor(e: &mut Engine, this: Ptr) -> Ptr {
    if e.global::<u8>(SEEDED) == 0 {
        typed_call!(FAMILY, 0x00b3_f160, cidv_random_reseed(e, this, -1));
    }
    this
}

// Typed from 00b3f130
/// `CIdvRandom::GetUniform` (Xbox PDB): a uniform `float` in `[from, to)`,
/// `Next() * (to - from) + from` from the shared generator. `this` is not read.
#[allow(clippy::cast_possible_truncation)] // the exe's float store
pub fn cidv_random_get_uniform(e: &mut Engine, _this: Ptr, from: f32, to: f32) -> f32 {
    // `(to - from)` is stored as a `double` before `Next` is called.
    let span = to as f64 - from as f64;
    let next = f64::from(typed_call!(
        FAMILY,
        0x00b4_33a0,
        random::random_next(e, Ptr::new(SHARED_RANDOM))
    ));
    (next * span + from as f64) as f32
}

// Typed from 00b3f160
/// `CIdvRandom::Reseed` (Xbox PDB): seed -1 seeds from the clock; any other value (at least 1) is
/// the integer seed. For -1, a random number in `[0, 2^31)` from the generator already running
/// (`12345` when it was never seeded) and the clock's low word are divided, smaller by larger, into
/// a seed in (0, 1] for `Random::Set`. Marks the generator seeded.
pub fn cidv_random_reseed(e: &mut Engine, this: Ptr, seed: i32) {
    if seed == -1 {
        let mut previous = 0x3039;
        if e.global::<u8>(SEEDED) != 0 {
            let end = x87_quiet(e.global::<f32>(SEED_RANGE_END));
            let draw = typed_call!(
                FAMILY,
                0x00b3_f130,
                cidv_random_get_uniform(e, this, 0.0, end)
            );
            let whole = typed_call!(
                crt::FAMILY,
                0x00ec_62c0,
                crt::math::ftol2_sse(e, draw as f64)
            );
            previous = crt::signed(crt::low_word(whole));
        }
        let now = e.call(TIME64, &args![0u32]).i32();
        if previous > now {
            let ratio = now as f64 / previous as f64;
            typed_call!(FAMILY, 0x00b4_3510, random::random_set(e, ratio));
        } else {
            let ratio = previous as f64 / now as f64;
            typed_call!(FAMILY, 0x00b4_3510, random::random_set(e, ratio));
        }
    } else {
        let seed = if seed <= 1 { 1 } else { seed };
        typed_call!(FAMILY, 0x00b4_35f0, random::random_set_long(e, seed));
    }
    e.set_global(SEEDED, 1u8);
}

// Typed from 00b3f210
/// `Random::Mean` (Xbox PDB): writes the pair (0.5, 0) to `result` and returns it.
pub fn random_mean(e: &mut Engine, _this: Ptr, result: Ptr) -> Ptr {
    e.mem.set_u32(result.addr() + 4, 0);
    let mean = x87_quiet(e.global::<f32>(MEAN));
    e.mem.set_f32(result.addr(), mean);
    result
}

// Typed from 00b3f240
/// `Random::Variance` (Xbox PDB): writes the pair (1/12, 0) to `result` and returns it.
pub fn random_variance(e: &mut Engine, _this: Ptr, result: Ptr) -> Ptr {
    e.mem.set_u32(result.addr() + 4, 0);
    let variance = x87_quiet(e.global::<f32>(VARIANCE));
    e.mem.set_f32(result.addr(), variance);
    result
}

// Typed from 00b3f270
/// A virtual function that answers 1 (unnamed in the engine map; it sits in the `Random` vtable
/// region of this unit).
pub fn fn_00b3f270(_e: &mut Engine, _this: Ptr) -> u32 {
    1
}

// Typed from 00b3f280
/// `Uniform::Next` (Xbox PDB): `Random::Next`, whose result stays in ST0.
pub fn uniform_next(e: &mut Engine, this: Ptr) -> f64 {
    f64::from(typed_call!(
        FAMILY,
        0x00b4_33a0,
        random::random_next(e, this)
    ))
}

// Typed from 00b3f2a0
/// `Uniform::Density` (Xbox PDB): 1.0 on `[0, 1]`, 0.0 outside it. NaN is not outside (both
/// compares fail), so it answers 1.0.
pub fn uniform_density(e: &mut Engine, _this: Ptr, x: f32) -> f32 {
    let zero: f64 = e.global(ZERO);
    let one: f64 = e.global(ONE);
    if (x as f64) < zero || x as f64 > one {
        0.0
    } else {
        1.0
    }
}

// Typed from 00b3f2e0
/// `Random::scalar deleting destructor` (Xbox PDB): sets the `Random` vtable, then `operator
/// delete` when bit 0 of `flags` is set. Returns `this`.
pub fn random_scalar_deleting_destructor(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    e.mem.set_u32(this.addr(), RANDOM_VTABLE);
    if flags & 1 != 0 {
        e.call(OPERATOR_DELETE, &args![this]);
    }
    this
}

/// This unit's typed functions, by exe address.
#[rustfmt::skip]
pub fn funcs() -> Vec<(u32, AbiFn)> {
    vec![
        entry!(0x00b3_f100, cidv_random_constructor(Ptr) -> Ptr),
        entry!(0x00b3_f130, cidv_random_get_uniform(Ptr, f32, f32) -> f32),
        entry!(0x00b3_f160, cidv_random_reseed(Ptr, i32)),
        entry!(0x00b3_f210, random_mean(Ptr, Ptr) -> Ptr),
        entry!(0x00b3_f240, random_variance(Ptr, Ptr) -> Ptr),
        entry!(0x00b3_f270, fn_00b3f270(Ptr) -> u32),
        entry!(0x00b3_f280, uniform_next(Ptr) -> f64),
        entry!(0x00b3_f2a0, uniform_density(Ptr, f32) -> f32),
        entry!(0x00b3_f2e0, random_scalar_deleting_destructor(Ptr, u32) -> Ptr),
    ]
}
