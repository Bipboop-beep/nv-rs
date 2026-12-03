//! The Xbox PDB source unit `SpeedTree/leafinfo`, native: `SIdvLeafInfo`'s table builder and its
//! parse (the general fields, the texture block and each texture's tags), `SIdvLeafTexture`'s
//! constructor and the leaf-texture vector's resize.
//!
//! The family runs on both thread kinds ([`super::SPEEDTREE`] is `Threads::Both`). **Floats.** The
//! operations the translation writes as `f64` arithmetic stay `f64`; a float it stores is narrowed
//! through engine-core's x87 store, and a float copied through the x87 stack is quieted as the x87
//! quiets it.

use engine_core::abi::Arg;
use engine_core::ptr::Ptr;
use engine_core::x87::{x87_quiet, x87_quiet_bits};
use engine_core::{args, typed_call, Engine};

use super::layout::{CVec3, SIdvLeafInfo, SIdvLeafTexture};
use super::FAMILY;

/// `operator new(size)` (`cdecl`).
const OPERATOR_NEW: u32 = 0x0040_1000;
/// `std::basic_string<char>::basic_string(const char*)` (`thiscall`).
const STRING_FROM_C_STRING: u32 = 0x0044_a4c0;
/// `std::basic_string` copy constructor (`thiscall`: `this`, the source).
const STRING_COPY: u32 = 0x0044_a500;
/// `std::basic_string::assign(const string&, pos, count)` (`thiscall`).
const STRING_ASSIGN: u32 = 0x0044_a580;
/// `std::basic_string::_Tidy(built, new_size)` (`thiscall`).
const STRING_TIDY: u32 = 0x0044_a730;
/// The exception constructor `Parse` throws with (`thiscall`: the string
/// and a `bool`; unnamed in the engine map, `SpeedTree/speedtreert`).
const PARSE_ERROR_FROM_STRING: u32 = 0x00b0_9480;
/// `_CxxThrowException(object, throw_info)`.
const CXX_THROW_EXCEPTION: u32 = 0x00ec_7894;
/// The CRT's invalid-parameter handler (`cdecl`, no arguments) that the
/// vector's iterator checks call.
const INVALID_PARAMETER: u32 = 0x00ec_7c56;
/// `CIdvRandom::CIdvRandom` (`thiscall`, `00b3f100`).
const RANDOM_CONSTRUCTOR: u32 = 0x00b3_f100;
/// `CIdvRandom::GetUniform` (`thiscall`: `this`, from, to; `float` in ST0).
const RANDOM_GET_UNIFORM: u32 = 0x00b3_f130;
/// The `CIdvRandom` destructor (`thiscall`, unnamed in the engine map).
const RANDOM_DESTRUCTOR: u32 = 0x00aa_7830;
/// `CTreeFileAccess::ParseInt` (Xbox PDB, `thiscall`).
const PARSE_INT: u32 = 0x00b3_ed80;
/// `CTreeFileAccess::ParseFloat` (Xbox PDB, `thiscall`; `float` in ST0).
const PARSE_FLOAT: u32 = 0x00b3_ed20;
/// `CTreeFileAccess::ParseBool` (`thiscall`; the byte in `AL`, 0 or 1;
/// unnamed in the engine map).
const PARSE_BOOL: u32 = 0x00b0_6180;
/// `CTreeFileAccess::ParseVector3` (Xbox PDB, `thiscall`: `this`, the
/// result buffer; returns it).
const PARSE_VECTOR3: u32 = 0x00b3_ef80;
/// `CTreeFileAccess::ParseString` (Xbox PDB, `thiscall`: `this`, the result
/// string; returns it).
const PARSE_STRING: u32 = 0x00b3_ee40;
/// `CIdvFilename::NoPath` (Xbox PDB, `thiscall`: the filename, the result
/// string; returns it).
const FILENAME_NO_PATH: u32 = 0x00b0_9f90;
/// `std::vector<SIdvLeafTexture>::clear()` (`thiscall`; an erase of the
/// whole range, unnamed in the engine map).
const TEXTURE_VECTOR_CLEAR: u32 = 0x00b2_df90;
/// `SIdvLeafTexture` copy construction into raw memory (`thiscall`: the
/// destination; the source; unnamed in the engine map).
const TEXTURE_COPY: u32 = 0x00b2_e680;
/// The vector's insert-n-copies (`thiscall`: iterator proxy, iterator
/// position, count, the address of the value; unnamed in the engine map).
const TEXTURE_VECTOR_INSERT: u32 = 0x00b3_dbd0;
/// The vector iterator's `operator+=` (`thiscall`: the iterator, the count
/// of elements; unnamed in the engine map).
const TEXTURE_ITERATOR_ADVANCE: u32 = 0x00b3_e390;
/// The vector's erase of a range (`thiscall`: the result iterator, first
/// proxy and position, last proxy and position; unnamed in the engine map).
const TEXTURE_VECTOR_ERASE: u32 = 0x00b2_e250;

