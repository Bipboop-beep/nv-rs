//! `BSMain/bsmasterparticlesystem.obj` (Xbox PDB source unit), subsystem `BSMain`: its functions in
//! FalloutNV.exe 1.4.0.525, typed.

use super::FAMILY;
use engine_core::prelude::*;
use engine_core::typed_call;
use engine_core::types::NiTArray;

// Typed from 00c5ec90
/// Answers the constant address 0120436c without reading the receiver. The map names this body `BSMasterParticleSystem::GetRTTI`; it takes only `this` (plain `RET`).
pub fn fn_00c5ec90(_e: &mut Engine, _this: Ptr) -> u32 {
    0x0120_436c
}

crate::image! {
    /// `BSMasterParticleSystem` (Xbox PDB; every field 0x24 lower on PC, the
    /// `NiNode` base being smaller): the fields its functions use. 0xE0
    /// bytes, the size its `CreateObject` allocates.
    pub struct BSMasterParticleSystem / BSMasterParticleSystemImage: 0xE0 {
0x0 reserved_0: [u8; 172],
0xAC lEmitterObjList: u32,
0xb0 reserved_b0: [u8; 8],
0xB8 usActiveEmitterObjCount: u16,
0xBA usMaxEmitterObj: u16,
0xbc reserved_bc: [u8; 4],
0xC0 FirstEmitterObjIter: u32,
0xc4 reserved_c4: [u8; 24],
0xDC fMasterPSysTime: f32,
}
}

/// `ChildParticles` (Xbox PDB): the `NiTPrimitiveArray<NiParticles*>` at
/// +0xCC (`NiTArray` layout).
const CHILD_PARTICLES: u32 = 0xcc;


/// The constructor `00c5da70` (unit `BSMain/run_00c5da70`).
const CONSTRUCTOR: u32 = 0x00c5_da70;
/// `NiStream::ReadMultipleLinkIDs` (`00a64670`, engine map; `thiscall`).
const STREAM_READ_MULTIPLE_LINK_IDS: u32 = 0x00a6_4670;
/// `NiStream::GetNumberOfLinkIDs` (`00a63460`, engine map; `thiscall`).
const STREAM_GET_NUMBER_OF_LINK_IDS: u32 = 0x00a6_3460;
/// `00c4c920` (`thiscall` on the array, one word: the size; no Xbox PDB
/// name).
const ARRAY_SET_SIZE: u32 = 0x00c4_c920;
/// `NiStream::GetObjectFromLinkID` (`00a63430`, engine map; `thiscall`).
const STREAM_GET_OBJECT_FROM_LINK_ID: u32 = 0x00a6_3430;

/// The stream's file version word (+4).
fn stream_version(e: &Engine, stream: Ptr) -> u32 {
    e.mem.u32(stream.addr() + 4)
}

// Typed from 00c5e5a0
// Translation incomplete: 00c5e5a0 - the C++ exception unwinding frame (FS:[0], handler 00f2fe48) is not translated
/// The class's `CreateObject` (`cdecl`, no words; no Xbox PDB name): a
/// 0xE0-byte block (`00aa13e0`) constructed by `00c5da70`, or null when the
/// allocation fails. The exception-unwinding frame is not translated.
pub fn fn_00c5e5a0(e: &mut Engine) -> Ptr {
    let block = engine_core::typed_call!(crate::crt::FAMILY, 0x00aa_13e0, crate::crt::ni_file::allocate(e,crate::word_as(0xe0u32)); registers 0xe0u32).u32();
    if block != 0 {
        e.call(CONSTRUCTOR, &args![block]).ptr()
    } else {
        Ptr::new(0)
    }
}

// Typed from 00c5e620
/// `BSMasterParticleSystem::LoadBinary` (Xbox PDB, matched by the engine
/// map; `thiscall`, one word: the stream): `NiNode::LoadBinary`, the maximum
/// emitter count (+0xBA) and, for file versions above 0xF, the link ids
/// (`NiStream::ReadMultipleLinkIDs`).
pub fn bs_master_particle_system_load_binary(
    e: &mut Engine,
    this: Ptr<BSMasterParticleSystem>,
    stream: Ptr,
) {
    engine_core::typed_call!(
        crate::nimain::FAMILY,
        0x00a5_dd40,
        crate::nimain::node::load_binary(e, crate::word_as(this), crate::word_as(stream))
    );
    engine_core::typed_call!(
        crate::dispatch::FAMILY,
        0x00a3_0370,
        crate::dispatch::object_callbacks::ni_stream_update(
            e,
            crate::word_as(stream),
            crate::word_as(this.addr() + 0xba)
        )
    );
    if stream_version(e, stream) > 0xf {
        e.call(STREAM_READ_MULTIPLE_LINK_IDS, &args![stream]);
    }
}

