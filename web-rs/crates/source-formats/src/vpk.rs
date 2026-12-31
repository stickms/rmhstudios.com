//! VPK v1/v2 directories and reads over an archive reader (formats/vpk.ts). The header (12 or 28 bytes) is
//! followed by a tree of extension, directory and file name strings, each file with an 18-byte entry (crc u32,
//! preload u16, archive u16, offset u32, length u32, 0xffff) and its preload bytes. The TypeScript's
//! `GameFileSystem` is [`crate::fs::SearchPaths`] over these.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use crate::binary::{Result, err, read_cstring, subarray, u16_at, u32_at};
use crate::fs::{AssetSource, normalize_game_path};
use crate::zip::filter_paths;

/// `0x55aa1234`.
pub const VPK_SIGNATURE: u32 = 0x55aa_1234;
/// No game path is near this long.
const MAX_PATH: usize = 1024;
/// The data follows the tree in the _dir file.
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

#[derive(Clone, Debug, Default)]
pub struct VpkIndex {
    pub version: u32,
    /// Offset in the _dir file where embedded data starts.
    pub data_offset: usize,
    /// In the order of the tree.
    pub entries: Vec<VpkEntry>,
    by_path: HashMap<String, usize>,
    dir: Vec<u8>,
}

impl VpkIndex {
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entry(&self, path: &str) -> Option<&VpkEntry> {
        self.by_path.get(&normalize_game_path(path)).map(|&i| &self.entries[i])
    }

    pub fn has(&self, path: &str) -> bool {
        self.entry(path).is_some()
    }

    /// Paths under `prefix` with extension `ext` ("vtf" or ".vtf"; "" for any).
    pub fn list(&self, prefix: &str, ext: &str) -> Vec<String> {
        filter_paths(self.entries.iter().map(|e| e.path.as_str()), prefix, ext)
    }

    /// The archives referred to (not the _dir file), in order.
    pub fn archive_indices(&self) -> Vec<u16> {
        let used = self.entries.iter().filter(|e| e.archive_index != VPK_DIR_ARCHIVE && e.length > 0);
        used.map(|e| e.archive_index).collect::<BTreeSet<_>>().into_iter().collect()
    }

    /// A file: its preload bytes, then the archive's. `Ok(None)` when the pack does not list it. `archive` gives
    /// `length` bytes at `offset` of `..._NNN.vpk`, or `None` when it cannot.
    pub fn get(&self, path: &str, archive: impl FnOnce(u16, u32, u32) -> Option<Vec<u8>>) -> Result<Option<Vec<u8>>> {
        let Some(e) = self.entry(path) else { return Ok(None) };
        let mut out = e.preload.clone();
        if e.length == 0 {
            return Ok(Some(out));
        }
        let length = e.length as usize;
        if e.archive_index == VPK_DIR_ARCHIVE {
            let start = self.data_offset.saturating_add(e.offset as usize);
            let data = subarray(&self.dir, start, start.saturating_add(length));
            if data.len() != length {
                return err(format!("vpk: short read for {}", e.path));
            }
            out.extend_from_slice(data);
        } else {
            match archive(e.archive_index, e.offset, e.length) {
                Some(data) if data.len() == length => out.extend_from_slice(&data),
                _ => return err(format!("vpk: short read for {}", e.path)),
            }
        }
        Ok(Some(out))
    }
}

/// Parses a `_dir.vpk`.
pub fn parse_vpk_dir(dir: Vec<u8>) -> Result<VpkIndex> {
    if dir.len() < 12 || u32_at(&dir, 0)? != VPK_SIGNATURE {
        return err("vpk: not a VPK directory (bad signature)");
    }
    let version = u32_at(&dir, 4)?;
    let tree_size = u32_at(&dir, 8)? as usize;
    let header_size = match version {
        1 => 12,
        2 => 28,
        _ => return err(format!("vpk: unsupported version {version}")),
    };

    let mut entries: Vec<VpkEntry> = Vec::new();
    let mut by_path = HashMap::new();
    let mut p = header_size;
    let tree_end = header_size + tree_size;
    let read_str = |p: &mut usize| {
        let s = read_cstring(&dir, *p, tree_end.saturating_sub(*p));
        // One char to a byte, so this is the byte length.
        *p += s.chars().count() + 1;
        s
    };

    loop {
        let ext = read_str(&mut p);
        if ext.is_empty() {
            break;
        }
        loop {
            let directory = read_str(&mut p);
            if directory.is_empty() {
                break;
            }
            loop {
                let name = read_str(&mut p);
                if name.is_empty() {
                    break;
                }
                let at = p as i64;
                let crc = u32_at(&dir, at)?;
                let preload_size = u16_at(&dir, at + 4)? as usize;
                let archive_index = u16_at(&dir, at + 6)?;
                let offset = u32_at(&dir, at + 8)?;
                let length = u32_at(&dir, at + 12)?;
                if u16_at(&dir, at + 16)? != 0xffff {
                    return err("vpk: corrupt directory entry");
                }
                p += 18;
                let preload = subarray(&dir, p, p + preload_size).to_vec();
                p += preload_size;
                // A single space stands for "no directory" / "no extension".
                let dir_part = if directory == " " { String::new() } else { format!("{directory}/") };
                let ext_part = if ext == " " { String::new() } else { format!(".{ext}") };
                // Many files share one directory string: a long one must not be copied for each.
                if dir_part.len() + name.len() + ext_part.len() > MAX_PATH {
                    return err("vpk: a path longer than any game's");
                }
                let path = normalize_game_path(&format!("{dir_part}{name}{ext_part}"));
                let entry = VpkEntry { path: path.clone(), crc, preload, archive_index, offset, length };
                match by_path.get(&path) {
                    Some(&i) => entries[i] = entry,
                    None => {
                        by_path.insert(path, entries.len());
                        entries.push(entry);
                    }
                }
            }
        }
    }
    Ok(VpkIndex { version, data_offset: tree_end, entries, by_path, dir })
}

/// `length` bytes at `offset` of archive `index`.
pub type ArchiveReader = Box<dyn Fn(u16, u32, u32) -> Option<Vec<u8>> + Send + Sync>;

/// A pack as a source of game files. A missing or short archive counts as the file being absent, so the next
/// search path is tried.
pub struct VpkSource {
    pub index: VpkIndex,
    pub archive: ArchiveReader,
}

impl VpkSource {
    /// Opens `..._dir.vpk` on disk; the archives beside it are read as they are asked for.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(dir_file: &std::path::Path) -> Result<VpkSource> {
        let bytes = std::fs::read(dir_file).or_else(|e| err(format!("vpk: {}: {e}", dir_file.display())))?;
        let base = dir_file.to_string_lossy().into_owned();
        let base = base.strip_suffix("_dir.vpk").unwrap_or(&base).to_string();
        let archive = move |index: u16, offset: u32, length: u32| {
            use std::io::{Read, Seek, SeekFrom};
            let mut file = std::fs::File::open(format!("{base}_{index:03}.vpk")).ok()?;
            file.seek(SeekFrom::Start(offset as u64)).ok()?;
            let mut out = Vec::new();
            file.take(length as u64).read_to_end(&mut out).ok()?;
            Some(out)
        };
        Ok(VpkSource { index: parse_vpk_dir(bytes)?, archive: Box::new(archive) })
    }
}

impl AssetSource for VpkSource {
    fn read(&self, path: &str) -> Option<Arc<[u8]>> {
        self.index.get(path, &self.archive).ok().flatten().map(Into::into)
    }
    /// By the directory, without reading.
    fn exists(&self, path: &str) -> bool {
        self.index.has(path)
    }
}