/// `10000.0f`: the end of the range the time offsets are drawn from.
const TIME_OFFSET_RANGE: u32 = 0x0102_2958;
/// `0.8f`: the default leaf colour.
const DEFAULT_COLOR: u32 = 0x0103_0ff0;
/// `0.2f`: the default colour variance.
const DEFAULT_COLOR_VARIANCE: u32 = 0x0101_df44;
/// `0.5f`: the default origin's x.
const DEFAULT_ORIGIN_X: u32 = 0x0101_6248;
/// The default size (x and y).
const DEFAULT_SIZE: u32 = 0x010a_587c;
/// `10.0f`: the default used size (x and y).
const DEFAULT_SIZE_USED: u32 = 0x0101_7b78;
/// `std::string::npos`.
const STRING_NPOS: u32 = 0x0101_73f0;
/// `"malformed general leaf information"`.
const MESSAGE_MALFORMED_GENERAL: u32 = 0x010a_5834;
/// `"malformed single leaf information"`.
const MESSAGE_MALFORMED_SINGLE: u32 = 0x010a_5858;
/// The throw information of the parse-error exception.
const PARSE_THROW_INFO: u32 = 0x0117_0384;

/// An `SIdvLeafTexture` passed by value: its 21 words, as the code pushes
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeafTextureArg(pub [u32; 21]);

impl Arg for LeafTextureArg {
    const WORDS: usize = 21;
    fn take(words: &[u32], i: &mut usize) -> Self {
        let mut value = [0u32; 21];
        for word in value.iter_mut() {
            *word = u32::take(words, i);
        }
        LeafTextureArg(value)
    }
    fn put(self, out: &mut Vec<u32>) {
        out.extend_from_slice(&self.0);
    }
}

/// `count * element` for `operator new`: the product, or all ones when it
/// overflows 32 bits (`MUL`, `SETO`, `NEG`, `OR`).
fn array_size(count: u32, element: u32) -> u32 {
    count.saturating_mul(element)
}

/// Copies `words` 32-bit words from `from` to `to`.
fn copy_words(e: &mut Engine, from: u32, to: u32, words: u32) {
    for i in 0..words {
        let word = e.mem.u32(from.wrapping_add(4 * i));
        e.mem.set_u32(to.wrapping_add(4 * i), word);
    }
}

/// Stores the float at `global` (`FLD`, `FSTP`: a signalling NaN comes back
/// quiet) to `to`.
fn store_global_float(e: &mut Engine, global: u32, to: u32) {
    let bits = x87_quiet_bits(e.mem.u32(global));
    e.mem.set_u32(to, bits);
}