// Typed from 00c5e660
/// `BSMasterParticleSystem::LinkObject` (Xbox PDB, matched by the engine
/// map; `thiscall`, one word: the stream): `NiNode::LinkObject`, then for
/// file versions above 0xF sizes the child array (+0xCC) to the stream's
/// link id count and stores each linked object at its index.
pub fn bs_master_particle_system_link_object(
    e: &mut Engine,
    this: Ptr<BSMasterParticleSystem>,
    stream: Ptr,
) {
    engine_core::typed_call!(
        crate::nimain::FAMILY,
        0x00a5_e9d0,
        crate::nimain::node::link_object(e, crate::word_as(this), crate::word_as(stream))
    );
    if stream_version(e, stream) <= 0xf {
        return;
    }
    let count = e.call(STREAM_GET_NUMBER_OF_LINK_IDS, &args![stream]).u32();
    if count == 0 {
        return;
    }
    let array = this.addr() + CHILD_PARTICLES;
    e.call(ARRAY_SET_SIZE, &args![array, count]);
    e.with_stack(4, |e, element| {
        let mut index = 0u32;
        while index < count {
            let object = e.call(STREAM_GET_OBJECT_FROM_LINK_ID, &args![stream]).u32();
            e.mem.set_u32(element.addr(), object);
            engine_core::typed_call!(
                crate::process::FAMILY,
                0x0096_ae90,
                crate::process::array::set_element(
                    e,
                    crate::word_as(array),
                    crate::word_as(index),
                    crate::word_as(element)
                )
            );
            index = index.wrapping_add(1);
        }
    });
}

// Typed from 00c5e6f0
/// `BSMasterParticleSystem::PostLinkObject` (Xbox PDB, matched by the
/// engine map; `thiscall`, one word: the stream):
/// `NiObjectNET::PostLinkObject`, then for file versions below 0x10
/// `BSMasterParticleSystem::UpdateParticleSystemList`.
pub fn bs_master_particle_system_post_link_object(
    e: &mut Engine,
    this: Ptr<BSMasterParticleSystem>,
    stream: Ptr,
) {
    engine_core::typed_call!(
        crate::nimain::FAMILY,
        0x00a5_c6a0,
        crate::nimain::object_net::post_link_object(
            e,
            crate::word_as(this),
            crate::word_as(stream)
        )
    );
    if stream_version(e, stream) < 0x10 {
        engine_core::typed_call!(
            crate::scene::FAMILY,
            0x00c5_de70,
            crate::scene::master::update_particle_system_list(e, crate::word_as(this))
        );
    }
}

// ---- Batch n067 ---------------------------------------------------------------------------

/// The class's `NiRTTI` record (`0120436c`): its first word is the class name the viewer
/// strings start with.
const RTTI: u32 = 0x0120_436c;
/// The viewer-string labels `"Index"` (`010c30e8`), `"Max Emitter Objs"` (`010c30d4`),
/// `"Emitter Objs"` (`010c30c4`) and `"No Name"` (`010c30bc`).
const INDEX_LABEL: u32 = 0x010c_30e8;
const MAX_EMITTERS_LABEL: u32 = 0x010c_30d4;
const EMITTERS_LABEL: u32 = 0x010c_30c4;
const NO_NAME_LABEL: u32 = 0x010c_30bc;

/// `uiIndex` (Xbox PDB, +0xC4 on PC) and `usMaxParticlesPerFrame` (+0xBC on PC).
const INDEX: u32 = 0xc4;
const MAX_PARTICLES_PER_FRAME: u32 = 0xbc;

/// The child array at +0xCC.
fn child_particles(this: Ptr<BSMasterParticleSystem>) -> Ptr<NiTArray> {
    Ptr::new(this.addr() + CHILD_PARTICLES)
}

