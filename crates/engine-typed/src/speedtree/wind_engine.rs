//! SpeedTree's wind engine (`CWindEngine`, Xbox PDB), native: its constructor and the two
//! setters that turn a wind strength or a wind info into the leaf frequency, the leaf throw and
//! the time frequency shift.
//!
//! **Threads.** The wind engine is built and updated with the tree's geometry, on the loaders'
//! task threads and on main (see [`super`]): [`engine_core::typed::Threads::Both`].
//!
//! **Floats.** Each x87 step is computed at the running thread's precision through
//! engine-core's x87 helpers, in the exe's order, and stored as a float where the exe stores
//! one. A float copied through the x87 stack is quieted as the x87 quiets it.
//!
//! `CWindEngine` is 0x44 bytes: the time shift at `+0`, the strength at `+4`, the methods at
//! `+8`, `+0xC`, `+0x10`, the rocking byte at `+0x14`, the leaf factors at `+0x18`/`+0x1C`, the
//! frequency at `+0x20`, the throw at `+0x24`, the starting matrix at `+0x28`, the matrix span
//! at `+0x2C`, the leaf-angle count at `+0x30`, the rocking angles at `+0x34`, the rustle
//! angles at `+0x38` and the speed scalars at `+0x3C`/`+0x40`.

use engine_core::ptr::Ptr;
use engine_core::x87::{
    x87_add, x87_load32, x87_m32, x87_mul, x87_quiet_bits, x87_store32, x87_sub,
};
use engine_core::Engine;

/// The statics and constants of `CWindEngine` (Xbox PDB names, the addresses matched by their
/// uses): `m_fTime` (`011f8d80`, a `float`) and the two `float` constants the leaf angle
/// computations scale by (`010a5784` and `010a5788`).
const WIND_TIME: u32 = 0x011f_8d80;
const LEAF_FREQUENCY_SCALE: u32 = 0x010a_5784;
const LEAF_THROW_SCALE: u32 = 0x010a_5788;
/// The `float` the wind strength starts at (`0101622c`).
const DEFAULT_WIND_STRENGTH: u32 = 0x0101_622c;

// Typed from 00b373c0
/// `CWindEngine::CWindEngine` (0x44 bytes): `m_fTimeFrequencyShift` 0, `m_fWindStrength` from
/// the constant at `0101622c`, the three wind methods (`m_eBranchMethod`, `m_eFrondMethod`,
/// `m_eLeafMethod`) 2, `m_bRockingLeaves` 1, `m_fLeafFactors` 1.0 and 1.0, `m_fLeafFrequency`
/// and `m_fLeafThrow` 0, `m_nStartingMatrix` 0, `m_nMatrixSpan` 4, `m_uiNumLeafAngles`,
/// `m_pRockingAngles` and `m_pRustleAngles` 0 and the two speed-wind scalars 1.0. Returns
/// `this`.
pub fn fn_00b373c0(e: &mut Engine, this: Ptr) -> Ptr {
    let base = this.addr();
    e.mem.set_u32(base, 0);
    let strength = x87_quiet_bits(e.mem.u32(DEFAULT_WIND_STRENGTH));
    e.mem.set_u32(base.wrapping_add(0x04), strength);
    e.mem.set_u32(base.wrapping_add(0x08), 2);
    e.mem.set_u32(base.wrapping_add(0x0C), 2);
    e.mem.set_u32(base.wrapping_add(0x10), 2);
    e.mem.set_u8(base.wrapping_add(0x14), 1);
    e.mem.set_u32(base.wrapping_add(0x20), 0);
    e.mem.set_u32(base.wrapping_add(0x24), 0);
    e.mem.set_u32(base.wrapping_add(0x28), 0);
    e.mem.set_u32(base.wrapping_add(0x2C), 4);
    e.mem.set_u32(base.wrapping_add(0x30), 0);
    e.mem.set_u32(base.wrapping_add(0x34), 0);
    e.mem.set_u32(base.wrapping_add(0x38), 0);
    e.mem.set_f32(base.wrapping_add(0x3C), 1.0);
    e.mem.set_f32(base.wrapping_add(0x40), 1.0);
    e.mem.set_f32(base.wrapping_add(0x1C), 1.0);
    e.mem.set_f32(base.wrapping_add(0x18), 1.0);
    this
}