// Typed from 00b3cf40
/// `SIdvLeafInfo::InitTables` (identified from the Xbox PDB layout it
/// fills; the engine map has no name): records the texture count and builds
/// the leaf tables.
///
/// * the time offsets: one uniform draw in `[0, 10000)` per rocking group;
/// * the texture coordinates: for each of `2 * count` quads, the 8 floats
///   0, 1, 1, 1, 1, 0, 0, 0;
/// * the leaf vertexes: one table per leaf LOD level of
///   `2 * count * rocking groups * 16` floats, all zero.
///
/// Every allocation size is the element count times 4, or all ones when
/// that overflows. A local `CIdvRandom` is made for the draws and destroyed
/// at the end.
pub fn sidv_leaf_info_init_tables(e: &mut Engine, this: Ptr<SIdvLeafInfo>, count: i32) {
    e.set(this, SIdvLeafInfo::m_nNumTextures, count);
    let rocking_groups = e.get(this, SIdvLeafInfo::m_nNumRockingGroups);
    let size = array_size(rocking_groups as u32, 4);
    let time_offsets = e.call(OPERATOR_NEW, &args![size]).u32();
    e.set(this, SIdvLeafInfo::m_pTimeOffsets, Ptr::new(time_offsets));

    // The exe's frame (`EBP` frame, exception record, `SUB ESP,0x30`, the cookie): 0x40 bytes,
    // the random generator (one byte) at +0x2b (`EBP-0x15`).
    e.with_stack(0x40, |e, frame| {
        let random = frame.addr() + 0x2b;
        e.call(RANDOM_CONSTRUCTOR, &args![random]);
        let mut i: i32 = 0;
        while i < e.get(this, SIdvLeafInfo::m_nNumRockingGroups) {
            let end = x87_quiet(e.global::<f32>(TIME_OFFSET_RANGE));
            let drawn = e
                .call(RANDOM_GET_UNIFORM, &args![random, 0.0f32, end])
                .f32();
            let table = e.get(this, SIdvLeafInfo::m_pTimeOffsets).addr();
            e.mem
                .set_f32(table.wrapping_add((i as u32).wrapping_mul(4)), drawn);
            i = i.wrapping_add(1);
        }

        let size = array_size((count as u32) << 4, 4);
        let tex_coords = e.call(OPERATOR_NEW, &args![size]).u32();
        e.set(this, SIdvLeafInfo::m_pLeafTexCoords, Ptr::new(tex_coords));
        let mut cursor = tex_coords;
        let mut i: i32 = 0;
        while i < count.wrapping_shl(1) {
            for value in [0.0f32, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0] {
                e.mem.set_f32(cursor, value);
                cursor = cursor.wrapping_add(4);
            }
            i = i.wrapping_add(1);
        }

        let lod_levels = e.get(this, SIdvLeafInfo::m_nNumLeafLodLevels);
        let size = array_size(lod_levels as u32, 4);
        let vertexes = e.call(OPERATOR_NEW, &args![size]).u32();
        e.set(this, SIdvLeafInfo::m_pLeafVertexes, Ptr::new(vertexes));
        let rocking_groups = e.get(this, SIdvLeafInfo::m_nNumRockingGroups);
        let floats = (count.wrapping_shl(1).wrapping_mul(rocking_groups)).wrapping_shl(4);
        let mut level: i32 = 0;
        while level < e.get(this, SIdvLeafInfo::m_nNumLeafLodLevels) {
            let size = array_size(floats as u32, 4);
            let table = e.call(OPERATOR_NEW, &args![size]).u32();
            let tables = e.get(this, SIdvLeafInfo::m_pLeafVertexes).addr();
            e.mem
                .set_u32(tables.wrapping_add((level as u32).wrapping_mul(4)), table);
            let mut j: i32 = 0;
            while j < floats {
                let tables = e.get(this, SIdvLeafInfo::m_pLeafVertexes).addr();
                let table = e
                    .mem
                    .u32(tables.wrapping_add((level as u32).wrapping_mul(4)));
                e.mem
                    .set_f32(table.wrapping_add((j as u32).wrapping_mul(4)), 0.0);
                j = j.wrapping_add(1);
            }
            level = level.wrapping_add(1);
        }
        e.call(RANDOM_DESTRUCTOR, &args![random]);
    });
}