/// Element `index` of the child array (its base read each time).
fn child_at(e: &Engine, this: Ptr<BSMasterParticleSystem>, index: u32) -> u32 {
    let elements = e.get(child_particles(this), NiTArray::m_pBase);
    e.mem.u32(elements.wrapping_add(index.wrapping_mul(4)))
}

/// Adds `string` to `strings` through a local word holding it, as the exe does.
fn add_viewer_string(e: &mut Engine, strings: Ptr, string: u32) {
    e.with_stack(4, |e, local| {
        e.mem.set_u32(local.addr(), string);
        engine_core::typed_call!(
            crate::ai::FAMILY,
            0x0096_a610,
            crate::ai::playercharacter_p4::fn_0096a610(
                e,
                crate::word_as(strings),
                crate::word_as(local)
            )
        );
    });
}

// Typed from 00c5e4d0
// Translation incomplete: 00c5e4d0 - the C++ exception frame (FS:[0] chain, unwind state 0) is not translated.
/// `BSMasterParticleSystem::CreateClone` (Xbox PDB; `RET 4`): a new system
/// (`operator new(0xe0)`, `00c5da70`; null when the allocation fails), then this system's
/// members copied into it ([`fn_00c5e560`], which runs on a null clone too). Returns the
/// clone.
pub fn bs_master_particle_system_create_clone(
    e: &mut Engine,
    this: Ptr<BSMasterParticleSystem>,
    cloning: Ptr,
) -> Ptr {
    let block = engine_core::typed_call!(crate::crt::FAMILY, 0x00aa_13e0, crate::crt::ni_file::allocate(e,crate::word_as(0xe0u32)); registers 0xe0u32).u32();
    let clone = if block == 0 {
        0
    } else {
        e.call(CONSTRUCTOR, &args![block]).u32()
    };
    typed_call!(
        FAMILY,
        0x00c5_e560,
        fn_00c5e560(e, this, Ptr::new(clone), cloning)
    );
    Ptr::new(clone)
}

// Typed from 00c5e560
/// Unnamed in the engine map (`RET 8`): the system's `CopyMembers` as `CreateClone` calls
/// it: the `NiNode` part (`00a5dc80`), then `usMaxEmitterObj` (+0xBA).
pub fn fn_00c5e560(e: &mut Engine, this: Ptr<BSMasterParticleSystem>, clone: Ptr, cloning: Ptr) {
    engine_core::typed_call!(
        crate::nimain::FAMILY,
        0x00a5_dc80,
        crate::nimain::node::copy_members(
            e,
            crate::word_as(this),
            crate::word_as(clone),
            crate::word_as(cloning)
        )
    );
    let maximum = e.get(this, BSMasterParticleSystem::usMaxEmitterObj);
    e.set(
        clone.cast::<BSMasterParticleSystem>(),
        BSMasterParticleSystem::usMaxEmitterObj,
        maximum,
    );
}

// Typed from 00c5e720
/// `BSMasterParticleSystem::RegisterStreamables` (Xbox PDB): `NiNode::RegisterStreamables`
/// (false when it fails), then each non-null child of the array (its size read for each
/// step) gets its slot 0x54 with the stream. True.
pub fn bs_master_particle_system_register_streamables(
    e: &mut Engine,
    this: Ptr<BSMasterParticleSystem>,
    stream: Ptr,
) -> bool {
    if !engine_core::abi::RetVal::into_ret(engine_core::typed_call!(
        crate::nimain::FAMILY,
        0x00a5_e5b0,
        crate::nimain::node::register_streamables(e, crate::word_as(this), crate::word_as(stream))
    ))
    .bool()
    {
        return false;
    }
    let mut index = 0u32;
    while index < u32::from(e.get(child_particles(this), NiTArray::m_usSize)) {
        let child = child_at(e, this, index);
        if child != 0 {
            e.vcall(child, 0x54, &args![stream]);
        }
        index += 1;
    }
    true
}

