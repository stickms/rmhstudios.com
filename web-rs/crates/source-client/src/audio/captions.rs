//! Closed captions (audio/captions.ts): `closecaption_<lang>.txt` and its compiled `.dat` (VCCD v1) map a token to
//! text with inline commands, reduced to `<i>`, `<b>`, `<color=#rrggbb>` runs and newlines.

use std::collections::HashMap;

use source_formats::keyvalues::{KvNode, KvParseOptions, parse_key_values};
use source_sim::math::js;

use super::crc32::crc32;
use super::scene_image::u32_at;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Caption {
    pub text: String,
    /// The caption's colour (`#rrggbb`), when it starts with one.
    pub color: Option<String>,
    pub sfx: bool,
    pub len: Option<f64>,
    pub delay: Option<f64>,
    pub norepeat: Option<f64>,
}

/// What the HUD receives when a captioned sound starts.
#[derive(Clone, Debug, PartialEq)]
pub struct CaptionEvent {
    pub token: String,
    pub text: String,
    pub color: Option<String>,
    pub sfx: bool,
    /// Seconds to show it.
    pub duration: f64,
    /// Seconds to wait before showing it.
    pub delay: f64,
}

/// cc_linger_time.
pub const CAPTION_LINGER: f64 = 1.0;

/// The command at the start of `s` (`<name>` or `<name:arg>`): name, argument, length.
fn command(s: &str) -> Option<(&str, &str, usize)> {
    let rest = s.strip_prefix('<')?;
    let name_len = rest.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_').count();
    if name_len == 0 {
        return None;
    }
    let (name, after) = rest.split_at(name_len);
    if after.starts_with('>') {
        return Some((name, "", name_len + 2));
    }
    let arg = after.strip_prefix(':')?;
    let end = arg.find('>')?;
    Some((name, &arg[..end], name_len + end + 3))
}

fn number(arg: &str) -> Option<f64> {
    let n = match arg.strip_prefix("0x").or_else(|| arg.strip_prefix("0X")) {
        Some(hex) => u64::from_str_radix(hex, 16).ok()? as f64,
        None => arg.parse::<f64>().ok()?,
    };
    n.is_finite().then_some(n)
}

/// Drops `<i></i>`, `<b></b>` and empty colour runs, in one pass.
fn drop_empty_runs(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("<i></i>").or_else(|| rest.strip_prefix("<b></b>")) {
            rest = after;
            continue;
        }
        if let Some(after) = rest.strip_prefix("<color=#")
            && after.len() >= 6
            && after.as_bytes()[..6].iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            && let Some(after) = after[6..].strip_prefix("></color>")
        {
            rest = after;
            continue;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// The HUD's markup to the reduced form (sourcegame.reduce_caption).
pub fn reduce_caption(raw: &str) -> Caption {
    let mut out = Caption::default();
    let mut parts: Vec<String> = Vec::new();
    let (mut italic, mut bold, mut color_open) = (false, false, false);
    let mut lead: Option<String> = None;
    let plain = |parts: &[String]| {
        let text: String = parts.iter().filter(|p| !p.starts_with('<')).map(String::as_str).collect();
        !text.trim().is_empty()
    };
    let strip = |chunk: &str| chunk.replace(['<', '>'], "");
    let mut pos = 0;
    let mut at = 0;
    while let Some(found) = raw[at..].find('<') {
        let start = at + found;
        let Some((cmd, arg, length)) = command(&raw[start..]) else {
            at = start + 1;
            continue;
        };
        if start > pos {
            parts.push(strip(&raw[pos..start]));
        }
        pos = start + length;
        at = pos;
        let arg = arg.trim();
        let lc = cmd.to_ascii_lowercase();
        if lc == "clr" || lc == "playerclr" {
            let numbers = if lc == "playerclr" { arg.rsplit(':').next().unwrap_or("") } else { arg };
            let nums: Vec<u32> = numbers
                .split(|c: char| !c.is_ascii_digit())
                .filter(|n| !n.is_empty())
                .map(|n| n.parse::<u64>().map_or(255, |n| n.min(255) as u32))
                .collect();
            if color_open {
                parts.push("</color>".into());
                color_open = false;
            }
            if let [r, g, b, ..] = nums[..] {
                let hex = format!("#{r:02x}{g:02x}{b:02x}");
                if !plain(&parts) && lead.is_none() {
                    lead = Some(hex);
                } else {
                    parts.push(format!("<color={hex}>"));
                    color_open = true;
                }
            }
        } else if cmd == "I" {
            parts.push(if italic { "</i>" } else { "<i>" }.into());
            italic = !italic;
        } else if cmd == "B" {
            parts.push(if bold { "</b>" } else { "<b>" }.into());
            bold = !bold;
        } else if lc == "cr" {
            parts.push("\n".into());
        } else if lc == "sfx" {
            out.sfx = true;
        } else if lc == "len" || lc == "delay" || lc == "norepeat" {
            if let Some(n) = number(arg) {
                match lc.as_str() {
                    "len" => out.len = Some(n),
                    "delay" => out.delay = Some(n),
                    _ => out.norepeat = Some(n),
                }
            }
            if lc == "delay" && plain(&parts) {
                parts.push("\n".into());
            }
        }
    }
    if pos < raw.len() {
        parts.push(strip(&raw[pos..]));
    }
    if color_open {
        parts.push("</color>".into());
    }
    if bold {
        parts.push("</b>".into());
    }
    if italic {
        parts.push("</i>".into());
    }
    // Spaces and tabs before a newline go.
    let joined = parts.concat();
    let mut lines: Vec<&str> = joined.split('\n').collect();
    let last = lines.len() - 1;
    for line in &mut lines[..last] {
        *line = line.trim_end_matches([' ', '\t']);
    }
    out.text = drop_empty_runs(lines.join("\n").trim());
    out.color = lead;
    out
}

/// A caption file's text: UTF-16 with a BOM (as shipped), else UTF-8.
fn decode_caption_text(bytes: &[u8]) -> String {
    let utf16 = |rest: &[u8], big: bool| {
        let units = rest
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&pair| if big { u16::from_be_bytes(pair) } else { u16::from_le_bytes(pair) });
        char::decode_utf16(units).map(|c| c.unwrap_or('\u{fffd}')).collect()
    };
    match bytes {
        [0xff, 0xfe, rest @ ..] => utf16(rest, false),
        [0xfe, 0xff, rest @ ..] => utf16(rest, true),
        _ => String::from_utf8_lossy(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)).into_owned(),
    }
}

