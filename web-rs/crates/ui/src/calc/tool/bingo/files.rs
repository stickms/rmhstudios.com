//! The pictures of a set as one download: a safe file name, and a ZIP that only stores (a PNG is compressed already).

/// A file name that is safe on every system (`safeFileName`); `fallback` when nothing is left.
pub fn safe_name(name: &str, fallback: &str) -> String {
    let printable: String =
        name.chars().filter(|c| *c > '\u{1f}' && *c != '\u{7f}' && !"\\/:*?\"<>|".contains(*c)).collect();
    let spaced = printable.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = spaced.trim_start_matches('.').trim_end_matches(['.', ' ']);
    let out = super::cut(trimmed, 80);
    if out.is_empty() { fallback.to_owned() } else { out }
}

fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |mut crc, byte| {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
        crc
    })
}

/// A ZIP of `files` with nothing compressed. Names are UTF-8.
pub fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, data) in files {
        let offset = out.len() as u32;
        let (size, crc) = (data.len() as u32, crc32(data));
        // Version 20, the UTF-8 flag, stored, midnight on 1980-01-01.
        let mut shared = Vec::new();
        for n in [20u16, 0x0800, 0, 0, 0x21] {
            shared.extend(n.to_le_bytes());
        }
        for n in [crc, size, size] {
            shared.extend(n.to_le_bytes());
        }
        shared.extend((name.len() as u16).to_le_bytes());
        shared.extend(0u16.to_le_bytes());
        out.extend(0x0403_4b50u32.to_le_bytes());
        out.extend(&shared);
        out.extend(name.as_bytes());
        out.extend(data);
        central.extend(0x0201_4b50u32.to_le_bytes());
        central.extend(20u16.to_le_bytes());
        central.extend(&shared);
        // No comment, first disk, no attributes.
        central.extend([0; 10]);
        central.extend(offset.to_le_bytes());
        central.extend(name.as_bytes());
    }
    let (at, size, count) = (out.len() as u32, central.len() as u32, files.len() as u16);
    out.extend(central);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0; 4]);
    for n in [count, count] {
        out.extend(n.to_le_bytes());
    }
    out.extend(size.to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_safe_everywhere() {
        assert_eq!(safe_name("  ..My: set / of\u{1} cards.. ", "bingo"), "My set of cards");
        assert_eq!(safe_name("???", "bingo"), "bingo");
    }

    #[test]
    fn a_zip_stores_each_file_and_lists_it() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        let out = zip(&[("a 1.png".into(), b"one".to_vec()), ("ب 2.png".into(), b"two".to_vec())]);
        assert_eq!(&out[..4], b"PK\x03\x04");
        assert_eq!(&out[out.len() - 22..out.len() - 18], b"PK\x05\x06");
        assert_eq!(out[out.len() - 12], 2);
        assert!(out.windows(3).any(|w| w == b"two"));
    }
}
