//! The pathing requests and the small unnamed pathing object of `run_006e2210` (flags, a pathing
//! location, a point, a reference): constructors, deleting destructors, copy constructors, `CopyTo`,
//! save and load.

use super::layout::{PathingLocation, PathingRequestClosePoint, PathingRequestFlee};
use super::{location, FAMILY};
use engine_core::ptr::Ptr;
use engine_core::typed::leaf;
use engine_core::x87::{x87_quiet_bits, x87_store32};
use engine_core::{args, typed_call, Engine};

/// Callees of the unnamed object of `run_006e2210`.
const MEMBER_DESTRUCT: u32 = 0x004f_f7e0;
const SAVE_BYTES: u32 = 0x0086_5e50;
const SAVE_FORM_ID: u32 = 0x0086_5df0;
const REFR_ACTIVATE: u32 = 0x0057_3170;
const LOAD_BYTES: u32 = 0x0086_4980;
const LOAD_FORM_ID: u32 = 0x0086_48a0;
const LOOKUP_FORM: u32 = 0x0048_39c0;
const RT_DYNAMIC_CAST: u32 = 0x00ec_43fb;
/// The RTTI type descriptors of `TESForm` (`01183028`) and `TESObjectREFR` (`011841cc`).
const TES_FORM_TYPE: u32 = 0x0118_3028;
const TES_OBJECT_REFR_TYPE: u32 = 0x0118_41cc;

/// Callees of the requests.
const REQUEST_CONSTRUCT: u32 = 0x006e_2420;
const REQUEST_COPY_CONSTRUCT: u32 = 0x006e_26a0;
const REQUEST_COPY_TO: u32 = 0x006e_2750;
const REQUEST_DESTROY: u32 = 0x006d_ad70;
const REQUEST_SAVE_GAME: u32 = 0x006e_3230;
const REQUEST_LOAD_GAME: u32 = 0x006e_34f0;
const GET_MIN_DISTANCE: u32 = 0x006d_2c20;
const GET_MAX_DISTANCE: u32 = 0x006d_2c40;
const SET_MIN_DISTANCE: u32 = 0x0050_7610;
const SET_MAX_DISTANCE: u32 = 0x006e_5ee0;
/// `operator delete` with the size (`00aa1460(block, size)`, cdecl).
const SIZED_DELETE: u32 = 0x00aa_1460;
/// The default minimum distance (`128.0f`, `0101e704`) and maximum distance (`2048.0f`,
/// `01018bfc`).
const DEFAULT_MIN_DISTANCE: u32 = 0x0101_e704;
const DEFAULT_MAX_DISTANCE: u32 = 0x0101_8bfc;
/// The `PathingRequestClosePoint` vtable (`0106d230`) and the `PathingRequestFlee` one (`0106d300`).
const CLOSE_POINT_VTABLE: u32 = 0x0106_d230;
const FLEE_VTABLE: u32 = 0x0106_d300;

// Typed from 006e22d0
/// Thin wrapper: calls `004ff7e0` with `this + 0x4` (`thiscall`, plain `RET`).
pub fn destruct_22d0(e: &mut Engine, this: Ptr) {
    e.call(MEMBER_DESTRUCT, &args![this.addr().wrapping_add(4)]);
}

// Typed from 006e2280
/// The unnamed object's constructor: the flags word at `+0` cleared, the pathing location at `+4`
/// from `location` (`006dcc40`), the point at `+0x2c` copied from `point`, the reference at `+0x38`
/// cleared (`thiscall(this, location, point) -> this`).
pub fn construct_2280(e: &mut Engine, this: Ptr, location_: u32, point: Ptr) -> Ptr {
    let base = this.addr();
    e.mem.set_u32(base, 0);
    typed_call!(
        FAMILY,
        0x006d_cc40,
        location::copy(
            e,
            this.byte_add(4).cast(),
            Ptr::<PathingLocation>::new(location_),
        )
    );
    for i in 0..3 {
        let word = e.mem.u32(point.addr() + 4 * i);
        e.mem.set_u32(base + 0x2c + 4 * i, word);
    }
    e.mem.set_u32(base + 0x38, 0);
    this
}

// Typed from 006e22f0
/// When [`flags_2330`] holds, activates the reference at `+0x38` for `activator`
/// (`TESObjectREFR::Activate(reference, activator, 0, 0, 1)`) and returns its result; false
/// otherwise (`thiscall(this, activator) -> bool`).
pub fn activate_22f0(e: &mut Engine, this: Ptr, activator: u32) -> bool {
    if !typed_call!(FAMILY, 0x006e_2330, flags_2330(e, this)) {
        return false;
    }
    let reference = e.mem.u32(this.addr() + 0x38);
    e.call(
        REFR_ACTIVATE,
        &args![reference, activator, 0u32, 0u32, 1u32],
    )
    .bool()
}

// Typed from 006e2330
/// Whether the low two bits of the flags word at `+0` are both set (`thiscall(this) -> bool`).
pub fn flags_2330(e: &mut Engine, this: Ptr) -> bool {
    e.mem.u32(this.addr()) & 3 == 3
}

