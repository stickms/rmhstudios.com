//! `lib/party/pack-games.ts`: a community pack's stored lines, read again with the game's own rules.

use std::collections::HashSet;

use serde_json::Value;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::schema::{js_trim, units};

const PACK_RAW_LINE_MAX: usize = 400;

/// The least and most lines of a pack of `game`, or None for no pack game.
pub fn rules(game: &str) -> Option<(usize, usize)> {
    match game {
        "wit-war" => Some((12, 60)),
        "identity-crisis" => Some((20, 60)),
        "human-keyboard" => Some((12, 60)),
        _ => None,
    }
}

/// Control characters to spaces, bidi controls out, runs of space to one, trimmed.
fn collapse(text: &str) -> String {
    let kept: String = text
        .chars()
        .map(|c| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c })
        .filter(
            |c| !matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'),
        )
        .collect();
    kept.split(|c: char| c.is_whitespace() || c == '\u{feff}').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// The letters a to z of a sentence, spaced.
pub fn normalize_sentence(raw: &str) -> String {
    let lower = raw.nfkd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase();
    lower.split(|c: char| !c.is_ascii_lowercase()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

/// A line's canonical form and what makes it the same as another; None when it breaks the rules.
fn read(game: &str, raw: &str) -> Option<(String, String)> {
    let long = |s: &str| s.chars().count();
    match game {
        "wit-war" => {
            let text = collapse(raw);
            (8..=120).contains(&long(&text)).then(|| (text.clone(), text.to_lowercase()))
        }
        "identity-crisis" => {
            let mut parts = raw.split('|').map(collapse);
            let name = parts.next().unwrap_or_default();
            let aliases: Vec<String> = parts.filter(|a| !a.is_empty()).collect();
            let fits = |s: &str| (2..=60).contains(&long(s));
            if !fits(&name) || aliases.len() > 5 || !aliases.iter().all(|a| fits(a)) {
                return None;
            }
            let key = name.to_lowercase();
            let canonical = std::iter::once(name).chain(aliases).collect::<Vec<_>>().join(" | ");
            Some((canonical, key))
        }
        "human-keyboard" => {
            let text = normalize_sentence(raw);
            (20..=60).contains(&text.len()).then(|| (text.clone(), text))
        }
        _ => None,
    }
}

/// `usablePackLines`: the lines that pass, or None when fewer than the game's minimum do.
pub fn usable(game: &str, stored: &[Value]) -> Option<Vec<String>> {
    let (min, max) = rules(game)?;
    let mut seen = HashSet::new();
    let mut lines = Vec::new();
    for raw in stored.iter().filter_map(Value::as_str).filter(|l| !js_trim(l).is_empty()) {
        if units(raw) > PACK_RAW_LINE_MAX {
            continue;
        }
        if let Some((canonical, key)) = read(game, raw)
            && seen.insert(key)
        {
            lines.push(canonical);
        }
    }
    lines.truncate(max);
    (lines.len() >= min).then_some(lines)
}

/// A share code as a host types it, or None.
pub fn code(raw: &str) -> Option<String> {
    let code = js_trim(raw).to_uppercase();
    (code.len() == 6 && code.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())).then_some(code)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn lines_are_read_again() {
        let good: Vec<Value> = (0..13).map(|n| json!(format!("  A prompt\tnumber {n} "))).collect();
        assert_eq!(usable("wit-war", &good).map(|l| l[0].clone()), Some("A prompt number 0".to_owned()));
        assert_eq!(usable("wit-war", &good[..11]), None);
        assert_eq!(usable("rhyme-time", &good), None);
        assert_eq!(normalize_sentence("Café—Déjà VU, 2x!"), "cafe deja vu x");
        assert_eq!(code(" ab12cd "), Some("AB12CD".into()));
        assert_eq!(code("ab-2cd"), None);
    }
}
