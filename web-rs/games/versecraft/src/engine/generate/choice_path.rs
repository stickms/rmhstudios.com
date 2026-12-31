//! `gen/choice-path.ts`: the choices made so far as a short key.

use crate::engine::json::number;
use crate::engine::types::ChoiceEntry;

/// FNV-1a over `chapter:tone:label|…`, eight hex digits; empty with no choice. The label is the direction, or the text.
pub fn hash(log: &[ChoiceEntry]) -> String {
    if log.is_empty() {
        return String::new();
    }
    let serialized = log
        .iter()
        .map(|c| [&number(c.chapter), ":", &c.tone, ":", c.direction.as_ref().unwrap_or(&c.text)].concat())
        .collect::<Vec<_>>()
        .join("|");
    let h = serialized.encode_utf16().fold(0x811c_9dc5_u32, |h, u| (h ^ u32::from(u)).wrapping_mul(0x0100_0193));
    let digits = b"0123456789abcdef";
    (0..8).rev().map(|i| digits[(h >> (i * 4) & 15) as usize] as char).collect()
}
