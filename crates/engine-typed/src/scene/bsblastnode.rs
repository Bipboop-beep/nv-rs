//! `BSMain/bsblastnode.obj` (Xbox PDB source unit), subsystem `BSMain`: its functions in
//! FalloutNV.exe 1.4.0.525, typed.

use super::FAMILY;
use engine_core::prelude::*;
use engine_core::typed_call;


// Typed from 00c4ab40
/// Unnamed in the engine map: vtable word 010c1f00 of the table whose `CreateClone` is
/// `BSBlastNode::CreateClone` (010c1efc). Forwards `this` and the stream to `00c45220`
/// (`BSRangeNode::LoadBinary`). Returns nothing: Xbox PDB
/// `?LoadBinary@NiObject@@UAAXAAVNiStream@@@Z` is void; `stream` is the `NiStream` reference
/// as an address. Parameter count from the `RET 4` of both bodies.
pub fn fn_00c4ab40(e: &mut Engine, this: Ptr, stream: Ptr) {
    engine_core::typed_call!(
        crate::scene::FAMILY,
        0x00c4_5220,
        crate::scene::bsrangenode::bs_range_node_load_binary(
            e,
            crate::word_as(this),
            crate::word_as(stream)
        )
    );
}


// Typed from 00c4ab60
/// Unnamed in the engine map: vtable word 010c1f04 of the `BSBlastNode` table, the slot after
/// `LoadBinary` (010c1f00). Forwards `this` and the stream to `00c452a0` (`bsrangenode.obj`,
/// unnamed; its body calls `NiNode::LinkObject` `00a5e9d0`). Returns nothing: Xbox PDB
/// `?LinkObject@NiObject@@UAAXAAVNiStream@@@Z` is void; `stream` is the `NiStream` reference
/// as an address. Parameter count from the `RET 4` of both bodies.
pub fn fn_00c4ab60(e: &mut Engine, this: Ptr, stream: Ptr) {
    engine_core::typed_call!(
        crate::scene::FAMILY,
        0x00c4_52a0,
        crate::scene::bsrangenode::fn_00c452a0(e, crate::word_as(this), crate::word_as(stream))
    );
}


// Typed from 00c4abb0
/// Unnamed in the engine map: vtable word 010c1f0c of the `BSBlastNode` table, three words
/// after `LoadBinary` (010c1f00). Forwards `this` and the stream to `00c452f0`
/// (`BSRangeNode::SaveBinary`). Returns nothing: Xbox PDB
/// `?SaveBinary@NiObject@@UAAXAAVNiStream@@@Z` is void; `stream` is the `NiStream` reference
/// as an address. Parameter count from the `RET 4` of both bodies.
pub fn fn_00c4abb0(e: &mut Engine, this: Ptr, stream: Ptr) {
    engine_core::typed_call!(
        crate::scene::FAMILY,
        0x00c4_52f0,
        crate::scene::bsrangenode::bs_range_node_save_binary(
            e,
            crate::word_as(this),
            crate::word_as(stream)
        )
    );
}

// Typed from 00c4ac90
/// Answers the constant address 01202e7c without reading the receiver. The map names this body `BSBlastNode::GetRTTI`; it takes only `this` (plain `RET`).
pub fn fn_00c4ac90(_e: &mut Engine, _this: Ptr) -> u32 {
    0x0120_2e7c
}

/// `BSBlastNode`'s vtable (its class confirmed by the RTTI before it), `operator new`
/// (`cdecl`, `(size)`), `BSRangeNode::BSRangeNode` (`thiscall`, no arguments) and
/// `BSRangeNode::CopyMembers` (`thiscall`, `(destination, cloning)`).
const BS_BLAST_NODE_VTABLE: u32 = 0x010c_1eb4;

/// A 0xB0-byte block (`operator new`) constructed as a `BSRangeNode` and given
/// `BSBlastNode`'s vtable; null when the allocation fails.
fn new_blast_node(e: &mut Engine) -> Ptr {
    let block = engine_core::typed_call!(crate::crt::FAMILY, 0x00aa_13e0, crate::crt::ni_file::allocate(e,crate::word_as(0xb0u32)); registers 0xb0u32).u32();
    if block == 0 {
        return Ptr::NULL;
    }
    engine_core::typed_call!(
        crate::scene::FAMILY,
        0x00c4_50d0,
        crate::scene::bsrangenode::bs_range_node_constructor(e, crate::word_as(block))
    );
    e.mem.set_u32(block, BS_BLAST_NODE_VTABLE);
    Ptr::new(block)
}

// Typed from 00c4ac00
/// The `BSBlastNode` factory (unnamed in the map): a 0xB0-byte block constructed as a
/// `BSRangeNode` with `BSBlastNode`'s vtable, or null when the allocation fails.
// Translation incomplete: 00c4ac00 - SEH exception unwinding is unsupported.
pub fn fn_00c4ac00(e: &mut Engine) -> Ptr {
    new_blast_node(e)
}

