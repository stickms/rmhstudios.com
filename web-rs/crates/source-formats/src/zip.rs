//! The BSP pakfile (formats/zip.ts): a zip with entries stored (method 0) or LZMA-compressed (method 14: u8
//! major, u8 minor, u16 propsSize, props, raw stream).

use std::collections::HashMap;
use std::sync::Arc;

use crate::binary::{Result, err, read_cstring, subarray, u16_at, u32_at};
use crate::fs::{AssetSource, normalize_game_path};
use crate::lzma::lzma_decode_raw;

const SIG_EOCD: u32 = 0x0605_4b50;
const SIG_CENTRAL: u32 = 0x0201_4b50;
const SIG_LOCAL: u32 = 0x0403_4b50;

pub const ZIP_METHOD_STORED: u16 = 0;
pub const ZIP_METHOD_DEFLATE: u16 = 8;
pub const ZIP_METHOD_LZMA: u16 = 14;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ZipEntry {
    /// Normalized path.
    pub path: String,
    /// Name as stored.
    pub raw_name: String,
    pub method: u16,
    pub crc: u32,
    pub compressed_size: u32,
    pub size: u32,
    pub local_header_offset: u32,
}

#[derive(Clone, Debug, Default)]
pub struct ZipArchive {
    bytes: Vec<u8>,
    /// In the order of the central directory.
    pub entries: Vec<ZipEntry>,
    by_path: HashMap<String, usize>,
}

impl ZipArchive {
    pub fn entry(&self, path: &str) -> Option<&ZipEntry> {
        self.by_path.get(&normalize_game_path(path)).map(|&i| &self.entries[i])
    }

    pub fn has(&self, path: &str) -> bool {
        self.entry(path).is_some()
    }

    /// Every entry path, optionally filtered by prefix and extension ("" for none).
    pub fn list(&self, prefix: &str, ext: &str) -> Vec<String> {
        filter_paths(self.entries.iter().map(|e| e.path.as_str()), prefix, ext)
    }

    /// Reads and, if need be, decompresses an entry; `Ok(None)` when absent.
    pub fn get(&self, path: &str) -> Result<Option<Vec<u8>>> {
        let Some(e) = self.entry(path) else { return Ok(None) };
        let lh = e.local_header_offset as i64;
        if u32_at(&self.bytes, lh)? != SIG_LOCAL {
            return err(format!("zip: bad local header for {}", e.path));
        }
        let name_len = u16_at(&self.bytes, lh + 26)? as usize;
        let extra_len = u16_at(&self.bytes, lh + 28)? as usize;
        let start = lh as usize + 30 + name_len + extra_len;
        let data = subarray(&self.bytes, start, start.saturating_add(e.compressed_size as usize));
        match e.method {
            ZIP_METHOD_STORED => Ok(Some(data.to_vec())),
            ZIP_METHOD_LZMA => {
                let byte = |i: usize| data.get(i).copied().unwrap_or(0) as usize;
                let props_size = byte(2) | (byte(3) << 8);
                let props = subarray(data, 4, 4 + props_size);
                Ok(Some(lzma_decode_raw(data, 4 + props_size, props, e.size as usize)?))
            }
            method => err(format!("zip: unsupported compression method {method} for {}", e.path)),
        }
    }
}

/// A pakfile put in front of the game's files. An entry that cannot be read counts as absent.
impl AssetSource for ZipArchive {
    fn read(&self, path: &str) -> Option<Arc<[u8]>> {
        self.get(path).ok().flatten().map(Into::into)
    }
    fn exists(&self, path: &str) -> bool {
        self.has(path)
    }
}

/// The paths under `prefix` with extension `ext` (with or without its dot; "" for any).
pub(crate) fn filter_paths<'a>(paths: impl Iterator<Item = &'a str>, prefix: &str, ext: &str) -> Vec<String> {
    let pre = normalize_game_path(prefix);
    let ext = (!ext.is_empty()).then(|| format!(".{}", ext.strip_prefix('.').unwrap_or(ext).to_lowercase()));
    paths
        .filter(|p| p.starts_with(&pre) && ext.as_deref().is_none_or(|e| p.ends_with(e)))
        .map(str::to_string)
        .collect()
}

/// Parses a zip from its end-of-central-directory record.
pub fn parse_zip(bytes: Vec<u8>) -> Result<ZipArchive> {
    // EOCD is 22 bytes plus a comment of up to 65535 bytes.
    let eocd = bytes.len().checked_sub(22).and_then(|last| {
        let first = bytes.len().saturating_sub(22 + 0xffff);
        (first..=last).rev().find(|&i| u32_at(&bytes, i as i64) == Ok(SIG_EOCD))
    });
    let Some(eocd) = eocd else {
        if bytes.is_empty() {
            return Ok(ZipArchive::default());
        }
        return err("zip: end of central directory not found");
    };
    let count = u16_at(&bytes, eocd as i64 + 10)?;
    let mut p = u32_at(&bytes, eocd as i64 + 16)? as i64;
    let mut entries: Vec<ZipEntry> = Vec::new();
    let mut by_path = HashMap::new();
    for _ in 0..count {
        if u32_at(&bytes, p)? != SIG_CENTRAL {
            return err("zip: bad central directory entry");
        }
        let method = u16_at(&bytes, p + 10)?;
        let crc = u32_at(&bytes, p + 16)?;
        let compressed_size = u32_at(&bytes, p + 20)?;
        let size = u32_at(&bytes, p + 24)?;
        let name_len = u16_at(&bytes, p + 28)? as usize;
        let extra_len = u16_at(&bytes, p + 30)? as i64;
        let comment_len = u16_at(&bytes, p + 32)? as i64;
        let local_header_offset = u32_at(&bytes, p + 42)?;
        let raw_name = read_cstring(&bytes, p as usize + 46, name_len);
        p += 46 + name_len as i64 + extra_len + comment_len;
        if raw_name.ends_with('/') {
            continue; // directory entry
        }
        let path = normalize_game_path(&raw_name);
        let entry =
            ZipEntry { path: path.clone(), raw_name, method, crc, compressed_size, size, local_header_offset };
        match by_path.get(&path) {
            Some(&i) => entries[i] = entry,
            None => {
                by_path.insert(path, entries.len());
                entries.push(entry);
            }
        }
    }
    Ok(ZipArchive { bytes, entries, by_path })
}