// Typed from 00b37470
/// A setter of `CWindEngine`: the first argument, the wind strength, is stored in
/// `m_fWindStrength`; the leaf frequency (`+0x20`) becomes the constant `010a5784` times the
/// strength times the second leaf factor (`+0x1C`), the leaf throw (`+0x24`) the constant
/// `010a5788` times the strength times the first leaf factor (`+0x18`), and the time frequency
/// shift (`+0`) becomes `m_fTime` times (the constant times `second` times the second leaf
/// factor) plus `third`, minus `m_fTime` times the new leaf frequency; the leaf angle count and
/// the rocking angles (`+0x30`, `+0x34`) are cleared. Returns the new shift in `ST0`.
pub fn fn_00b37470(e: &mut Engine, this: Ptr, strength: f32, second: f32, third: f32) -> f32 {
    let base = this.addr();
    let scale = x87_load32(e.mem.u32(LEAF_FREQUENCY_SCALE));
    let leaf_second = x87_m32(e.mem.u32(base.wrapping_add(0x1C)));
    let product = x87_mul(x87_mul(scale, x87_m32(second.to_bits())), leaf_second);
    let temporary = x87_store32(product);
    let copied = x87_quiet_bits(strength.to_bits());
    e.mem.set_u32(base.wrapping_add(0x04), copied);
    let scale = x87_load32(e.mem.u32(LEAF_FREQUENCY_SCALE));
    let frequency = x87_mul(
        x87_mul(scale, x87_m32(e.mem.u32(base.wrapping_add(0x04)))),
        x87_m32(e.mem.u32(base.wrapping_add(0x1C))),
    );
    e.mem
        .set_u32(base.wrapping_add(0x20), x87_store32(frequency));
    let scale = x87_load32(e.mem.u32(LEAF_THROW_SCALE));
    let throw = x87_mul(
        x87_mul(scale, x87_m32(e.mem.u32(base.wrapping_add(0x04)))),
        x87_m32(e.mem.u32(base.wrapping_add(0x18))),
    );
    e.mem.set_u32(base.wrapping_add(0x24), x87_store32(throw));
    let time = x87_load32(e.mem.u32(WIND_TIME));
    let lead = x87_add(x87_mul(time, x87_m32(temporary)), x87_m32(third.to_bits()));
    let time = x87_load32(e.mem.u32(WIND_TIME));
    let trail = x87_mul(time, x87_m32(e.mem.u32(base.wrapping_add(0x20))));
    e.mem.set_u32(base, x87_store32(x87_sub(lead, trail)));
    e.mem.set_u32(base.wrapping_add(0x34), 0);
    e.mem.set_u32(base.wrapping_add(0x30), 0);
    f32::from_bits(x87_quiet_bits(e.mem.u32(base)))
}

// Typed from 00b37510
/// A setter of `CWindEngine` taking a wind info (`SIdvWindInfo` of the Xbox PDB:
/// `m_cLeafFactors` at 0, `m_cLeafOscillation` at 0xC, `m_fStrength` at 0x18): copies the first
/// two leaf factors into `m_fLeafFactors` (`+0x18`, `+0x1C`), sets the leaf frequency (`+0x20`)
/// to the constant `010a5784` times the info's strength times the new second factor, the leaf
/// throw (`+0x24`) to the constant `010a5788` times the strength times the new first factor,
/// and the wind strength (`+4`) to the info's strength.
pub fn fn_00b37510(e: &mut Engine, this: Ptr, info: Ptr) {
    let base = this.addr();
    let source = info.addr();
    let first_factor = x87_quiet_bits(e.mem.u32(source));
    e.mem.set_u32(base.wrapping_add(0x18), first_factor);
    let second_factor = x87_quiet_bits(e.mem.u32(source.wrapping_add(4)));
    e.mem.set_u32(base.wrapping_add(0x1C), second_factor);
    let scale = x87_load32(e.mem.u32(LEAF_FREQUENCY_SCALE));
    let frequency = x87_mul(
        x87_mul(scale, x87_m32(e.mem.u32(source.wrapping_add(0x18)))),
        x87_m32(e.mem.u32(base.wrapping_add(0x1C))),
    );
    e.mem
        .set_u32(base.wrapping_add(0x20), x87_store32(frequency));
    let scale = x87_load32(e.mem.u32(LEAF_THROW_SCALE));
    let throw = x87_mul(
        x87_mul(scale, x87_m32(e.mem.u32(source.wrapping_add(0x18)))),
        x87_m32(e.mem.u32(base.wrapping_add(0x18))),
    );
    e.mem.set_u32(base.wrapping_add(0x24), x87_store32(throw));
    let strength = x87_quiet_bits(e.mem.u32(source.wrapping_add(0x18)));
    e.mem.set_u32(base.wrapping_add(0x04), strength);
}