// Typed from 006e2350
/// Saves the object into `buffer`: the flags word (4 bytes), the point at `+0x2c` (12 bytes), the
/// reference at `+0x38`'s form id, then the pathing location at `+4` through its vtable slot 0
/// (`thiscall(this, buffer)`).
pub fn save_2350(e: &mut Engine, this: Ptr, buffer: u32) {
    let base = this.addr();
    e.call(SAVE_BYTES, &args![buffer, base, 4u32, 0u32]);
    e.call(SAVE_BYTES, &args![buffer, base + 0x2c, 0xcu32, 0u32]);
    let reference = e.mem.u32(base + 0x38);
    e.call(SAVE_FORM_ID, &args![buffer, reference, 0u32]);
    e.vcall(base + 4, 0, &args![buffer]);
}

// Typed from 006e2210
/// The unnamed object's default constructor: the pathing location at `+4` (`006dcbb0`), the point
/// at `+0x2c` (`006815c0`), then the flags word at `+0` and the reference at `+0x38` cleared
/// (`thiscall(this) -> this`).
pub fn default_new_2210(e: &mut Engine, this: Ptr) -> Ptr {
    let base = this.addr();
    typed_call!(
        FAMILY,
        0x006d_cbb0,
        location::new(e, this.byte_add(4).cast())
    );
    typed_call!(leaf::FAMILY, 0x0068_15c0, leaf::same_word(e, base + 0x2c));
    e.mem.set_u32(base, 0);
    e.mem.set_u32(base + 0x38, 0);
    this
}

// Typed from 006e23b0
/// Loads the object from `buffer`, the counterpart of [`save_2350`]: the flags word (4 bytes), the
/// point at `+0x2c` (12 bytes), a form id whose form is cast to `TESObjectREFR` into `+0x38`, then
/// the pathing location at `+4` loads itself through its vtable slot 4 (`thiscall(this, buffer)`).
pub fn load_23b0(e: &mut Engine, this: Ptr, buffer: u32) {
    let base = this.addr();
    e.call(LOAD_BYTES, &args![buffer, base, 4u32]);
    e.call(LOAD_BYTES, &args![buffer, base + 0x2c, 0xcu32]);
    let id = e.call(LOAD_FORM_ID, &args![buffer]).u32();
    let form = e.call(LOOKUP_FORM, &args![id]).u32();
    let reference = e
        .call(
            RT_DYNAMIC_CAST,
            &args![form, 0u32, TES_FORM_TYPE, TES_OBJECT_REFR_TYPE, 0u32],
        )
        .u32();
    e.mem.set_u32(base + 0x38, reference);
    e.vcall(base + 4, 4, &args![buffer]);
}

// Typed from 006e3f30
/// `PathingRequestClosePoint::PathingRequestClosePoint`: the `PathingRequest` constructor, the
/// vtable, and the minimum and maximum distance from the two float constants (quieted, as the exe
/// moves them through the x87 stack) (`thiscall(this) -> this`).
pub fn close_point_new(
    e: &mut Engine,
    this: Ptr<PathingRequestClosePoint>,
) -> Ptr<PathingRequestClosePoint> {
    e.call(REQUEST_CONSTRUCT, &args![this]);
    e.mem.set_u32(this.addr(), CLOSE_POINT_VTABLE);
    let minimum = e.mem.u32(DEFAULT_MIN_DISTANCE);
    e.mem.set_u32(this.addr() + 0xb0, x87_quiet_bits(minimum));
    let maximum = e.mem.u32(DEFAULT_MAX_DISTANCE);
    e.mem.set_u32(this.addr() + 0xb4, x87_quiet_bits(maximum));
    this
}

// Typed from 006e3f70
/// `PathingRequestClosePoint`'s scalar deleting destructor: the `PathingRequest` destructor body,
/// then the sized `operator delete` of the 0xB8-byte object when bit 0 of `flags` is set
/// (`thiscall(this, flags) -> this`).
pub fn close_point_delete(
    e: &mut Engine,
    this: Ptr<PathingRequestClosePoint>,
    flags: u32,
) -> Ptr<PathingRequestClosePoint> {
    e.call(REQUEST_DESTROY, &args![this]);
    if flags & 1 != 0 {
        e.call(SIZED_DELETE, &args![this, 0xb8u32]);
    }
    this
}

// Typed from 006e3fb0
/// `PathingRequestClosePoint`'s copy constructor: the `PathingRequest` copy constructor on
/// `other`, the vtable, then the two distances from `other` through their getters
/// (`thiscall(this, other) -> this`).
pub fn close_point_copy_new(
    e: &mut Engine,
    this: Ptr<PathingRequestClosePoint>,
    other: Ptr<PathingRequestClosePoint>,
) -> Ptr<PathingRequestClosePoint> {
    e.call(REQUEST_COPY_CONSTRUCT, &args![this, other]);
    e.mem.set_u32(this.addr(), CLOSE_POINT_VTABLE);
    let minimum = e.call(GET_MIN_DISTANCE, &args![other]).f32();
    e.set(this, PathingRequestClosePoint::fMinDistance, minimum);
    let maximum = e.call(GET_MAX_DISTANCE, &args![other]).f32();
    e.set(this, PathingRequestClosePoint::fMaxDistance, maximum);
    this
}

