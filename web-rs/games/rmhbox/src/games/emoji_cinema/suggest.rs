//! The film titles offered while a guess is typed: fuse.js as `GuessInput` sets it up (threshold 0.4, the default
//! place and distance, eight at most). It only suggests; the server judges.

use std::collections::HashMap;

/// The best score of `pattern` (at most 32 units) in `text`: 0 is exact. None over the threshold.
fn bitap(text: &[u16], pattern: &[u16]) -> Option<f64> {
    let len = pattern.len();
    let mut alphabet: HashMap<u16, u32> = HashMap::new();
    for (i, &unit) in pattern.iter().enumerate() {
        *alphabet.entry(unit).or_default() |= 1 << (len - i - 1);
    }
    let score = |errors: usize, at: usize| errors as f64 / len as f64 + at as f64 / 100.0;
    let mask = 1u32 << (len - 1);
    let finish = text.len() + len;
    let mut last = vec![0u32; finish + 2];
    let mut threshold: f64 = 0.4;
    let mut best = None;
    for errors in 0..len {
        if score(errors, 0) > threshold {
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
            if bits[j] & mask != 0 && score(errors, j - 1) <= threshold {
                threshold = score(errors, j - 1);
                best = Some(threshold.max(0.001));
            }
        }
        last = bits;
    }
    best
}

pub fn titles<'a>(all: &'a [String], typed: &str) -> Vec<&'a str> {
    let typed = typed.trim().to_lowercase();
    let pattern: Vec<u16> = typed.encode_utf16().take(32).collect();
    if typed.chars().count() < 2 {
        return Vec::new();
    }
    let mut found: Vec<(f64, &str)> = all
        .iter()
        .filter_map(|title| {
            let text = title.to_lowercase();
            let words = title.split_whitespace().count().max(1) as f64;
            let score = if text == typed { 0.0 } else { bitap(&text.encode_utf16().collect::<Vec<_>>(), &pattern)? };
            // fuse's field norm: a match in a short title counts for more.
            let norm = (1000.0 / words.sqrt()).round() / 1000.0;
            Some((score.max(f64::EPSILON).powf(norm), title.as_str()))
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().take(8).map(|f| f.1).collect()
}
