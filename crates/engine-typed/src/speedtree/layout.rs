//! The classes of the SpeedTree family's billboard-leaf and leaf-info units, once each, at their PC
//! offsets. Names marked (Xbox PDB) are the prototype's; the PC `std::vector` and `std::string`
//! carry two more words in front of their pointers, so the fields after them sit at the PC offsets.

use crate::image;
use engine_core::ptr::{Inline, Ptr};

image! {
    /// `CVec3` (Xbox PDB), three `float`s.
    pub struct CVec3 / CVec3Image: 0xc {
        0x00 x: f32,
        0x04 y: f32,
        0x08 z: f32,
    }

    /// `CBillboardLeaf` (Xbox PDB), 0x4c bytes; a `CIdvCamera` base (vtable,
    /// `m_cPosition`) and the leaf's own fields.
    pub struct CBillboardLeaf / CBillboardLeafImage: 0x4c {
        /// The vtable.
        0x00 vtable: u32,
        /// `m_cPosition` (Xbox PDB, `CIdvCamera`): `CVec3`.
        0x04 m_cPosition: Inline<CVec3> = CVec3Image,
        /// `m_ucAngleIndex` (Xbox PDB).
        0x10 m_ucAngleIndex: u8,
        0x11 padding_11: [u8; 3],
        /// `m_lColor` (Xbox PDB): `0xAABBGGRR`.
        0x14 m_lColor: u32,
        /// `m_ucColorScale` (Xbox PDB).
        0x18 m_ucColorScale: u8,
        0x19 padding_19: [u8; 3],
        /// `m_cNormal` (Xbox PDB): `CVec3`.
        0x1C m_cNormal: Inline<CVec3> = CVec3Image,
        /// `m_cTangent` (Xbox PDB): `CVec3`.
        0x28 m_cTangent: Inline<CVec3> = CVec3Image,
        /// `m_cBinormal` (Xbox PDB): `CVec3`.
        0x34 m_cBinormal: Inline<CVec3> = CVec3Image,
        /// `m_ucTextureIndex` (Xbox PDB).
        0x40 m_ucTextureIndex: u8,
        0x41 padding_41: [u8; 3],
        /// `m_fWindWeight` (Xbox PDB).
        0x44 m_fWindWeight: f32,
        /// `m_nWindGroup` (Xbox PDB).
        0x48 m_nWindGroup: i32,
    }

    /// `CTreeFileAccess` (Xbox PDB `m_nIndex`, `m_vMemory`): the read position and the byte
    /// vector (the PC `std::vector` has a proxy word, then first, last and end).
    pub struct CTreeFileAccess / CTreeFileAccessImage: 0x1c {
        /// `m_nIndex` (Xbox PDB): the next byte to read.
        0x00 m_nIndex: u32,
        /// The container proxy (iterator checking).
        0x04 proxy: u32,
        0x08 padding_08: [u32; 2],
        /// `m_vMemory._Myfirst`: `unsigned char*`.
        0x10 m_vMemoryFirst: Ptr,
        /// `m_vMemory._Mylast`: `unsigned char*`.
        0x14 m_vMemoryLast: Ptr,
        /// `m_vMemory._Myend`: `unsigned char*`.
        0x18 m_vMemoryEnd: Ptr,
    }

    /// `SIdvLeafTexture` (Xbox PDB), 0x54 bytes; the PC layout is the same.
    /// The filename (`CIdvFilename`, a `std::string`) is at +0x14.
    pub struct SIdvLeafTexture / SIdvLeafTextureImage: 0x54 {
        /// `m_bBlossom` (Xbox PDB).
        0x00 m_bBlossom: u8,
        0x01 padding_01: [u8; 3],
        /// `m_cColor` (Xbox PDB).
        0x04 m_cColor: Inline<CVec3> = CVec3Image,
        /// `m_fColorVariance` (Xbox PDB).
        0x10 m_fColorVariance: f32,
        /// `m_cFilename` (Xbox PDB): a `std::string`, 0x1c bytes on the PC.
        0x14 m_cFilename: [u32; 7],
        /// `m_cOrigin` (Xbox PDB).
        0x30 m_cOrigin: Inline<CVec3> = CVec3Image,
        /// `m_cSize` (Xbox PDB).
        0x3C m_cSize: Inline<CVec3> = CVec3Image,
        /// `m_cSizeUsed` (Xbox PDB).
        0x48 m_cSizeUsed: Inline<CVec3> = CVec3Image,
    }

    /// The PC `std::vector<SIdvLeafTexture>` as the code reads it: the
    /// iterator-debugging proxy word, then the first, last and end
    /// pointers.
    pub struct LeafTextureVector / LeafTextureVectorImage: 0x18 {
        /// The container proxy (iterator checking).
        0x00 proxy: u32,
        0x04 padding_04: [u32; 2],
        /// `_Myfirst`.
        0x0C first: u32,
        /// `_Mylast`.
        0x10 last: u32,
        /// `_Myend`.
        0x14 end: u32,
    }

    /// `SIdvLeafInfo` (Xbox PDB) on PC, 0x58 bytes; the fields from
    /// `m_fSpacingTolerance` on are 8 bytes after the Xbox offsets.
    pub struct SIdvLeafInfo / SIdvLeafInfoImage: 0x58 {
        /// `m_bDimming` (Xbox PDB).
        0x00 m_bDimming: u8,
        0x01 padding_01: [u8; 3],
        /// `m_fDimmingScalar` (Xbox PDB).
        0x04 m_fDimmingScalar: f32,
        0x08 padding_08: [u8; 4],
        /// `m_eCollisionType` (Xbox PDB).
        0x0C m_eCollisionType: i32,
        /// `m_vLeafTextures` (Xbox PDB).
        0x10 m_vLeafTextures: Inline<LeafTextureVector> = LeafTextureVectorImage,
        /// `m_fSpacingTolerance` (Xbox PDB, +0x20).
        0x28 m_fSpacingTolerance: f32,
        /// `m_fBlossomDistance` (Xbox PDB, +0x24).
        0x2C m_fBlossomDistance: f32,
        /// `m_fBlossomWeighting` (Xbox PDB, +0x28).
        0x30 m_fBlossomWeighting: f32,
        /// `m_nBlossomLevel` (Xbox PDB, +0x2c).
        0x34 m_nBlossomLevel: i32,
        0x38 padding_38: [u8; 8],
        /// `m_nNumRockingGroups` (Xbox PDB, +0x38).
        0x40 m_nNumRockingGroups: i32,
        /// `m_nNumLeafLodLevels` (Xbox PDB, +0x3c).
        0x44 m_nNumLeafLodLevels: i32,
        /// `m_nNumTextures` (Xbox PDB, +0x40).
        0x48 m_nNumTextures: i32,
        /// `m_pLeafVertexes` (Xbox PDB, +0x44): `float**`, one table per
        /// leaf LOD level.
        0x4C m_pLeafVertexes: Ptr,
        /// `m_pLeafTexCoords` (Xbox PDB, +0x48): `float*`.
        0x50 m_pLeafTexCoords: Ptr,
        /// `m_pTimeOffsets` (Xbox PDB, +0x4c): `float*`.
        0x54 m_pTimeOffsets: Ptr,
    }
}
