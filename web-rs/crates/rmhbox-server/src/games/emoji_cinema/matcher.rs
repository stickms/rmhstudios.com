//! `lib/rmhbox/emoji-cinema/guess-matcher.ts` and `validateEmoji` of its data loader: whole strings, never parts.

use std::sync::LazyLock;

use regex::Regex;
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

use super::Film;

const CORRECT_RATIO: f64 = 0.85;
const CLOSE_RATIO: f64 = 0.6;
/// In UTF-16 code units.
const MAX_EMOJI_UNITS: usize = 16;

/// What `\s` matches in the TypeScript.
pub fn js_space(c: char) -> bool {
    c == '\u{feff}' || c != '\u{85}' && c.is_whitespace()
}

pub fn js_trim(text: &str) -> &str {
    text.trim_matches(js_space)
}

/// `.length`.
pub fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

#[allow(clippy::expect_used)]
fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

static MARKS: LazyLock<Regex> = LazyLock::new(|| re(r"\p{M}+"));
static DROPPED: LazyLock<Regex> = LazyLock::new(|| re("['\u{2019}\u{2018}`.]"));
static OTHER: LazyLock<Regex> = LazyLock::new(|| re(r"[^\p{L}\p{N}]+"));
static TEXT: LazyLock<Regex> = LazyLock::new(|| re(r"\p{L}"));
static PICTURE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"[\x{1F000}-\x{1FFFF}\x{2600}-\x{27FF}\x{2300}-\x{23FF}\x{2B00}-\x{2BFF}\x{FE00}-\x{FEFF}\x{200D}\x{20E3}\x{E0020}-\x{E007F}]",
    )
});

pub fn normalize_title(text: &str) -> String {
    let s: String = text.nfkd().collect();
    let s = MARKS.replace_all(&s, "").to_lowercase().replace('&', " and ");
    let s = DROPPED.replace_all(&s, "");
    let s = OTHER.replace_all(&s, " ");
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    for article in ["the ", "a ", "an "] {
        if let Some(rest) = s.strip_prefix(article)
            && !rest.is_empty()
        {
            return rest.to_owned();
        }
    }
    s
}

fn digit_runs(s: &str) -> Vec<&str> {
    s.split(|c: char| !c.is_ascii_digit()).filter(|run| !run.is_empty()).collect()
}

fn levenshtein(a: &[u16], b: &[u16]) -> usize {
    if a.is_empty() || b.is_empty() {
        return a.len().max(b.len());
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut curr = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        curr[0] = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            curr[j] = (prev[j] + 1).min(curr[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[b.len()]
}

fn similarity(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<u16>, Vec<u16>) = (a.encode_utf16().collect(), b.encode_utf16().collect());
    let longer = a.len().max(b.len());
    if longer == 0 { 1.0 } else { 1.0 - levenshtein(&a, &b) as f64 / longer as f64 }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Verdict {
    Correct,
    Close,
    Wrong,
}

impl Verdict {
    pub fn word(self) -> &'static str {
        match self {
            Self::Correct => "correct",
            Self::Close => "close",
            Self::Wrong => "wrong",
        }
    }
}

fn against(guess: &str, target: &str, year: i64) -> Verdict {
    if target.is_empty() {
        return Verdict::Wrong;
    }
    let year = format!(" {year}");
    let g = match guess.strip_suffix(&year) {
        Some(rest) if !target.ends_with(&year) => rest,
        _ => guess,
    };
    let (gc, tc) = (g.replace(' ', ""), target.replace(' ', ""));
    if gc.is_empty() {
        return Verdict::Wrong;
    }
    if gc == tc {
        return Verdict::Correct;
    }
    let ratio = similarity(&gc, &tc);
    if ratio >= CORRECT_RATIO && digit_runs(g) == digit_runs(target) {
        return Verdict::Correct;
    }
    if ratio >= CLOSE_RATIO {
        return Verdict::Close;
    }
    if units(&gc) >= 4 && units(&gc) * 2 >= units(&tc) && format!(" {target} ").contains(&format!(" {g} ")) {
        return Verdict::Close;
    }
    Verdict::Wrong
}

pub fn classify(guess: &str, film: &Film) -> Verdict {
    let guess = normalize_title(guess);
    if guess.is_empty() {
        return Verdict::Wrong;
    }
    let targets = [&film.title, &film.title_normalized].into_iter().chain(&film.alternative_titles);
    let mut best = Verdict::Wrong;
    for target in targets.filter(|t| !t.is_empty()) {
        match against(&guess, &normalize_title(target), film.year) {
            Verdict::Correct => return Verdict::Correct,
            Verdict::Close => best = Verdict::Close,
            Verdict::Wrong => {}
        }
    }
    best
}

/// One emoji and not text.
pub fn is_emoji(emoji: &str) -> bool {
    !emoji.is_empty()
        && units(emoji) <= MAX_EMOJI_UNITS
        && !TEXT.is_match(emoji)
        && !emoji.chars().any(js_space)
        && emoji.graphemes(true).count() <= 1
        && PICTURE.is_match(emoji)
}