// Typed from 00b3d720
/// `SIdvLeafTexture::SIdvLeafTexture` (identified from the Xbox PDB layout
/// it fills; the engine map has no name): not a blossom, colour (0.8, 0.8,
/// 0.8), colour variance 0.2, an empty filename, origin (0.5, 1, 0), size
/// (`DEFAULT_SIZE`, `DEFAULT_SIZE`, 0) and used size (10, 10, 0). Returns
/// `this`.
pub fn fn_00b3d720(e: &mut Engine, this: Ptr<SIdvLeafTexture>) -> Ptr<SIdvLeafTexture> {
    e.set(this, SIdvLeafTexture::m_bBlossom, 0);
    let color = this.at(SIdvLeafTexture::m_cColor);
    store_global_float(e, DEFAULT_COLOR, color.addr());
    store_global_float(e, DEFAULT_COLOR, color.addr() + 4);
    store_global_float(e, DEFAULT_COLOR, color.addr() + 8);
    let variance = x87_quiet(e.global::<f32>(DEFAULT_COLOR_VARIANCE));
    e.set(this, SIdvLeafTexture::m_fColorVariance, variance);
    e.call(STRING_TIDY, &args![this.byte_add(0x14), false, 0u32]);
    let origin = this.at(SIdvLeafTexture::m_cOrigin);
    store_global_float(e, DEFAULT_ORIGIN_X, origin.addr());
    e.set(origin, CVec3::y, 1.0);
    e.set(origin, CVec3::z, 0.0);
    let size = this.at(SIdvLeafTexture::m_cSize);
    store_global_float(e, DEFAULT_SIZE, size.addr());
    store_global_float(e, DEFAULT_SIZE, size.addr() + 4);
    e.set(size, CVec3::z, 0.0);
    let used = this.at(SIdvLeafTexture::m_cSizeUsed);
    store_global_float(e, DEFAULT_SIZE_USED, used.addr());
    store_global_float(e, DEFAULT_SIZE_USED, used.addr() + 4);
    e.set(used, CVec3::z, 0.0);
    this
}

/// The vector's iterator check (`_Orphan`/range check of the debug
/// runtime): the invalid-parameter handler runs when the vector is null,
/// the position is before the first element or after the last. The handler
/// does not return in the exe; the code after it is the normal path.
fn check_iterator(e: &mut Engine, vector: u32, position: u32) {
    let first = e.mem.u32(vector.wrapping_add(0x0c));
    let last = e.mem.u32(vector.wrapping_add(0x10));
    if vector == 0 || first > position || position > last {
        e.call(INVALID_PARAMETER, &args![]);
    }
}

/// The number of elements in the vector at `vector`: `(last - first) / 0x54`
/// with a signed division.
fn texture_vector_size(e: &mut Engine, vector: u32) -> u32 {
    let first = e.mem.u32(vector.wrapping_add(0x0c));
    let last = e.mem.u32(vector.wrapping_add(0x10));
    ((last.wrapping_sub(first) as i32) / 0x54) as u32
}

// Typed from 00b3d910
/// `std::vector<SIdvLeafTexture>::resize(new_size, value)` (`thiscall`, the
/// value passed by value; unnamed in the engine map): grows with copies of
/// `value` (the insert at the end) or erases the elements from `new_size`
/// on. The sizes are compared as unsigned numbers, so a vector whose last
/// pointer is before its first one takes the erase path.
pub fn texture_vector_resize(e: &mut Engine, this: Ptr, new_size: u32, value: LeafTextureArg) {
    // The exe's frame (`EBP` frame, exception record, `SUB ESP,0xc8`, the cookie): 0xd8 bytes
    // below `EBP`, then the saved `EBP`, the return address, `new_size` (+0xe0) and the texture
    // passed by value (+0xe4, `EBP+0xc`), which is the copy inserted. The advanced iterator at
    // +0x74 (`EBP-0x64`) and the erase result at +0x88 (`EBP-0x50`).
    e.with_stack(0x138, |e, frame| {
        resize_in_frame(e, this, new_size, value, frame.addr())
    });
}

