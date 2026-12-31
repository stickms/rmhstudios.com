//! `lib/rmhbox/identity-crisis/rules.ts`, the handler's fuse.js matcher, and `parseIdentityLine` of
//! `lib/party/pack-games.ts`.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use rmhbox_rules::games::identity_crisis as wire;
use rmhbox_rules::rng::Rng;
use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;

use crate::games::emoji_cinema::matcher::{js_space, js_trim, units};

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Identity {
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub category: String,
    /// `easy`, `medium` or `hard`.
    pub difficulty: String,
}

/// The file's entries; those of the wrong shape are dropped.
pub fn parse_identities(text: &str) -> Vec<Identity> {
    let entries: Vec<serde_json::Value> = serde_json::from_str(text).unwrap_or_default();
    let identities = entries.into_iter().filter_map(|e| serde_json::from_value::<Identity>(e).ok());
    identities.filter(|i| matches!(i.difficulty.as_str(), "easy" | "medium" | "hard")).collect()
}

/// One identity a player, without replacement, no category twice while an unused one is left.
pub fn draw<'a>(
    pool: &'a [Identity],
    players: usize,
    game_number: u32,
    hard: bool,
    pack: bool,
    rng: &mut Rng,
) -> Vec<&'a Identity> {
    let tier = |d: &str| d == "easy" || (game_number > 1 && d == "medium") || (hard && d == "hard");
    let mut remaining: Vec<&Identity> = pool.iter().filter(|i| pack || tier(&i.difficulty)).collect();
    if remaining.len() < players {
        remaining = pool.iter().collect();
    }
    rng.shuffle(&mut remaining);
    let mut used = HashSet::new();
    let mut drawn = Vec::new();
    for _ in 0..players {
        let fresh = || remaining.iter().position(|i| !used.contains(i.category.as_str()));
        let at = if pack { 0 } else { fresh().unwrap_or(0) };
        if at >= remaining.len() {
            break;
        }
        let picked = remaining.remove(at);
        used.insert(picked.category.as_str());
        drawn.push(picked);
    }
    drawn
}

/// Controls become spaces, spaces collapse, the ends are trimmed.
pub fn clean_text(raw: &str) -> String {
    let spaced: String =
        raw.chars().map(|c| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c }).collect();
    spaced.split(js_space).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

fn cleaned(raw: &str, least: usize, most: usize) -> Option<String> {
    let text = clean_text(raw);
    (least..=most).contains(&text.chars().count()).then_some(text)
}

pub fn clean_question(raw: &str) -> Option<String> {
    cleaned(raw, wire::MIN_QUESTION_LENGTH, wire::MAX_QUESTION_LENGTH)
}

pub fn clean_guess(raw: &str) -> Option<String> {
    cleaned(raw, wire::MIN_GUESS_LENGTH, wire::MAX_GUESS_LENGTH)
}

/// The answer with strictly the most votes, or `split`.
pub fn plurality(counts: wire::Counts) -> &'static str {
    let all = [(counts.yes, "yes"), (counts.no, "no"), (counts.maybe, "maybe")];
    let top = all.iter().map(|a| a.0).max().unwrap_or(0);
    let mut leaders = all.iter().filter(|a| a.0 == top);
    match (leaders.next(), leaders.next()) {
        (Some(leader), None) if top > 0 => leader.1,
        _ => "split",
    }
}

#[allow(clippy::expect_used)]
static OTHER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}]+").expect("a fixed pattern"));

pub fn normalize(text: &str) -> String {
    let s: String = text.nfkd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).collect();
    js_trim(&OTHER.replace_all(&s.to_lowercase(), " ")).to_owned()
}

/// fuse.js's bitap for one chunk of at most 32 code units, with `ignoreLocation`: whether `pattern` is in `text` with
/// no more than `0.3 * pattern.len()` errors.
fn bitap(text: &[u16], pattern: &[u16]) -> bool {
    const THRESHOLD: f64 = 0.3;
    let len = pattern.len();
    let mut alphabet: HashMap<u16, u32> = HashMap::new();
    for (i, &unit) in pattern.iter().enumerate() {
        *alphabet.entry(unit).or_default() |= 1 << (len - i - 1);
    }
    let mask = 1u32 << (len - 1);
    let finish = text.len() + len;
    let mut last = vec![0u32; finish + 2];
    for errors in 0..len {
        if errors as f64 / len as f64 > THRESHOLD {
            break;
        }
        let mut bits = vec![0u32; finish + 2];
        bits[finish + 1] = (1u32 << errors) - 1;
        for j in (1..=finish).rev() {
            let matched = text.get(j - 1).and_then(|unit| alphabet.get(unit)).copied().unwrap_or(0);
            bits[j] = ((bits[j + 1] << 1) | 1) & matched;
            if errors > 0 {
                bits[j] |= ((last[j + 1] | last[j]) << 1) | 1 | last[j + 1];
            }
            if bits[j] & mask != 0 {
                return true;
            }
        }
        last = bits;
    }
    false
}

fn fuzzy(text: &str, pattern: &str) -> bool {
    let (text, pattern) = (text.to_lowercase(), pattern.to_lowercase());
    if text == pattern {
        return true;
    }
    let text: Vec<u16> = text.encode_utf16().collect();
    let pattern: Vec<u16> = pattern.encode_utf16().collect();
    if pattern.len() <= 32 {
        return !pattern.is_empty() && bitap(&text, &pattern);
    }
    let rest = pattern.len() % 32;
    let whole = pattern[..pattern.len() - rest].chunks(32);
    let tail = (rest > 0).then(|| &pattern[pattern.len() - 32..]);
    whole.chain(tail).fold(false, |any, chunk| bitap(&text, chunk) | any)
}

/// A guess judged: its cleaned text and whether it is right. None for what is no guess.
pub fn judge(raw: &str, identity: &Identity) -> Option<(String, bool)> {
    let text = clean_guess(raw)?;
    let normal = normalize(&text);
    // One or two letters would match nearly anything.
    let correct = units(&normal) >= 3
        && std::iter::once(&identity.name)
            .chain(&identity.aliases)
            .map(|name| normalize(name))
            .filter(|name| !name.is_empty())
            .any(|name| fuzzy(&name, &normal));
    Some((text, correct))
}

#[allow(clippy::expect_used)]
static BIDI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("[\u{61c}\u{200e}\u{200f}\u{202a}-\u{202e}\u{2066}-\u{2069}]").expect("a fixed pattern")
});

/// `Name` or `Name | Alias | Alias`, each 2 to 60 characters, up to 5 aliases.
pub fn pack_identity(line: &str) -> Option<(String, Vec<String>)> {
    let mut parts = line.split('|').map(|part| {
        let spaced: String = part
            .chars()
            .map(|c| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c })
            .collect();
        let part = BIDI.replace_all(&spaced, "");
        part.split(js_space).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
    });
    let fits = |s: &str| (2..=60).contains(&s.chars().count());
    let name = parts.next()?;
    let aliases: Vec<String> = parts.filter(|a| !a.is_empty()).collect();
    (fits(&name) && aliases.len() <= 5 && aliases.iter().all(|a| fits(a))).then_some((name, aliases))
}
