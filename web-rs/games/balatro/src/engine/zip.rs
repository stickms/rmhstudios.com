//! The zip reader and writer of the loader (`engine/zip.ts`). Inflating is the browser's (`host::packs`).

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    /// 0 stored, 8 deflate.
    pub method: u16,
    pub compressed_size: u32,
    pub size: u32,
    /// Offset of the local header, already shifted to the buffer.
    pub header_offset: usize,
}

#[derive(Debug)]
pub struct Archive {
    /// Bytes before the zip (the engine executable, for a fused game).
    pub prefix: usize,
    pub entries: Vec<Entry>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ZipError {
    NotAZip,
    Corrupt,
}

const EOCD: u32 = 0x0605_4b50;
const CENTRAL: u32 = 0x0201_4b50;
pub const LOCAL: u32 = 0x0403_4b50;

/// As script reads past the end: a byte that is not there is 0.
fn byte(b: &[u8], o: usize) -> u32 {
    u32::from(b.get(o).copied().unwrap_or(0))
}

pub fn u16_at(b: &[u8], o: usize) -> u16 {
    (byte(b, o) | byte(b, o.saturating_add(1)) << 8) as u16
}

pub fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from(u16_at(b, o)) | u32::from(u16_at(b, o.saturating_add(2))) << 16
}

/// Parses a zip, or a fused executable with a zip on the end.
pub fn read_zip(bytes: &[u8]) -> Result<Archive, ZipError> {
    // The EOCD is 22 bytes plus an optional comment of up to 65535 bytes.
    let last = bytes.len().checked_sub(22).ok_or(ZipError::NotAZip)?;
    let floor = last.saturating_sub(0xffff);
    let eocd = (floor..=last).rev().find(|&i| u32_at(bytes, i) == EOCD).ok_or(ZipError::NotAZip)?;
    let count = u16_at(bytes, eocd + 10);
    let cd_size = u32_at(bytes, eocd + 12) as usize;
    let cd_offset = u32_at(bytes, eocd + 16) as usize;
    // Where the central directory really is, minus where the zip says it is.
    let prefix = eocd.checked_sub(cd_size).and_then(|at| at.checked_sub(cd_offset)).ok_or(ZipError::NotAZip)?;
    let mut entries = Vec::new();
    let mut p = prefix + cd_offset;
    for _ in 0..count {
        if u32_at(bytes, p) != CENTRAL {
            return Err(ZipError::Corrupt);
        }
        let name_len = usize::from(u16_at(bytes, p + 28));
        let name = bytes.get((p + 46).min(bytes.len())..(p + 46 + name_len).min(bytes.len())).unwrap_or_default();
        entries.push(Entry {
            name: String::from_utf8_lossy(name).into_owned(),
            method: u16_at(bytes, p + 10),
            compressed_size: u32_at(bytes, p + 20),
            size: u32_at(bytes, p + 24),
            header_offset: prefix.saturating_add(u32_at(bytes, p + 42) as usize),
        });
        p += 46 + name_len + usize::from(u16_at(bytes, p + 30)) + usize::from(u16_at(bytes, p + 32));
    }
    Ok(Archive { prefix, entries })
}

/// Where an entry's stored or deflated bytes are.
pub fn data_range(bytes: &[u8], entry: &Entry) -> Result<std::ops::Range<usize>, ZipError> {
    let h = entry.header_offset;
    if u32_at(bytes, h) != LOCAL {
        return Err(ZipError::Corrupt);
    }
    let start = h.saturating_add(30 + usize::from(u16_at(bytes, h + 26)) + usize::from(u16_at(bytes, h + 28)));
    let end = start.saturating_add(entry.compressed_size as usize);
    Ok(start.min(bytes.len())..end.min(bytes.len()))
}

pub fn crc32(data: &[u8]) -> u32 {
    let mut table = [0_u32; 256];
    for (n, slot) in table.iter_mut().enumerate() {
        let mut c = n as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *slot = c;
    }
    let crc = data.iter().fold(0xffff_ffff_u32, |crc, &b| table[usize::from(crc as u8 ^ b)] ^ (crc >> 8));
    crc ^ 0xffff_ffff
}

fn put16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}
fn put32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// A stored (uncompressed) zip of the given files.
pub fn write_zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in files {
        let offset = out.len() as u32;
        let (crc, len) = (crc32(data), data.len() as u32);
        put32(&mut out, LOCAL);
        // Version, UTF-8 names, stored, time and date.
        for v in [20, 0x0800, 0, 0, 0] {
            put16(&mut out, v);
        }
        for v in [crc, len, len] {
            put32(&mut out, v);
        }
        put16(&mut out, name.len() as u16);
        put16(&mut out, 0);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        put32(&mut central, CENTRAL);
        for v in [20, 20, 0x0800, 0, 0, 0] {
            put16(&mut central, v);
        }
        for v in [crc, len, len] {
            put32(&mut central, v);
        }
        for v in [name.len() as u16, 0, 0, 0, 0] {
            put16(&mut central, v);
        }
        put32(&mut central, 0);
        put32(&mut central, offset);
        central.extend_from_slice(name.as_bytes());
    }
    let (offset, size) = (out.len() as u32, central.len() as u32);
    out.append(&mut central);
    put32(&mut out, EOCD);
    for v in [0, 0, files.len() as u16, files.len() as u16] {
        put16(&mut out, v);
    }
    put32(&mut out, size);
    put32(&mut out, offset);
    put16(&mut out, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_even_behind_a_program() {
        let files = vec![("1/save.jkr".to_owned(), b"run".to_vec()), ("settings.jkr".to_owned(), Vec::new())];
        let zip = write_zip(&files);
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        let fused = [b"MZ program".as_slice(), &zip].concat();
        let read = read_zip(&fused).unwrap();
        assert_eq!(read.prefix, 10);
        assert_eq!(read.entries.len(), 2);
        assert_eq!((read.entries[0].name.as_str(), read.entries[0].method, read.entries[0].size), ("1/save.jkr", 0, 3));
        assert_eq!(&fused[data_range(&fused, &read.entries[0]).unwrap()], b"run");
    }

    #[test]
    fn what_is_no_zip_is_refused() {
        assert_eq!(read_zip(b"short").unwrap_err(), ZipError::NotAZip);
        assert_eq!(read_zip(&[0; 100]).unwrap_err(), ZipError::NotAZip);
        let mut zip = write_zip(&[("a.jkr".to_owned(), vec![1])]);
        let at = zip.len() - 22 + 10;
        zip[at] = 9;
        assert_eq!(read_zip(&zip).unwrap_err(), ZipError::Corrupt);
    }
}