// Typed from 006e4030
/// `PathingRequestClosePoint::CopyTo`: `PathingRequest::CopyTo` into `destination`, then this
/// request's minimum and maximum distance into it through its setters, quieted (`thiscall(this,
/// destination)`).
pub fn close_point_copy_to(
    e: &mut Engine,
    this: Ptr<PathingRequestClosePoint>,
    destination: Ptr<PathingRequestClosePoint>,
) {
    e.call(REQUEST_COPY_TO, &args![this, destination]);
    let minimum = e.get(this, PathingRequestClosePoint::fMinDistance);
    e.call(
        SET_MIN_DISTANCE,
        &args![
            destination,
            f32::from_bits(x87_quiet_bits(minimum.to_bits()))
        ],
    );
    let maximum = e.get(this, PathingRequestClosePoint::fMaxDistance);
    e.call(
        SET_MAX_DISTANCE,
        &args![
            destination,
            f32::from_bits(x87_quiet_bits(maximum.to_bits()))
        ],
    );
}

// Typed from 006e53c0
/// `PathingRequestFlee`'s scalar deleting destructor: the `PathingRequest` destructor body, then
/// the sized `operator delete` of the 0xB4-byte object when bit 0 of `flags` is set
/// (`thiscall(this, flags) -> this`).
pub fn flee_delete(e: &mut Engine, this: Ptr, flags: u32) -> Ptr {
    e.call(REQUEST_DESTROY, &args![this]);
    if flags & 1 != 0 {
        e.call(SIZED_DELETE, &args![this, 0xb4u32]);
    }
    this
}

// Typed from 006e5390
/// `PathingRequestFlee::PathingRequestFlee`: the `PathingRequest` base, the vtable and the default
/// flee distance `0101e704` (quieted, as the exe moves it through the x87 stack)
/// (`thiscall(this) -> this`).
pub fn flee_new(e: &mut Engine, this: Ptr<PathingRequestFlee>) -> Ptr<PathingRequestFlee> {
    e.call(REQUEST_CONSTRUCT, &args![this]);
    e.mem.set_u32(this.addr(), FLEE_VTABLE);
    let distance = x87_quiet_bits(e.mem.u32(DEFAULT_MIN_DISTANCE));
    e.mem.set_u32(this.addr() + 0xb0, distance);
    this
}

// Typed from 006e5400
/// `PathingRequestFlee`'s copy constructor: the `PathingRequest` copy constructor, the vtable, then
/// the other's flee distance (`006d2c20`, stored as a float through the x87 stack)
/// (`thiscall(this, other) -> this`).
pub fn flee_copy_new(
    e: &mut Engine,
    this: Ptr<PathingRequestFlee>,
    other: Ptr,
) -> Ptr<PathingRequestFlee> {
    e.call(REQUEST_COPY_CONSTRUCT, &args![this, other]);
    e.mem.set_u32(this.addr(), FLEE_VTABLE);
    let distance = e.call(GET_MIN_DISTANCE, &args![other]).f64();
    e.mem.set_u32(this.addr() + 0xb0, x87_store32(distance));
    this
}

// Typed from 006e5470
/// `PathingRequestFlee::CopyTo`: the `PathingRequest` part, then the flee distance (quieted, as the
/// exe moves it through the x87 stack) (`thiscall(this, other)`).
pub fn flee_copy_to(e: &mut Engine, this: Ptr<PathingRequestFlee>, other: Ptr) {
    e.call(REQUEST_COPY_TO, &args![this, other]);
    let distance = x87_quiet_bits(e.mem.u32(this.addr() + 0xb0));
    e.mem.set_u32(other.addr() + 0xb0, distance);
}

// Typed from 006e54b0
/// `PathingRequestFlee::SaveGame`: the `PathingRequest` part, then the flee distance (4 bytes)
/// (`thiscall(this, buffer)`).
pub fn flee_save(e: &mut Engine, this: Ptr<PathingRequestFlee>, buffer: u32) {
    e.call(REQUEST_SAVE_GAME, &args![this, buffer]);
    e.call(SAVE_BYTES, &args![buffer, this.addr() + 0xb0, 4u32, 0u32]);
}

// Typed from 006e54e0
/// `PathingRequestFlee::LoadGame`: the `PathingRequest` part, then the flee distance (4 bytes)
/// (`thiscall(this, buffer)`).
pub fn flee_load(e: &mut Engine, this: Ptr<PathingRequestFlee>, buffer: u32) {
    e.call(REQUEST_LOAD_GAME, &args![this, buffer]);
    e.call(LOAD_BYTES, &args![buffer, this.addr() + 0xb0, 4u32]);
}
