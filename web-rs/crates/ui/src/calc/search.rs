//! How well a typed query matches a name (`lib/search/score.ts`, `normalize.ts`), on one scale from 0 to 1. Text comes
//! in already decomposed and stripped of its accents: the browser does that (`String.normalize`), so no tables ride along.

use std::collections::BTreeSet;

/// Below this a field is noise.
pub const MATCH_FLOOR: f64 = 0.3;

/// Lower-cased words of letters and digits, single spaces between.
pub fn words(folded: &str) -> String {
    let lower = folded.to_lowercase();
    lower.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

/// What was typed, without the sigil people put before a name (`@ada`).
pub fn query(folded: &str) -> String {
    words(folded.trim_start().trim_start_matches(['@', '#', '/']))
}

fn trigrams(normalized: &str) -> BTreeSet<[char; 3]> {
    let mut set = BTreeSet::new();
    for token in normalized.split(' ').filter(|t| !t.is_empty()) {
        let padded: Vec<char> = "  ".chars().chain(token.chars()).chain([' ']).collect();
        set.extend(padded.windows(3).map(|w| [w[0], w[1], w[2]]));
    }
    set
}

fn dice(a: &str, b: &str) -> f64 {
    let (a, b) = (trigrams(a), trigrams(b));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    2.0 * a.intersection(&b).count() as f64 / (a.len() + b.len()) as f64
}

/// Optimal string alignment distance, `max + 1` once it is past `max`.
fn edit_distance(a: &[char], b: &[char], max: usize) -> usize {
    if a == b {
        return 0;
    }
    if a.len().abs_diff(b.len()) > max {
        return max + 1;
    }
    if a.is_empty() || b.is_empty() {
        return a.len().max(b.len());
    }
    let mut before = vec![0; b.len() + 1];
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut row = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        row[0] = i;
        let mut least = i;
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut value = (row[j - 1] + 1).min(previous[j] + 1).min(previous[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                value = value.min(before[j - 2] + 1);
            }
            row[j] = value;
            least = least.min(value);
        }
        if least > max {
            return max + 1;
        }
        std::mem::swap(&mut before, &mut previous);
        std::mem::swap(&mut previous, &mut row);
    }
    previous[b.len()]
}

fn token_similarity(q: &str, t: &str) -> f64 {
    if q.is_empty() || t.is_empty() {
        return 0.0;
    }
    if q == t {
        return 1.0;
    }
    let (a, b): (Vec<char>, Vec<char>) = (q.chars().collect(), t.chars().collect());
    let ratio = a.len() as f64 / b.len() as f64;
    if t.starts_with(q) {
        let score = 0.82 + 0.18 * ratio;
        return if a.len() < 2 { score.min(0.55) } else { score };
    }
    if a.len() >= 3 && t.contains(q) {
        return 0.62 + 0.18 * ratio;
    }
    if a.len() >= 3 {
        let budget = match a.len().min(b.len()) {
            0..=3 => 1,
            4..=6 => 2,
            _ => 3,
        };
        let distance = edit_distance(&a, &b, budget);
        // Two edits apart is often another word, so a second one needs the first letters to agree.
        if distance <= 1 || (distance <= budget && a[0] == b[0]) {
            let base = (1.0 - distance as f64 / a.len().max(b.len()) as f64).max(0.0) * 0.95;
            return if distance >= 2 { base * 0.88 } else { base };
        }
    }
    dice(q, t) * 0.6
}

/// How much of the query the target's words cover, long words counting for more.
fn coverage(query: &[&str], target: &[&str]) -> f64 {
    let (mut sum, mut weight) = (0.0, 0.0);
    for q in query {
        let best = target.iter().map(|t| token_similarity(q, t)).fold(0.0, f64::max);
        let length = q.chars().count().max(1) as f64;
        sum += best * length;
        weight += length;
    }
    if weight == 0.0 || target.is_empty() { 0.0 } else { sum / weight }
}

/// `query` normalised by [`query`], `target` by [`words`].
pub fn score(query: &str, target: &str) -> f64 {
    if query.is_empty() || target.is_empty() {
        return 0.0;
    }
    if target == query {
        return 1.0;
    }
    let wanted: Vec<&str> = query.split(' ').collect();
    let had: Vec<&str> = target.split(' ').collect();
    let length = query.chars().count();
    if target.starts_with(query) {
        return 0.95 - 0.1 * (1.0 - length as f64 / target.chars().count() as f64);
    }
    let one = wanted.len() == 1;
    if one && had.contains(&query) {
        return 0.9;
    }
    if one && length >= 2 && had.iter().any(|t| t.starts_with(query)) {
        return 0.86;
    }
    if length >= 3 && target.contains(query) {
        return 0.78;
    }
    if one && length >= 2 && had.len() >= 2 {
        let initials: String = had.iter().filter_map(|t| t.chars().next()).collect();
        if initials == query {
            return 0.8;
        }
        if initials.starts_with(query) {
            return 0.72;
        }
    }
    (coverage(&wanted, &had) * 0.9).max(dice(query, target) * 0.7)
}

/// The best of the weighted fields, with a little for the others that also match (`scoreRecord`).
pub fn record(query: &str, fields: &[(&str, f64)]) -> f64 {
    let (mut best, mut more) = (0.0_f64, 0.0);
    for (value, weight) in fields {
        let score = score(query, value);
        if score < MATCH_FLOOR {
            continue;
        }
        let weighted = score * weight;
        if weighted > best {
            more += best * 0.08;
            best = weighted;
        } else {
            more += weighted * 0.08;
        }
    }
    if best == 0.0 { 0.0 } else { (best + more.min(0.06)).min(1.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(typed: &str, field: &str) -> f64 {
        score(&query(typed), &words(field))
    }

    #[test]
    fn edits_and_transpositions() {
        let d =
            |a: &str, b: &str, max| edit_distance(&a.chars().collect::<Vec<_>>(), &b.chars().collect::<Vec<_>>(), max);
        assert_eq!((d("jhon", "john", 3), d("kitten", "sitting", 5), d("same", "same", 2)), (1, 3, 0));
        assert!(d("abcdefgh", "zzzz", 2) > 2);
        assert_eq!((dice("kowloon", "kowloon"), dice("abc", "xyz")), (1.0, 0.0));
    }

    #[test]
    fn short_queries_cannot_flood() {
        assert!(token_similarity("a", "alexander") <= 0.55);
        assert!(token_similarity("alexa", "alexander") > token_similarity("al", "alexander"));
    }

    #[test]
    fn long_names_are_found() {
        for typed in ["john", "smith", "alex", "@Johnathan"] {
            assert!(s(typed, "Johnathan Alexander Smith") >= 0.72, "{typed}");
        }
        assert!(s("jhon smith", "John Smith") >= 0.72);
        assert_eq!(s("jose garcia", "Jose Garcia"), 1.0);
        assert_eq!(s("rs", "RMH Studios"), 0.8);
        assert!(s("racing", "Pricing") < 0.45);
    }

    #[test]
    fn a_name_outranks_a_keyword() {
        let q = query("chess");
        let title = record(&q, &[("chess", 1.0), ("board game", 0.6)]);
        let keyword = record(&q, &[("board game", 1.0), ("chess", 0.6)]);
        assert!(title > keyword && keyword > 0.0 && title <= 1.0);
        assert_eq!(record(&q, &[("zzz", 1.0)]), 0.0);
    }
}
