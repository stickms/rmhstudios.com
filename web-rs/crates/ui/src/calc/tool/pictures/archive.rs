//! Archives for the compressor's "Archive" mode (`archive.ts`). ZIP bundles every file into one; GZIP, zlib and raw
//! Deflate compress each file on its own. Level 0 stores without compressing.

use std::collections::HashSet;

use miniz_oxide::deflate::{compress_to_vec, compress_to_vec_zlib};

pub struct Input {
    pub name: String,
    pub data: Vec<u8>,
    /// Last-modified time, milliseconds since 1970, and the same moment on the reader's clock for a ZIP.
    pub mtime: f64,
    pub local: Stamp,
}

/// A wall-clock moment as a ZIP holds it.
#[derive(Clone, Copy, Default)]
pub struct Stamp {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl Stamp {
    fn dos(self) -> (u16, u16) {
        // A ZIP's years are 1980 to 2107.
        if self.year < 1980 {
            return (0, (1 << 5) | 1);
        }
        let time = (u16::from(self.hour) << 11) | (u16::from(self.minute) << 5) | u16::from(self.second / 2);
        let date = ((self.year.min(2107) - 1980) << 9) | (u16::from(self.month) << 5) | u16::from(self.day);
        (time, date)
    }
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (n, slot) in table.iter_mut().enumerate() {
        let mut c = n as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *slot = c;
    }
    !data.iter().fold(!0u32, |c, &b| table[usize::from((c as u8) ^ b)] ^ (c >> 8))
}

/// `name` made safe to unpack anywhere.
pub fn safe_entry_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|c| !matches!(c, '\u{0}'..='\u{1f}' | '\u{7f}'))
        .map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c })
        .collect();
    let mut safe = kept.trim().to_owned();
    if safe.chars().all(|c| c == '.') {
        safe = "file".to_owned();
    }
    let chars: Vec<char> = safe.chars().collect();
    if chars.len() > 200 {
        let dot = chars.iter().rposition(|&c| c == '.');
        let ext: String = match dot {
            Some(dot) if dot > 0 && chars.len() - dot <= 16 => chars[dot..].iter().collect(),
            _ => String::new(),
        };
        let head: String = chars[..200 - ext.chars().count()].iter().collect();
        safe = head + &ext;
    }
    safe
}

/// `name`, made distinct from every name in `taken` by a counter before the extension.
pub fn unique_name(name: &str, taken: &mut HashSet<String>) -> String {
    let (stem, ext) = match name.rfind('.') {
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    };
    let mut candidate = name.to_owned();
    let mut i = 2;
    while taken.contains(&candidate.to_lowercase()) {
        candidate = format!("{stem} ({i}){ext}");
        i += 1;
    }
    taken.insert(candidate.to_lowercase());
    candidate
}

fn le16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn le32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// One ZIP of every file. None where the format's 32 bits cannot hold it.
pub fn zip(files: &[Input], level: u8) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut directory = Vec::new();
    let mut taken = HashSet::new();
    let count = u16::try_from(files.len()).ok()?;
    for file in files {
        let name = unique_name(&safe_entry_name(&file.name), &mut taken);
        let offset = u32::try_from(out.len()).ok()?;
        let packed = (level > 0).then(|| compress_to_vec(&file.data, level));
        let body = packed.as_deref().unwrap_or(&file.data);
        let method = if packed.is_some() { 8 } else { 0 };
        let (time, date) = file.local.dos();
        let (crc, small, full) =
            (crc32(&file.data), u32::try_from(body.len()).ok()?, u32::try_from(file.data.len()).ok()?);
        let name_length = u16::try_from(name.len()).ok()?;
        // Version 2.0, names in UTF-8.
        let common = |out: &mut Vec<u8>| {
            for v in [20, 0x0800, method, time, date] {
                le16(out, v);
            }
            for v in [crc, small, full] {
                le32(out, v);
            }
            le16(out, name_length);
            le16(out, 0);
        };
        le32(&mut out, 0x0403_4b50);
        common(&mut out);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(body);
        le32(&mut directory, 0x0201_4b50);
        le16(&mut directory, 20);
        common(&mut directory);
        for v in [0, 0, 0] {
            le16(&mut directory, v);
        }
        le32(&mut directory, 0);
        le32(&mut directory, offset);
        directory.extend_from_slice(name.as_bytes());
    }
    let (start, length) = (u32::try_from(out.len()).ok()?, u32::try_from(directory.len()).ok()?);
    out.append(&mut directory);
    le32(&mut out, 0x0605_4b50);
    for v in [0, 0, count, count] {
        le16(&mut out, v);
    }
    le32(&mut out, length);
    le32(&mut out, start);
    le16(&mut out, 0);
    Some(out)
}

fn gzip(data: &[u8], level: u8, name: &str, mtime: f64) -> Vec<u8> {
    let mut out = vec![0x1f, 0x8b, 8, 8];
    le32(&mut out, (mtime / 1000.0) as u32);
    out.push(match level {
        9 => 2,
        0..=1 => 4,
        _ => 0,
    });
    out.push(3);
    out.extend(name.bytes().filter(|&b| b != 0));
    out.push(0);
    out.extend(compress_to_vec(data, level));
    le32(&mut out, crc32(data));
    le32(&mut out, data.len() as u32);
    out
}

/// The archive(s) for `files`: a ZIP named `zip_name`, or one file for each.
pub fn build(files: &[Input], format: &str, level: u8, zip_name: &str) -> Option<Vec<(String, Vec<u8>)>> {
    if format == "zip" {
        return Some(vec![(zip_name.to_owned(), zip(files, level)?)]);
    }
    Some(
        files
            .iter()
            .map(|file| {
                let inner = safe_entry_name(&file.name);
                match format {
                    "gzip" => (format!("{inner}.gz"), gzip(&file.data, level, &inner, file.mtime)),
                    "zlib" => (format!("{inner}.zz"), compress_to_vec_zlib(&file.data, level)),
                    _ => (format!("{inner}.deflate"), compress_to_vec(&file.data, level)),
                }
            })
            .collect(),
    )
}