/// [`texture_vector_resize`] in the exe's frame (`frame` is its lowest address).
fn resize_in_frame(e: &mut Engine, this: Ptr, new_size: u32, value: LeafTextureArg, frame: u32) {
    let vector = this.addr();
    e.mem.set_u32(frame + 0xe0, new_size);
    for (i, word) in (0u32..).zip(value.0.iter()) {
        e.mem.set_u32(frame + 0xe4 + 4 * i, *word);
    }
    if texture_vector_size(e, vector) < new_size {
        let last = e.mem.u32(vector.wrapping_add(0x10));
        check_iterator(e, vector, last);
        let proxy = e.mem.u32(vector);
        let missing = new_size.wrapping_sub(texture_vector_size(e, vector));
        let copy = frame + 0xe4;
        e.call(
            TEXTURE_VECTOR_INSERT,
            &args![this, proxy, last, missing, copy],
        );
    } else if new_size < texture_vector_size(e, vector) {
        let last = e.mem.u32(vector.wrapping_add(0x10));
        check_iterator(e, vector, last);
        let last_proxy = e.mem.u32(vector);
        let first = e.mem.u32(vector.wrapping_add(0x0c));
        check_iterator(e, vector, first);
        let first_proxy = e.mem.u32(vector);
        let iterator = frame + 0x74;
        e.mem.set_u32(iterator, first_proxy);
        e.mem.set_u32(iterator + 4, first);
        e.call(TEXTURE_ITERATOR_ADVANCE, &args![iterator, new_size]);
        let erase_proxy = e.mem.u32(iterator);
        let erase_position = e.mem.u32(iterator + 4);
        let result = frame + 0x88;
        e.call(
            TEXTURE_VECTOR_ERASE,
            &args![this, result, erase_proxy, erase_position, last_proxy, last],
        );
    }
    // b3db23..b3db36: the by-value texture's string (EBP+0x20) is tidied before the return.
    e.call(STRING_TIDY, &args![frame + 0xf8, true, 0u32]);
}

/// Throws the parse-error exception with `message` (`"malformed ..."`):
/// the message string, the exception built from it, `_CxxThrowException`.
/// `text` and `exception` are the two locals of the throw site in `00b3d1b0`'s frame.
fn throw_malformed(e: &mut Engine, message: u32, text: u32, exception: u32) -> ! {
    e.call(STRING_FROM_C_STRING, &args![text, message]);
    e.call(PARSE_ERROR_FROM_STRING, &args![exception, text, 0u32]);
    e.call(CXX_THROW_EXCEPTION, &args![exception, PARSE_THROW_INFO]);
    unreachable!("__CxxThrowException does not return (00ec7894)")
}

/// Reads a `CVec3` from the file into the three words at `to`, through the local `buffer`.
fn parse_vector3_into(e: &mut Engine, file: Ptr, to: u32, buffer: u32) {
    let parsed = e.call(PARSE_VECTOR3, &args![file, buffer]).u32();
    copy_words(e, parsed, to, 3);
}

/// The offsets in `00b3d1b0`'s frame, which starts at `EBP-0x384` (see
/// [`sidv_leaf_info_parse`]).
mod parse_frame {
    /// The texture being parsed (`EBP-0x74`).
    pub const TEXTURE: u32 = 0x310;
    /// The vector buffers of the colour, origin, size and used size (`EBP-0x80`, `-0xc8`,
    /// `-0xd4`, `-0xe0`).
    pub const COLOR: u32 = 0x304;
    pub const ORIGIN: u32 = 0x2bc;
    pub const SIZE: u32 = 0x2b0;
    pub const USED_SIZE: u32 = 0x2a4;
    /// The parsed filename, its copy and the name without the path (`EBP-0x1e0`, `-0x9c`,
    /// `-0xbc`).
    pub const PARSED: u32 = 0x1a4;
    pub const COPY: u32 = 0x2e8;
    pub const NAME: u32 = 0x2c8;
    /// The texture throw's message and exception (`EBP-0x124`, `-0x108`).
    pub const TEXTURE_TEXT: u32 = 0x260;
    pub const TEXTURE_EXCEPTION: u32 = 0x27c;
    /// The general throw's message and exception (`EBP-0x168`, `-0x14c`).
    pub const GENERAL_TEXT: u32 = 0x21c;
    pub const GENERAL_EXCEPTION: u32 = 0x238;
}