/// `closecaption_<lang>.txt` to lowercase token → raw caption text (first definition wins).
pub fn parse_captions_txt(bytes: &[u8]) -> HashMap<String, String> {
    caption_tokens(&parse_key_values(&decode_caption_text(bytes), &KvParseOptions::default()).root.children)
}

fn caption_tokens(top_level: &[KvNode]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for top in top_level {
        let Some(tokens) = top.children.iter().find(|c| c.key.eq_ignore_ascii_case("tokens")) else { continue };
        for t in &tokens.children {
            if let Some(value) = &t.value {
                out.entry(t.key.to_lowercase()).or_insert_with(|| value.clone());
            }
        }
    }
    out
}

/// VCCD header magic.
pub const VCCD_ID: u32 = 0x4443_4356;

/// A compiled caption file, looked up by token.
pub struct CompiledCaptions<'a> {
    bytes: &'a [u8],
    lookup: HashMap<u32, (usize, usize, usize)>,
    pub block_size: usize,
    pub data_offset: usize,
}

impl<'a> CompiledCaptions<'a> {
    pub fn new(bytes: &'a [u8]) -> Result<Self, &'static str> {
        const BAD: &str = "closecaption: not a VCCD v1 file";
        let word = |at: usize| u32_at(bytes, at).ok_or(BAD);
        if word(0)? != VCCD_ID || word(4)? != 1 {
            return Err(BAD);
        }
        let block_size = word(12)? as usize;
        let count = word(16)? as usize;
        let data_offset = word(20)? as usize;
        let mut lookup = HashMap::new();
        for i in 0..count {
            let at = 24 + i * 12;
            let tail = word(at + 8)?;
            lookup.insert(word(at)?, (word(at + 4)? as usize, (tail & 0xffff) as usize, (tail >> 16) as usize));
        }
        Ok(CompiledCaptions { bytes, lookup, block_size, data_offset })
    }

    pub fn len(&self) -> usize {
        self.lookup.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lookup.is_empty()
    }

    /// The raw caption of a token (case-insensitive).
    pub fn get(&self, token: &str) -> Option<String> {
        let &(block, offset, length) = self.lookup.get(&crc32(&token.to_lowercase()))?;
        let start = block.checked_mul(self.block_size)?.checked_add(self.data_offset + offset)?;
        let end = start.saturating_add(length).min(self.bytes.len());
        let pairs = self.bytes.get(start.min(end)..end)?.as_chunks::<2>().0;
        let units = pairs.iter().map(|&pair| u16::from_le_bytes(pair));
        Some(char::decode_utf16(units.take_while(|&u| u != 0)).map(|c| c.unwrap_or('\u{fffd}')).collect())
    }
}

/// How long a caption stays up for a sound of `sound_seconds`.
pub fn caption_duration(caption: &Caption, sound_seconds: f64) -> f64 {
    caption.len.unwrap_or_else(|| js::max(0.0, sound_seconds) + CAPTION_LINGER)
}