// Typed from 00c5e7a0
/// `BSMasterParticleSystem::SaveBinary` (Xbox PDB): `NiNode::SaveBinary`, `usMaxEmitterObj`
/// (`NiStreamSaveBinary<unsigned short>`), the child array's size as a word
/// (`NiStreamSaveBinary<unsigned int>` from a local), then each child (null ones too) through
/// the stream's slot 0x30.
pub fn bs_master_particle_system_save_binary(
    e: &mut Engine,
    this: Ptr<BSMasterParticleSystem>,
    stream: Ptr,
) {
    engine_core::typed_call!(
        crate::nimain::FAMILY,
        0x00a5_e880,
        crate::nimain::node::save_binary(e, crate::word_as(this), crate::word_as(stream))
    );
    engine_core::typed_call!(
        crate::scene::FAMILY,
        0x00a3_03a0,
        crate::scene::bsfurnituremarker::ni_stream_save_binary_unsigned_short(
            e,
            crate::word_as(stream),
            crate::word_as(this.addr() + 0xba)
        )
    );
    let size = u32::from(e.get(child_particles(this), NiTArray::m_usSize));
    e.with_stack(4, |e, local| {
        e.mem.set_u32(local.addr(), size);
        engine_core::typed_call!(
            crate::cell_refs::FAMILY,
            0x0044_adf0,
            crate::cell_refs::lifecycle::ni_stream_save_binary_u32(
                e,
                crate::word_as(stream),
                crate::word_as(local)
            )
        );
    });
    for index in 0..size {
        let child = child_at(e, this, index);
        e.vcall(stream.addr(), 0x30, &args![child]);
    }
}

// Typed from 00c5e830
/// `BSMasterParticleSystem::IsEqual` (Xbox PDB): `NiNode::IsEqual`; then the active and
/// maximum emitter counts (+0xB8, +0xBA), the index (+0xC4) and the particles per frame
/// (+0xBC) must match; the two emitter lists (+0xAC; next at +0, item at +8) must hold the
/// same items while both last; the child arrays must have the same size, null in the
/// same places, and each non-null child's slot 0x5c (`IsEqual`) must hold with the other's;
/// and both lists must have ended together.
pub fn bs_master_particle_system_is_equal(
    e: &mut Engine,
    this: Ptr<BSMasterParticleSystem>,
    other: Ptr<BSMasterParticleSystem>,
) -> bool {
    if !engine_core::abi::RetVal::into_ret(engine_core::typed_call!(
        crate::nimain::FAMILY,
        0x00a5_e600,
        crate::nimain::node::is_equal(e, crate::word_as(this), crate::word_as(other))
    ))
    .bool()
    {
        return false;
    }
    let mut own = e.get(this, BSMasterParticleSystem::lEmitterObjList);
    let mut theirs = e.get(other, BSMasterParticleSystem::lEmitterObjList);
    if e.get(this, BSMasterParticleSystem::usActiveEmitterObjCount)
        != e.get(other, BSMasterParticleSystem::usActiveEmitterObjCount)
        || e.get(this, BSMasterParticleSystem::usMaxEmitterObj)
            != e.get(other, BSMasterParticleSystem::usMaxEmitterObj)
        || e.mem.u32(this.addr() + INDEX) != e.mem.u32(other.addr() + INDEX)
        || e.mem.u16(this.addr() + MAX_PARTICLES_PER_FRAME)
            != e.mem.u16(other.addr() + MAX_PARTICLES_PER_FRAME)
    {
        return false;
    }
    while own != 0 && theirs != 0 {
        let own_item = e.mem.u32(own + 8);
        own = e.mem.u32(own);
        let their_item = e.mem.u32(theirs + 8);
        theirs = e.mem.u32(theirs);
        if own_item != their_item {
            return false;
        }
    }
    let size = u32::from(e.get(child_particles(this), NiTArray::m_usSize));
    if size != u32::from(e.get(child_particles(other), NiTArray::m_usSize)) {
        return false;
    }
    for index in 0..size {
        let mine = child_at(e, this, index);
        let their_child = child_at(e, other, index);
        if (mine != 0 && their_child == 0) || (mine == 0 && their_child != 0) {
            return false;
        }
        if mine != 0 && !e.vcall(mine, 0x5c, &args![their_child]).bool() {
            return false;
        }
    }
    own == 0 && theirs == 0
}

