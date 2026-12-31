//! `scenes/scenes.image` (audio/scene-image.ts): every compiled choreographed scene of HL2 and Portal in one file.
//! The browser reads `snd/scenes.json` instead; this reader is for tools and tests.

use super::crc32::crc32;

/// 'VSIF'.
pub const SCENE_IMAGE_ID: u32 = 0x4649_5356;

#[derive(Clone, Debug, PartialEq)]
pub struct SceneSummary {
    /// Seconds.
    pub duration: f64,
    pub sounds: Vec<String>,
}

/// The directory key of a scene file: CRC32 of `scenes\…\x.vcd`, lowercase, backslashes.
pub fn scene_crc(path: &str) -> u32 {
    let lower = path.replace('/', "\\").to_lowercase();
    let mut p = match lower.find("scenes\\") {
        Some(i) => lower[i..].to_owned(),
        None => format!("scenes\\{lower}"),
    };
    if !p.ends_with(".vcd") {
        if let Some(dot) = p.rfind('.')
            && !p[dot..].contains('\\')
        {
            p.truncate(dot);
        }
        p.push_str(".vcd");
    }
    crc32(&p)
}

/// Lowercase forward-slash key of a scene file, as scenes.json uses.
pub fn scene_key(path: &str) -> String {
    path.replace('\\', "/").to_lowercase()
}

pub(super) fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

#[derive(Clone, Copy)]
struct Entry {
    crc: u32,
    data: usize,
    length: usize,
    summary: usize,
}

pub struct SceneImage<'a> {
    bytes: &'a [u8],
    pub version: u32,
    pub scene_count: u32,
    string_offsets: Vec<u32>,
    entries: Vec<Entry>,
}

impl<'a> SceneImage<'a> {
    pub fn new(bytes: &'a [u8]) -> Result<Self, &'static str> {
        const SHORT: &str = "scenes.image: truncated";
        let word = |at: usize| u32_at(bytes, at).ok_or(SHORT);
        if word(0)? != SCENE_IMAGE_ID {
            return Err("scenes.image: bad id");
        }
        let version = word(4)?;
        let scene_count = word(8)?;
        let strings = word(12)? as usize;
        let entry_at = word(16)? as usize;
        let mut string_offsets = Vec::new();
        for i in 0..strings {
            string_offsets.push(word(20 + i * 4)?);
        }
        let mut entries = Vec::new();
        for i in 0..scene_count as usize {
            let at = entry_at + i * 16;
            entries.push(Entry {
                crc: word(at)?,
                data: word(at + 4)? as usize,
                length: word(at + 8)? as usize,
                summary: word(at + 12)? as usize,
            });
        }
        Ok(SceneImage { bytes, version, scene_count, string_offsets, entries })
    }

    pub fn string(&self, index: usize) -> String {
        let Some(&start) = self.string_offsets.get(index) else { return String::new() };
        let tail = self.bytes.get(start as usize..).unwrap_or(&[]);
        tail.iter().take_while(|&&b| b != 0).map(|&b| char::from(b)).collect()
    }

    fn entry(&self, path: &str) -> Option<Entry> {
        let crc = scene_crc(path);
        self.entries.iter().rev().find(|e| e.crc == crc).copied()
    }

    pub fn has(&self, path: &str) -> bool {
        self.entry(path).is_some()
    }

    pub fn summary(&self, path: &str) -> Option<SceneSummary> {
        let e = self.entry(path)?;
        let msecs = u32_at(self.bytes, e.summary)?;
        let count = u32_at(self.bytes, e.summary + 4)? as i32;
        let mut sounds = Vec::new();
        for i in 0..count.max(0) as usize {
            sounds.push(self.string(u32_at(self.bytes, e.summary + 8 + i * 4)? as usize));
        }
        Some(SceneSummary { duration: f64::from(msecs) / 1000.0, sounds })
    }

    /// The compiled scene's bytes as stored (possibly Valve-LZMA compressed).
    pub fn data(&self, path: &str) -> Option<&'a [u8]> {
        let e = self.entry(path)?;
        let end = e.data.saturating_add(e.length).min(self.bytes.len());
        self.bytes.get(e.data.min(end)..end)
    }
}
