//! VPK directories (formats/vpk.ts). The types; the parser and an `AssetSource` over an index are to be written.

/// `0x55aa1234`.
pub const VPK_SIGNATURE: u32 = 0x55aa_1234;
pub const VPK_DIR_ARCHIVE: u16 = 0x7fff;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct VpkEntry {
    pub path: String,
    pub crc: u32,
    pub preload: Vec<u8>,
    pub archive_index: u16,
    pub offset: u32,
    pub length: u32,
}