// Typed from 00c5e9f0
/// `BSMasterParticleSystem::GetViewerStrings` (Xbox PDB): `NiNode::GetViewerStrings`, then
/// strings for the class name (the first word of the `NiRTTI` record `0120436c`),
/// `"Index"` with `+0xc4`, `"Max Emitter Objs"` with `usMaxEmitterObj`, the label
/// `"Emitter Objs"`, and one per emitter of the list (+0xAC) with its name (its word at +8,
/// `"No Name"` when null) and the emitter itself, each added through `0096a610`.
pub fn bs_master_particle_system_get_viewer_strings(
    e: &mut Engine,
    this: Ptr<BSMasterParticleSystem>,
    strings: Ptr,
) {
    engine_core::typed_call!(
        crate::nimain::FAMILY,
        0x00a5_ea70,
        crate::nimain::node::get_viewer_strings(e, crate::word_as(this), crate::word_as(strings))
    );
    let name = e.mem.u32(RTTI);
    let string = engine_core::typed_call!(crate::nimain::FAMILY, 0x00a7_d330, crate::nimain::viewer_strings::class_name(e,crate::word_as(name)); registers name).u32();
    add_viewer_string(e, strings, string);
    let index = e.mem.u32(this.addr() + INDEX);
    let string = engine_core::typed_call!(crate::nimain::FAMILY, 0x00a7_d510, crate::nimain::viewer_strings::u32_value(e,crate::word_as(INDEX_LABEL),crate::word_as(index)); registers INDEX_LABEL, index)
        .u32();
    add_viewer_string(e, strings, string);
    let maximum = u32::from(e.get(this, BSMasterParticleSystem::usMaxEmitterObj));
    let string = engine_core::typed_call!(crate::nimain::FAMILY, 0x00a7_d490, crate::nimain::viewer_strings::u16_value(e,crate::word_as(MAX_EMITTERS_LABEL),crate::word_as(maximum)); registers MAX_EMITTERS_LABEL, maximum)
        .u32();
    add_viewer_string(e, strings, string);
    let string = engine_core::typed_call!(crate::nimain::FAMILY, 0x00a7_d330, crate::nimain::viewer_strings::class_name(e,crate::word_as(EMITTERS_LABEL)); registers EMITTERS_LABEL).u32();
    add_viewer_string(e, strings, string);
    let mut node = e.get(this, BSMasterParticleSystem::lEmitterObjList);
    while node != 0 {
        let item_at = node + 8;
        node = e.mem.u32(node);
        let emitter = e.mem.u32(item_at);
        let label = if e.mem.u32(emitter + 8) != 0 {
            e.mem.u32(emitter + 8)
        } else {
            NO_NAME_LABEL
        };
        let string = engine_core::typed_call!(crate::nimain::FAMILY, 0x00a7_d5a0, crate::nimain::viewer_strings::ptr_value(e,crate::word_as(label),crate::word_as(emitter)); registers label, emitter)
            .u32();
        add_viewer_string(e, strings, string);
    }
}

pub(super) fn registrations() -> Vec<(u32, AbiFn)> {
    vec![
        entry!(
            0x00c5_e4d0,
            bs_master_particle_system_create_clone(Ptr<BSMasterParticleSystem>, Ptr) -> Ptr
        ),
        entry!(
            0x00c5_e560,
            fn_00c5e560(Ptr<BSMasterParticleSystem>, Ptr, Ptr)
        ),
        entry!(
            0x00c5_e720,
            bs_master_particle_system_register_streamables(
                Ptr<BSMasterParticleSystem>,
                Ptr,
            ) -> bool
        ),
        entry!(
            0x00c5_e7a0,
            bs_master_particle_system_save_binary(Ptr<BSMasterParticleSystem>, Ptr)
        ),
        entry!(
            0x00c5_e830,
            bs_master_particle_system_is_equal(
                Ptr<BSMasterParticleSystem>,
                Ptr<BSMasterParticleSystem>,
            ) -> bool
        ),
        entry!(
            0x00c5_e9f0,
            bs_master_particle_system_get_viewer_strings(Ptr<BSMasterParticleSystem>, Ptr)
        ),
        entry!(0x00c5_ec90, fn_00c5ec90(Ptr)-> u32),
        entry!(0x00c5_e5a0, fn_00c5e5a0()-> Ptr),
        entry!(
            0x00c5_e620,
            bs_master_particle_system_load_binary(Ptr<BSMasterParticleSystem>, Ptr)
        ),
        entry!(
            0x00c5_e660,
            bs_master_particle_system_link_object(Ptr<BSMasterParticleSystem>, Ptr)
        ),
        entry!(
            0x00c5_e6f0,
            bs_master_particle_system_post_link_object(Ptr<BSMasterParticleSystem>, Ptr)
        ),
    ]
}