// Typed from 00c4aae0
/// `BSBlastNode`'s `CopyMembers` (unnamed in the map), `(destination, cloning)`:
/// `BSRangeNode::CopyMembers` with the same arguments.
pub fn fn_00c4aae0(e: &mut Engine, this: Ptr, destination: Ptr, cloning: Ptr) {
    engine_core::typed_call!(
        crate::scene::FAMILY,
        0x00c4_51b0,
        crate::scene::bsrangenode::bs_range_node_copy_members(
            e,
            crate::word_as(this),
            crate::word_as(destination),
            crate::word_as(cloning)
        )
    );
}

// Typed from 00c4aa40
/// `BSBlastNode::CreateClone` (Xbox PDB), `(cloning)`: a new blast node (as the factory
/// makes it) and this node's members copied into it (`fn_00c4aae0`, also with a null
/// destination when the allocation failed). Answers the clone.
// Translation incomplete: 00c4aa40 - SEH exception unwinding is unsupported.
pub fn bs_blast_node_create_clone(e: &mut Engine, this: Ptr, cloning: Ptr) -> Ptr {
    let clone = new_blast_node(e);
    typed_call!(FAMILY, 0x00c4_aae0, fn_00c4aae0(e, this, clone, cloning));
    clone
}

/// `BSBlastNode`'s `NiRTTI` record (its first word is the class name).
const BS_BLAST_NODE_RTTI: u32 = 0x0120_2e7c;

// Typed from 00c4ab00
/// `BSBlastNode::GetViewerStrings` (Xbox PDB): the range-node strings
/// (`00c454c0`), then the class name added through `0096a610` with the
/// address of the local holding it.
pub fn bs_blast_node_get_viewer_strings(e: &mut Engine, this: Ptr, strings: Ptr) {
    engine_core::typed_call!(
        crate::scene::FAMILY,
        0x00c4_54c0,
        crate::scene::bsrangenode::bs_range_node_get_viewer_strings(
            e,
            crate::word_as(this),
            crate::word_as(strings)
        )
    );
    let class_name = e.global::<u32>(BS_BLAST_NODE_RTTI);
    let text = engine_core::typed_call!(crate::nimain::FAMILY, 0x00a7_d330, crate::nimain::viewer_strings::class_name(e,crate::word_as(class_name)); registers class_name).u32();
    e.with_stack(4, |e, slot| {
        e.mem.set_u32(slot.addr(), text);
        engine_core::typed_call!(
            crate::ai::FAMILY,
            0x0096_a610,
            crate::ai::playercharacter_p4::fn_0096a610(
                e,
                crate::word_as(strings),
                crate::word_as(slot)
            )
        );
    });
}

// Typed from 00c4ab80
/// Unnamed in the engine map: the `BSBlastNode` vtable's
/// `RegisterStreamables` slot (word `010c1f08`). Answers whether
/// `00c452c0` (the range node's, `thiscall`, the stream) answered nonzero
/// in AL.
pub fn fn_00c4ab80(e: &mut Engine, this: Ptr, stream: Ptr) -> bool {
    engine_core::abi::RetVal::into_ret(engine_core::typed_call!(
        crate::scene::FAMILY,
        0x00c4_52c0,
        crate::scene::bsrangenode::fn_00c452c0(e, crate::word_as(this), crate::word_as(stream))
    ))
    .u8()
        != 0
}

// Typed from 00c4abd0
/// Unnamed in the engine map: the `BSBlastNode` vtable's `IsEqual` slot
/// (word `010c1f10`). Answers `BSRangeNode::IsEqual` (`00c45380`): its AL as it is.
pub fn fn_00c4abd0(e: &mut Engine, this: Ptr, other: Ptr) -> u8 {
    engine_core::abi::RetVal::into_ret(engine_core::typed_call!(
        crate::scene::FAMILY,
        0x00c4_5380,
        crate::scene::bsrangenode::bs_range_node_is_equal(
            e,
            crate::word_as(this),
            crate::word_as(other)
        )
    ))
    .u8()
}

pub(super) fn registrations() -> Vec<(u32, AbiFn)> {
    vec![
        entry!(0x00c4_ab00, bs_blast_node_get_viewer_strings(Ptr, Ptr)),
        entry!(0x00c4_ab80, fn_00c4ab80(Ptr, Ptr)-> bool),
        entry!(0x00c4_abd0, fn_00c4abd0(Ptr, Ptr)-> u8),
        entry!(0x00c4_ac90, fn_00c4ac90(Ptr)-> u32),
        entry!(0x00c4_ab40, fn_00c4ab40(Ptr, Ptr)),
        entry!(0x00c4_ab60, fn_00c4ab60(Ptr, Ptr)),
        entry!(0x00c4_abb0, fn_00c4abb0(Ptr, Ptr)),
        entry!(0x00c4_ac00, fn_00c4ac00()-> Ptr),
        entry!(0x00c4_aae0, fn_00c4aae0(Ptr, Ptr, Ptr)),
        entry!(0x00c4_aa40, bs_blast_node_create_clone(Ptr, Ptr)-> Ptr),
    ]
}
