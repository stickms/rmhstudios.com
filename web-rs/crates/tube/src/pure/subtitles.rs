//! The server's half of `lib/rmhtube/subtitles.ts`: cues, labels and language tags made safe.

use icu_locale::{Locale, LocaleCanonicalizer};
use serde::Serialize;

use crate::js;

const MAX_CUES: usize = 5000;
const MAX_CUE_CHARS: usize = 500;
const MAX_CUE_LINES: usize = 3;
const MAX_JSON_BYTES: usize = 512 * 1024;
pub const MAX_PER_ITEM: usize = 3;
const MAX_LABEL_CHARS: usize = 40;
const MAX_TIME_MS: f64 = 48.0 * 60.0 * 60.0 * 1000.0;

#[derive(Debug, Serialize, PartialEq)]
pub struct Cue {
    pub start: i64,
    pub end: i64,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NoCues,
    TooManyCues,
    TooLarge,
    Unordered,
    InvalidCue,
}

fn strip_controls(text: &str) -> String {
    text.chars()
        .filter(|c| {
            *c == '\n'
                || !matches!(u32::from(*c), 0..=0x1f | 0x7f..=0x9f | 0x2028 | 0x2029 | 0x202a..=0x202e | 0x2066..=0x2069)
        })
        .collect()
}

fn opens_tag(next: Option<&u8>) -> bool {
    next.is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'!' | b'?'))
}

/// One pass of `/<[A-Za-z0-9/!?][^<>]*>/g`.
fn without_tags(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let (mut at, mut kept) = (0, 0);
    while at < bytes.len() {
        if bytes[at] == b'<' && opens_tag(bytes.get(at + 1)) {
            let end = bytes[at + 2..].iter().position(|b| matches!(b, b'<' | b'>'));
            if let Some(end) = end.filter(|end| bytes[at + 2 + end] == b'>') {
                out.push_str(&line[kept..at]);
                at += end + 3;
                kept = at;
                continue;
            }
        }
        at += 1;
    }
    out.push_str(&line[kept..]);
    out
}

fn strip_tags(line: &str) -> String {
    let mut out = line.to_owned();
    for _ in 0..8 {
        let next = without_tags(&out);
        if next == out {
            break;
        }
        out = next;
    }
    // A tag that never closes goes to the end of its line.
    let bytes = out.as_bytes();
    if let Some(at) = (0..bytes.len()).find(|&i| bytes[i] == b'<' && opens_tag(bytes.get(i + 1))) {
        out.truncate(at);
    }
    out
}

fn decode_entities(text: &str) -> String {
    const ENTITIES: [(&str, &str); 6] =
        [("&amp;", "&"), ("&lt;", "<"), ("&gt;", ">"), ("&nbsp;", " "), ("&lrm;", "\u{200e}"), ("&rlm;", "\u{200f}")];
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let (from, to) = ENTITIES.into_iter().find(|(from, _)| rest.starts_with(from)).unwrap_or(("&", "&"));
        out.push_str(to);
        rest = &rest[from.len()..];
    }
    out.push_str(rest);
    out
}

fn clip(text: &str) -> String {
    if js::len(text) <= MAX_CUE_CHARS {
        return text.to_owned();
    }
    let mut units = 0;
    text.chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= MAX_CUE_CHARS
        })
        .collect()
}

pub fn cue_text(raw: &str) -> String {
    let unix = raw.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<String> = unix
        .split('\n')
        .map(|line| {
            let decoded = decode_entities(&strip_tags(&line.replace('\t', " ")));
            let mut clean = strip_controls(&decoded);
            while clean.contains("  ") {
                clean = clean.replace("  ", " ");
            }
            js::trim(&clean).to_owned()
        })
        .filter(|line| !line.is_empty())
        .take(MAX_CUE_LINES)
        .collect();
    clip(&lines.join("\n"))
}

pub fn cue(start: f64, end: f64, text: &str) -> Option<Cue> {
    let (start, end) = ((start + 0.5).floor(), (end + 0.5).floor());
    if !start.is_finite() || !end.is_finite() || start < 0.0 || end <= start || end > MAX_TIME_MS {
        return None;
    }
    let text = cue_text(text);
    (!text.is_empty()).then_some(Cue { start: start as i64, end: end as i64, text })
}

/// The server's gate: every cue made safe, ordered, bounded. Gives the cues and their JSON.
pub fn validate(input: &[(f64, f64, String)]) -> Result<(Vec<Cue>, String), Refusal> {
    if input.is_empty() {
        return Err(Refusal::NoCues);
    }
    if input.len() > MAX_CUES {
        return Err(Refusal::TooManyCues);
    }
    let mut cues = Vec::with_capacity(input.len());
    let mut before = -1;
    for (start, end, text) in input {
        let cue = cue(*start, *end, text).ok_or(Refusal::InvalidCue)?;
        if cue.start < before {
            return Err(Refusal::Unordered);
        }
        before = cue.start;
        cues.push(cue);
    }
    let json = serde_json::to_string(&cues).map_err(|_| Refusal::InvalidCue)?;
    if json.len() > MAX_JSON_BYTES {
        return Err(Refusal::TooLarge);
    }
    Ok((cues, json))
}

/// Trimmed, 1 to 40 characters, no controls.
pub fn label(raw: &str) -> Option<String> {
    let spaced: String = raw.split(js::is_space).collect::<Vec<_>>().join(" ");
    let mut spaced = spaced;
    while spaced.contains("  ") {
        spaced = spaced.replace("  ", " ");
    }
    let clean = js::trim(&strip_controls(&spaced)).to_owned();
    (!clean.is_empty() && js::len(&clean) <= MAX_LABEL_CHARS).then_some(clean)
}

/// `Intl.getCanonicalLocales(tag)[0]`.
pub fn lang(raw: &str) -> Option<String> {
    let trimmed = js::trim(raw);
    if trimmed.is_empty() || js::len(trimmed) > 16 || trimmed.contains('_') {
        return None;
    }
    // A language of five to eight letters is well formed, and `icu` does not take it: the rest is read around it.
    let (language, rest) = trimmed.split_at(trimmed.find('-').unwrap_or(trimmed.len()));
    let long = (5..=8).contains(&language.len()) && language.bytes().all(|b| b.is_ascii_alphabetic());
    let readable = if long { format!("und{rest}") } else { trimmed.to_owned() };
    let mut locale = Locale::try_from_str(&readable).ok()?;
    LocaleCanonicalizer::new_extended().canonicalize(&mut locale);
    let canonical = locale.to_string();
    Some(match canonical.strip_prefix("und").filter(|_| long) {
        Some(rest) => format!("{}{rest}", language.to_ascii_lowercase()),
        None => canonical,
    })
}
