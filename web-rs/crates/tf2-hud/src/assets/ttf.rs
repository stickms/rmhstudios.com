//! What a font file (TrueType, OpenType, or the first of a collection) says of itself. A scheme names a face by the
//! family name inside its file, so the names tell which of a HUD's files a name means.

use serde::Serialize;

/// How far a face's cell goes above and below the line it stands on, in ems.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Cell {
    pub ascent: f64,
    pub descent: f64,
}

/// Names are read from no more records than this: they may overlap, so a small file could say a lot.
const MOST_NAMES: usize = 500;

struct File<'a>(&'a [u8]);

impl<'a> File<'a> {
    fn slice(&self, at: u64, len: u64) -> Option<&'a [u8]> {
        self.0.get(usize::try_from(at).ok()?..)?.get(..usize::try_from(len).ok()?)
    }
    fn u16(&self, at: u64) -> Option<u64> {
        Some(u16::from_be_bytes(*self.slice(at, 2)?.first_chunk()?).into())
    }
    fn u32(&self, at: u64) -> Option<u64> {
        Some(u32::from_be_bytes(*self.slice(at, 4)?.first_chunk()?).into())
    }
    /// The tags of the tables and where each is, None when the list is cut off.
    fn tables(&self) -> Option<impl Iterator<Item = Option<(&'a [u8], u64)>>> {
        let base = if self.slice(0, 4)? == b"ttcf" { self.u32(12)? } else { 0 };
        let count = self.u16(base + 4)?;
        Some((0..count).map(move |i| {
            let at = base + 12 + i * 16;
            Some((File(self.0).slice(at, 4)?, File(self.0).u32(at + 8)?))
        }))
    }

    fn cell(&self) -> Option<Cell> {
        let (mut head, mut os2) = (None, None);
        for table in self.tables()? {
            match table? {
                (b"head", at) => head = Some(at),
                (b"OS/2", at) => os2 = Some(at),
                _ => {}
            }
        }
        let (head, os2) = (head?, os2?);
        let em = self.u16(head + 18)? as f64;
        let [ascent, descent] = [self.u16(os2 + 74)? as f64 / em, self.u16(os2 + 76)? as f64 / em];
        (em > 0.0 && ascent + descent > 0.0).then_some(Cell { ascent, descent })
    }

    fn names(&self) -> Option<Vec<String>> {
        let table = self.tables()?.find(|table| table.is_none_or(|(tag, _)| tag == b"name"))??.1;
        let strings = table + self.u16(table + 4)?;
        let mut out: Vec<String> = Vec::new();
        let mut read = 0;
        for i in 0..self.u16(table + 2)? {
            let at = table + 6 + i * 12;
            let platform = self.u16(at)?;
            // The family, by its old name and by the one that has room for all its weights.
            if !matches!(self.u16(at + 6)?, 1 | 16) {
                continue;
            }
            read += 1;
            if read > MOST_NAMES {
                break;
            }
            let wide = matches!(platform, 0 | 3);
            let len = self.u16(at + 8)? & if wide { !1 } else { !0 };
            if len == 0 {
                continue;
            }
            let bytes = self.slice(strings + self.u16(at + 10)?, len)?;
            let text: String = if wide {
                let units = bytes.as_chunks().0.iter().map(|pair| u16::from_be_bytes(*pair));
                char::decode_utf16(units).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
            } else {
                bytes.iter().map(|b| char::from(*b)).collect()
            };
            let name = crate::js::trim(&text);
            if !name.is_empty() && !out.iter().any(|had| had == name) {
                out.push(name.to_owned());
            }
        }
        Some(out)
    }
}

/// The cell as Windows takes it (`usWinAscent` and `usWinDescent` of `OS/2`). The game asks for fonts by the height of
/// this cell and not by that of the em.
pub fn cell(file: &[u8]) -> Option<Cell> {
    File(file).cell()
}

/// The family names in the file. A broken file has none.
pub fn names(file: &[u8]) -> Vec<String> {
    File(file).names().unwrap_or_default()
}
