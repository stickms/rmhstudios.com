//! `compressForStorage` (`lib/storage/compress.server.ts`): what is kept is made smaller where no reader can tell. And
//! what a camera wrote into a file about itself, the place among it, does not stay.
//!
//! Text is compressed with Brotli. A JPEG, a PNG and a WebP lose their metadata by having those pieces taken out, the
//! picture's own bytes untouched: Node encodes PNG and WebP anew and keeps the result only when it is smaller, so this
//! takes out at least as much.

use std::io::Write;

use bytes::Bytes;

/// Below this the framing costs more than it saves.
const WORTH: usize = 512;

fn is_text(kind: &str) -> bool {
    kind.starts_with("text/")
        || kind.starts_with("image/svg+xml")
        || ["application/json", "application/xml", "application/javascript", "application/x-ndjson"]
            .iter()
            .any(|known| kind.starts_with(known))
}

/// The bytes to keep, and `br` when they are Brotli's.
pub fn for_storage(body: Bytes, content_type: &str) -> (Bytes, Option<&'static str>) {
    let kind = content_type.to_ascii_lowercase();
    let kind = kind.split(';').next().unwrap_or_default().trim();
    let smaller = match kind {
        // However small: a place is a place.
        "image/jpeg" | "image/jpg" => strip_jpeg(&body),
        "image/png" => strip_png(&body),
        "image/webp" => strip_webp(&body),
        _ if body.len() >= WORTH && is_text(kind) => {
            let quality = if body.len() > 4 << 20 { 9 } else { 11 };
            let mut out = Vec::new();
            let done = {
                let mut writer = brotli::CompressorWriter::new(&mut out, 4096, quality, 22);
                writer.write_all(&body).and_then(|()| writer.flush())
            };
            if done.is_ok() && out.len() < body.len() {
                return (out.into(), Some("br"));
            }
            None
        }
        _ => None,
    };
    (smaller.map_or(body, Bytes::from), None)
}

/// `stripJpegAppSegments`: without APP1 to APP15 and comments. None when nothing is taken or the file is not as a JPEG
/// should be.
pub fn strip_jpeg(input: &[u8]) -> Option<Vec<u8>> {
    if input.len() < 4 || input[..2] != [0xff, 0xd8] {
        return None;
    }
    let mut out = input[..2].to_vec();
    let mut i = 2;
    while i < input.len() {
        if input[i] != 0xff {
            return None;
        }
        let mut start = i;
        while start < input.len() && input[start] == 0xff {
            start += 1;
        }
        let marker = *input.get(start)?;
        // The scan runs to the end.
        if marker == 0xda {
            out.extend_from_slice(&input[i..]);
            break;
        }
        if marker == 0xd8 || (0xd0..=0xd7).contains(&marker) || marker == 0x01 {
            out.extend_from_slice(&input[i..=start]);
            i = start + 1;
            continue;
        }
        let length = usize::from(u16::from_be_bytes([*input.get(start + 1)?, *input.get(start + 2)?]));
        let end = start + 1 + length;
        if length < 2 || end > input.len() {
            return None;
        }
        if !(0xe1..=0xef).contains(&marker) && marker != 0xfe {
            out.extend_from_slice(&input[i..end]);
        }
        i = end;
    }
    (out.len() < input.len()).then_some(out)
}

/// A PNG without its text, its time and its EXIF.
pub fn strip_png(input: &[u8]) -> Option<Vec<u8>> {
    let mut out = input.get(..8).filter(|head| head[..4] == [0x89, b'P', b'N', b'G'])?.to_vec();
    let mut i = 8;
    while i < input.len() {
        let length = u32::from_be_bytes(input.get(i..i + 4)?.try_into().ok()?) as usize;
        let end = i.checked_add(12)?.checked_add(length)?;
        let chunk = input.get(i..end)?;
        if !matches!(&chunk[4..8], b"eXIf" | b"tEXt" | b"zTXt" | b"iTXt" | b"tIME") {
            out.extend_from_slice(chunk);
        }
        i = end;
    }
    (out.len() < input.len()).then_some(out)
}

/// A WebP without its EXIF and XMP chunks.
pub fn strip_webp(input: &[u8]) -> Option<Vec<u8>> {
    if input.len() < 12 || &input[..4] != b"RIFF" || &input[8..12] != b"WEBP" {
        return None;
    }
    let mut out = input[..12].to_vec();
    let mut i = 12;
    while i < input.len() {
        let length = u32::from_le_bytes(input.get(i + 4..i + 8)?.try_into().ok()?) as usize;
        let end = i.checked_add(8)?.checked_add(length)?.checked_add(length & 1)?.min(input.len());
        if i.checked_add(8)?.checked_add(length)? > input.len() {
            return None;
        }
        match &input[i..i + 4] {
            b"EXIF" | b"XMP " => {}
            // Its flags say what follows.
            b"VP8X" => {
                let from = out.len();
                out.extend_from_slice(&input[i..end]);
                if let Some(flags) = out.get_mut(from + 8) {
                    *flags &= !0x0c;
                }
            }
            _ => out.extend_from_slice(&input[i..end]),
        }
        i = end;
    }
    if out.len() >= input.len() {
        return None;
    }
    let size = u32::try_from(out.len() - 8).ok()?;
    out[4..8].copy_from_slice(&size.to_le_bytes());
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_a_photo_was_taken_does_not_stay() {
        let jpeg = [0xff, 0xd8, 0xff, 0xe1, 0, 4, b'G', b'P', 0xff, 0xda, 1, 2];
        assert_eq!(strip_jpeg(&jpeg).unwrap(), [0xff, 0xd8, 0xff, 0xda, 1, 2]);
        let chunk = |name: &[u8], data: &[u8]| [&(data.len() as u32).to_be_bytes()[..], name, data, &[0; 4]].concat();
        let head = [0x89, b'P', b'N', b'G', 13, 10, 26, 10];
        let png = [&head[..], &chunk(b"eXIf", b"gps"), &chunk(b"IEND", b"")].concat();
        assert_eq!(strip_png(&png).unwrap(), [&head[..], &chunk(b"IEND", b"")].concat());
        let webp = [&b"RIFF"[..], &20u32.to_le_bytes(), b"WEBPEXIF", &3u32.to_le_bytes(), b"gps\0"].concat();
        assert_eq!(strip_webp(&webp).unwrap(), [&b"RIFF"[..], &4u32.to_le_bytes(), b"WEBP"].concat());
    }

    #[test]
    fn text_is_compressed_and_comes_back() {
        let text = Bytes::from("a".repeat(2000));
        let (kept, encoding) = for_storage(text.clone(), "text/plain; charset=utf-8");
        assert_eq!(encoding, Some("br"));
        assert!(kept.len() < 100);
        assert_eq!(for_storage(text.clone(), "video/mp4").0, text);
    }
}