/// One leaf texture's tag/value pairs, read from the file into the texture
/// at `texture` (a default-constructed local) until the tag 0x3f0. The
/// first value read is a discarded index, the second the first tag. Tags
/// 0xfa0 (the blossom flag), 0xfa1 (colour), 0xfa2 (colour variance), 0xfa3
/// (the filename, reduced to its name without the path), 0xfa4 (origin),
/// 0xfa5 (size) and 0xfa6 (used size) fill the fields; 0xfa7 reads a float
/// and drops it. Any other tag throws `"malformed single leaf information"`.
/// `frame` is `00b3d1b0`'s frame ([`parse_frame`]).
fn parse_texture(e: &mut Engine, file: Ptr, texture: Ptr<SIdvLeafTexture>, frame: u32) {
    let _discarded = e.call(PARSE_INT, &args![file]).u32();
    let mut tag = e.call(PARSE_INT, &args![file]).u32();
    loop {
        match tag.wrapping_sub(0xfa0) {
            0 => {
                let blossom = e.call(PARSE_BOOL, &args![file]).u8();
                e.set(texture, SIdvLeafTexture::m_bBlossom, blossom);
            }
            1 => parse_vector3_into(e, file, texture.addr() + 0x04, frame + parse_frame::COLOR),
            2 => {
                let variance = e.call(PARSE_FLOAT, &args![file]).f32();
                e.set(texture, SIdvLeafTexture::m_fColorVariance, variance);
            }
            3 => {
                let npos = e.mem.u32(STRING_NPOS);
                let filename = texture.addr() + 0x14;
                let parsed = frame + parse_frame::PARSED;
                e.call(PARSE_STRING, &args![file, parsed]);
                let copy = frame + parse_frame::COPY;
                e.call(STRING_COPY, &args![copy, parsed]);
                e.call(STRING_TIDY, &args![parsed, true, 0u32]);
                e.call(STRING_ASSIGN, &args![filename, copy, 0u32, npos]);
                e.call(STRING_TIDY, &args![copy, true, 0u32]);
                let name = frame + parse_frame::NAME;
                let reduced = e.call(FILENAME_NO_PATH, &args![filename, name]).u32();
                e.call(STRING_ASSIGN, &args![filename, reduced, 0u32, npos]);
                e.call(STRING_TIDY, &args![name, true, 0u32]);
            }
            4 => parse_vector3_into(e, file, texture.addr() + 0x30, frame + parse_frame::ORIGIN),
            5 => parse_vector3_into(e, file, texture.addr() + 0x3c, frame + parse_frame::SIZE),
            6 => parse_vector3_into(
                e,
                file,
                texture.addr() + 0x48,
                frame + parse_frame::USED_SIZE,
            ),
            7 => {
                e.call(PARSE_FLOAT, &args![file]);
            }
            _ => throw_malformed(
                e,
                MESSAGE_MALFORMED_SINGLE,
                frame + parse_frame::TEXTURE_TEXT,
                frame + parse_frame::TEXTURE_EXCEPTION,
            ),
        }
        tag = e.call(PARSE_INT, &args![file]).u32();
        if tag == 0x3f0 {
            break;
        }
    }
}

/// The texture block (tag 0x3f1): a discarded value and the texture count,
/// the vector cleared and resized to the count with default textures, then
/// each texture parsed into a default local and copied into place; one more
/// value (the block's end tag) is read and dropped.
/// `frame` is `00b3d1b0`'s frame ([`parse_frame`]); the default texture is built in the
/// outgoing argument area 0x54 bytes below it (`SUB ESP,0x54`, 00b3d34d), under the pushed
/// count.
fn parse_textures(e: &mut Engine, this: Ptr<SIdvLeafInfo>, file: Ptr, frame: u32) {
    let _discarded = e.call(PARSE_INT, &args![file]).u32();
    let count = e.call(PARSE_INT, &args![file]).i32();
    let vector = this.at(SIdvLeafInfo::m_vLeafTextures);
    e.call(TEXTURE_VECTOR_CLEAR, &args![vector]);
    let default = frame.wrapping_sub(0x54);
    let _: Ptr<SIdvLeafTexture> =
        typed_call!(FAMILY, 0x00b3_d720, fn_00b3d720(e, Ptr::new(default)));
    let mut value = [0u32; 21];
    for (i, word) in (0u32..).zip(value.iter_mut()) {
        *word = e.mem.u32(default + 4 * i);
    }
    typed_call!(
        FAMILY,
        0x00b3_d910,
        texture_vector_resize(e, vector.cast(), count as u32, LeafTextureArg(value))
    );

    let mut i: i32 = 0;
    while i < count {
        let local = Ptr::<SIdvLeafTexture>::new(frame + parse_frame::TEXTURE);
        let _: Ptr<SIdvLeafTexture> = typed_call!(FAMILY, 0x00b3_d720, fn_00b3d720(e, local));
        parse_texture(e, file, local, frame);
        let textures = vector.addr();
        let size = texture_vector_size(e, textures);
        if (i as u32) >= size {
            e.call(INVALID_PARAMETER, &args![]);
        }
        let destination = (i as u32)
            .wrapping_mul(0x54)
            .wrapping_add(e.mem.u32(textures.wrapping_add(0x0c)));
        e.call(TEXTURE_COPY, &args![destination, local]);
        e.call(STRING_TIDY, &args![local.byte_add(0x14), true, 0u32]);
        i = i.wrapping_add(1);
    }
    let _end = e.call(PARSE_INT, &args![file]).u32();
}

