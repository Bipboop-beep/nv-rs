//! The Xbox PDB source unit `SpeedTree/leaflod`, native: the `std::vector<bool>` length check that
//! throws `std::length_error`.
//!
//! The family runs on both thread kinds ([`super::SPEEDTREE`] is `Threads::Both`). The function does
//! no float maths.

use engine_core::ptr::Ptr;
use engine_core::{args, Engine};

/// `std::basic_string<char>::basic_string(const char*)` (`thiscall`).
const STRING_FROM_C_STRING: u32 = 0x0044_a4c0;
/// `std::runtime_error::runtime_error(const std::string&)` (`thiscall`).
const RUNTIME_ERROR_FROM_STRING: u32 = 0x0044_a310;
/// `_CxxThrowException(object, throw_info)`.
const CXX_THROW_EXCEPTION: u32 = 0x00ec_7894;
/// `"vector<bool> too long"`.
const MESSAGE_TOO_LONG: u32 = 0x010a_5950;
/// The `std::length_error` vtable, which the code stores over the
/// `runtime_error` it just built.
const LENGTH_ERROR_VTABLE: u32 = 0x0101_73dc;
/// The throw information of the `length_error`.
const LENGTH_ERROR_THROW_INFO: u32 = 0x0114_0cb0;

// Typed from 00b429d0
/// `std::vector<bool>::_Xlen` (the engine map calls the body
/// `std::vector<bool,std::allocator<bool> >::_Trim`, but nothing is trimmed:
/// the body only throws): builds a `runtime_error` from `"vector<bool> too
/// long"`, gives it `std::length_error`'s vtable and throws it. Does not
/// return. `this` is not read.
pub fn fn_00b429d0(e: &mut Engine, _this: Ptr) {
    e.with_stack(0x1c, |e, text| {
        e.call(STRING_FROM_C_STRING, &args![text, MESSAGE_TOO_LONG]);
        e.with_stack(0x28, |e, exception| {
            e.call(RUNTIME_ERROR_FROM_STRING, &args![exception, text]);
            e.mem.set_u32(exception.addr(), LENGTH_ERROR_VTABLE);
            e.call(
                CXX_THROW_EXCEPTION,
                &args![exception, LENGTH_ERROR_THROW_INFO],
            );
        });
    });
    unreachable!("__CxxThrowException does not return (00ec7894)")
}
