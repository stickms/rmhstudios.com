//! Little-endian reading over bytes (formats/binary.ts). Every read is bounds-checked: a truncated or corrupt
//! file gives a [`FormatError`], never a panic. Strings are decoded as the TypeScript decodes them, which is what
//! `TextDecoder('latin1')` does: windows-1252.

use std::fmt;

use crate::math::{Vec3, vec3};

/// A file that is not what it says it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatError(pub String);

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FormatError {}

pub type Result<T> = std::result::Result<T, FormatError>;

pub fn err<T>(message: impl Into<String>) -> Result<T> {
    Err(FormatError(message.into()))
}

/// The bytes `offset..offset + length`, or an error.
pub fn slice(bytes: &[u8], offset: i64, length: usize) -> Result<&[u8]> {
    usize::try_from(offset)
        .ok()
        .and_then(|o| Some(o..o.checked_add(length)?))
        .and_then(|r| bytes.get(r))
        .ok_or_else(|| FormatError(format!("read of {length} bytes at {offset} is past the end")))
}

/// `Uint8Array.subarray(start, end)` for ends that are not negative: both are clamped, never an error.
pub fn subarray(bytes: &[u8], start: usize, end: usize) -> &[u8] {
    let start = start.min(bytes.len());
    &bytes[start..end.clamp(start, bytes.len())]
}

fn array<const N: usize>(bytes: &[u8], offset: i64) -> Result<[u8; N]> {
    let mut a = [0; N];
    a.copy_from_slice(slice(bytes, offset, N)?);
    Ok(a)
}

pub fn u8_at(bytes: &[u8], offset: i64) -> Result<u8> {
    Ok(array::<1>(bytes, offset)?[0])
}
pub fn u16_at(bytes: &[u8], offset: i64) -> Result<u16> {
    Ok(u16::from_le_bytes(array(bytes, offset)?))
}
pub fn i16_at(bytes: &[u8], offset: i64) -> Result<i16> {
    Ok(i16::from_le_bytes(array(bytes, offset)?))
}
pub fn u32_at(bytes: &[u8], offset: i64) -> Result<u32> {
    Ok(u32::from_le_bytes(array(bytes, offset)?))
}
pub fn i32_at(bytes: &[u8], offset: i64) -> Result<i32> {
    Ok(i32::from_le_bytes(array(bytes, offset)?))
}
pub fn f32_at(bytes: &[u8], offset: i64) -> Result<f32> {
    Ok(f32::from_le_bytes(array(bytes, offset)?))
}

/// windows-1252's 0x80..0xA0; the rest of the page is Latin-1.
const HIGH: [char; 32] = [
    '\u{20AC}', '\u{81}', '\u{201A}', '\u{192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}', '\u{2C6}', '\u{2030}',
    '\u{160}', '\u{2039}', '\u{152}', '\u{8D}', '\u{17D}', '\u{8F}', '\u{90}', '\u{2018}', '\u{2019}', '\u{201C}',
    '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}', '\u{2DC}', '\u{2122}', '\u{161}', '\u{203A}', '\u{153}', '\u{9D}',
    '\u{17E}', '\u{178}',
];

/// `new TextDecoder('latin1').decode(bytes)`.
pub fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| if (0x80..0xA0).contains(&b) { HIGH[(b - 0x80) as usize] } else { b as char }).collect()
}

/// A NUL-terminated (or length-bounded) string; empty when `offset` is outside the bytes.
pub fn read_cstring(bytes: &[u8], offset: usize, max_length: usize) -> String {
    let s = subarray(bytes, offset, offset.saturating_add(max_length));
    latin1(&s[..s.iter().position(|&b| b == 0).unwrap_or(s.len())])
}

/// A text file's bytes: UTF-8 or UTF-16LE when a byte order mark says so, else Latin-1.
pub fn decode_text(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    if let Some(rest) = bytes.strip_prefix(&[0xff, 0xfe]) {
        let units = rest.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]]));
        let mut s: String = char::decode_utf16(units).map(|c| c.unwrap_or('\u{FFFD}')).collect();
        if rest.len() % 2 == 1 {
            s.push('\u{FFFD}');
        }
        return s;
    }
    latin1(bytes)
}

/// Four-CC as a little-endian u32 ('VBSP' is 0x50534256).
pub const fn four_cc(s: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*s)
}

pub fn four_cc_string(v: u32) -> String {
    v.to_le_bytes().iter().map(|&b| b as char).collect()
}

/// A cursor over bytes.
pub struct BinaryReader<'a> {
    pub bytes: &'a [u8],
    pub offset: usize,
}

macro_rules! next {
    ($($name:ident: $t:ty),*) => {$(
        pub fn $name(&mut self) -> Result<$t> {
            const N: usize = size_of::<$t>();
            let mut a = [0; N];
            a.copy_from_slice(self.take(N)?);
            Ok(<$t>::from_le_bytes(a))
        }
    )*};
}

impl<'a> BinaryReader<'a> {
    pub fn new(bytes: &'a [u8], offset: usize) -> Self {
        BinaryReader { bytes, offset }
    }

    pub fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.offset)
    }

    /// The next `n` bytes.
    pub fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let s = slice(self.bytes, i64::try_from(self.offset).unwrap_or(-1), n)?;
        self.offset += n;
        Ok(s)
    }

    pub fn skip(&mut self, n: usize) {
        self.offset = self.offset.saturating_add(n);
    }

    next!(u8: u8, i8: i8, u16: u16, i16: i16, u32: u32, i32: i32, f32: f32, f64: f64);

    /// A NUL-terminated string; advances past the terminator.
    pub fn cstring(&mut self) -> String {
        let s = subarray(self.bytes, self.offset, self.bytes.len());
        let n = s.iter().position(|&b| b == 0).unwrap_or(s.len());
        self.offset = (self.offset + n + 1).min(self.bytes.len());
        latin1(&s[..n])
    }

    /// A fixed-size, NUL-padded field (`char name[64]`).
    pub fn fixed_string(&mut self, size: usize) -> String {
        let s = read_cstring(self.bytes, self.offset, size);
        self.skip(size);
        s
    }

    /// Three floats (a Vector).
    pub fn vec3(&mut self) -> Result<Vec3> {
        Ok(vec3(self.f32()? as f64, self.f32()? as f64, self.f32()? as f64))
    }
}

/// The little-endian f32s the bytes hold; a part of one at the end is dropped.
pub fn f32_array(bytes: &[u8]) -> Vec<f32> {
    bytes.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}
pub fn i32_array(bytes: &[u8]) -> Vec<i32> {
    bytes.as_chunks::<4>().0.iter().map(|c| i32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()
}
pub fn u16_array(bytes: &[u8]) -> Vec<u16> {
    bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes([c[0], c[1]])).collect()
}