// Typed from 00b3d1b0
/// `SIdvLeafInfo::Parse` (Xbox PDB, `thiscall` with the file as the one
/// stack argument): reads the leaf block from the tree file into `this`.
/// The first tag is processed before any end test; after each value the
/// next tag is read and 0x3ed ends the block.
///
/// * 0xbb8 reads a float into the blossom distance; 0xbb9 an integer into the
///   blossom level; 0xbba a float into the blossom weighting; 0xbbf a float
///   into the spacing tolerance; 0xbc0 an integer into the collision type;
///   0xbc1 a byte into the dimming flag; 0xbc2 a float into the dimming
///   scalar;
/// * 0xbbb and 0xbbe read a byte, 0xbbc and 0xbbd a float, and drop them;
/// * 0x3f1 is the texture block ([`parse_textures`]);
/// * any other tag throws `"malformed general leaf information"`.
pub fn sidv_leaf_info_parse(e: &mut Engine, this: Ptr<SIdvLeafInfo>, file: Ptr) {
    // The exe's frame (`EBP` frame, exception record, `SUB ESP,0x374`, the cookie): 0x384 bytes,
    // with 0x58 bytes of outgoing arguments below it for the texture resize.
    e.with_stack(0x58 + 0x384, |e, raw| {
        parse_in_frame(e, this, file, raw.addr() + 0x58)
    });
}

/// [`sidv_leaf_info_parse`] in the exe's frame (`frame` is its lowest address).
fn parse_in_frame(e: &mut Engine, this: Ptr<SIdvLeafInfo>, file: Ptr, frame: u32) {
    let mut tag = e.call(PARSE_INT, &args![file]).u32();
    loop {
        match tag {
            0xbb8 => {
                let value = e.call(PARSE_FLOAT, &args![file]).f32();
                e.set(this, SIdvLeafInfo::m_fBlossomDistance, value);
            }
            0x3f1 => parse_textures(e, this, file, frame),
            0xbb9 => {
                let value = e.call(PARSE_INT, &args![file]).i32();
                e.set(this, SIdvLeafInfo::m_nBlossomLevel, value);
            }
            0xbba => {
                let value = e.call(PARSE_FLOAT, &args![file]).f32();
                e.set(this, SIdvLeafInfo::m_fBlossomWeighting, value);
            }
            0xbbb | 0xbbe => {
                e.call(PARSE_BOOL, &args![file]);
            }
            0xbbc | 0xbbd => {
                e.call(PARSE_FLOAT, &args![file]);
            }
            0xbbf => {
                let value = e.call(PARSE_FLOAT, &args![file]).f32();
                e.set(this, SIdvLeafInfo::m_fSpacingTolerance, value);
            }
            0xbc0 => {
                let value = e.call(PARSE_INT, &args![file]).i32();
                e.set(this, SIdvLeafInfo::m_eCollisionType, value);
            }
            0xbc1 => {
                let value = e.call(PARSE_BOOL, &args![file]).u8();
                e.set(this, SIdvLeafInfo::m_bDimming, value);
            }
            0xbc2 => {
                let value = e.call(PARSE_FLOAT, &args![file]).f32();
                e.set(this, SIdvLeafInfo::m_fDimmingScalar, value);
            }
            _ => throw_malformed(
                e,
                MESSAGE_MALFORMED_GENERAL,
                frame + parse_frame::GENERAL_TEXT,
                frame + parse_frame::GENERAL_EXCEPTION,
            ),
        }
        tag = e.call(PARSE_INT, &args![file]).u32();
        if tag == 0x3ed {
            break;
        }
    }
}
