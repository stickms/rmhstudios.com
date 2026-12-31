//! Finding a thing by roughly its name (`lib/search/normalize.ts`, `score.ts`, `db.server.ts`): Postgres casts a wide
//! net, and what it brings is scored here, from 0 to 1. A character is a UTF-16 unit, as it is to JavaScript.

use std::collections::HashSet;

use unicode_normalization::UnicodeNormalization;

use crate::db::Sql;
use crate::js;

/// A score below this is noise.
pub const FLOOR: f64 = 0.3;
const MOST_TOKENS: usize = 3;
/// A shorter text is part of everything.
const LEAST_CONTAINED: usize = 3;

type Marks = [(u32, u32)];

/// `foldWords`: small letters without their marks, and one space for whatever is neither letter nor digit.
pub fn fold_words(text: &str, marks: &Marks) -> String {
    let is_mark = |c: &char| {
        let at = marks.partition_point(|(_, last)| *last < u32::from(*c));
        marks.get(at).is_some_and(|(first, _)| *first <= u32::from(*c))
    };
    let folded = text.nfkd().filter(|c| !is_mark(c)).collect::<String>().to_lowercase();
    let words = folded.split(|c| !js::is_letter(c) && !js::is_number(c)).filter(|word| !word.is_empty());
    words.collect::<Vec<_>>().join(" ")
}

/// `normalizeQuery`: the same without the sign people put before a name.
pub fn normalize_query(text: &str, marks: &Marks) -> String {
    fold_words(text.trim_start_matches(js::is_space).trim_start_matches(['@', '#', '/']), marks)
}

/// `FuzzyTerms`.
pub struct Terms {
    pub q: String,
    prefix: String,
    contains: String,
    /// The longest first. The word, `word%` and `%word%`.
    tokens: Vec<(String, String, String)>,
}

/// Escapes what `LIKE` would take for a pattern.
pub fn escape_like(text: &str) -> String {
    text.chars().flat_map(|c| matches!(c, '\\' | '%' | '_').then_some('\\').into_iter().chain([c])).collect()
}

impl Terms {
    pub fn new(raw: &str, marks: &Marks) -> Terms {
        let q = normalize_query(raw, marks);
        let mut tokens: Vec<&str> = Vec::new();
        for token in words(&q) {
            if !tokens.contains(&token) {
                tokens.push(token);
            }
        }
        tokens.sort_by_key(|token| std::cmp::Reverse(js::len(token)));
        let tokens = tokens.into_iter().take(MOST_TOKENS).map(|token| {
            let escaped = escape_like(token);
            (token.to_owned(), format!("{escaped}%"), format!("%{escaped}%"))
        });
        let escaped = escape_like(&q);
        Terms { prefix: format!("{escaped}%"), contains: format!("%{escaped}%"), tokens: tokens.collect(), q }
    }

    /// `likeAny` of the people search: patterns that show whether a query is a common one.
    pub fn probes(&self) -> Vec<String> {
        let whole = if js::len(&self.q) >= LEAST_CONTAINED { &self.contains } else { &self.prefix };
        let mut probes = vec![whole.clone()];
        if self.tokens.len() > 1 {
            let long = self.tokens.iter().filter(|(token, ..)| js::len(token) >= LEAST_CONTAINED);
            probes.extend(long.map(|(_, _, contains)| contains.clone()));
        }
        probes
    }

    /// Puts the terms in the statement, for `recall` and `rank`.
    pub fn bind(&self, sql: &mut Sql) -> Bound {
        let tokens = self.tokens.iter().map(|(token, prefix, contains)| {
            let long = js::len(token) >= LEAST_CONTAINED;
            let long = long.then(|| (sql.arg(contains.clone()), sql.arg(token.clone())));
            (sql.arg(prefix.clone()), long)
        });
        let tokens = if self.tokens.len() > 1 { tokens.collect() } else { Vec::new() };
        let contains = (js::len(&self.q) >= LEAST_CONTAINED).then(|| sql.arg(self.contains.clone()));
        Bound { q: sql.arg(self.q.clone()), prefix: sql.arg(self.prefix.clone()), contains, tokens }
    }
}

/// The places of the terms in a statement.
pub struct Bound {
    q: String,
    prefix: String,
    contains: Option<String>,
    tokens: Vec<(String, Option<(String, String)>)>,
}

/// `rmh_search_norm`, as the indexes have it.
pub fn norm(column: &str) -> String {
    format!("public.rmh_search_norm({column})")
}

impl Bound {
    /// `fuzzyColumn` of one folded column without `perToken`: the whole query alone.
    pub fn recall_whole(&self, column: &str) -> String {
        let (q, prefix) = (&self.q, &self.prefix);
        let mut any = vec![format!("{column} like {prefix}"), format!("{column} % {q}"), format!("{q} <% {column}")];
        any.extend(self.contains.iter().map(|contains| format!("{column} like {contains}")));
        format!("({})", any.join(" or "))
    }

    /// The place of the whole query.
    pub fn query(&self) -> &str {
        &self.q
    }

    /// `fuzzyAny(…, { perToken: true })` of columns that are folded already.
    pub fn recall(&self, columns: &[String]) -> String {
        let of = |column: &String| {
            let (q, prefix) = (&self.q, &self.prefix);
            let mut any =
                vec![format!("{column} like {prefix}"), format!("{column} % {q}"), format!("{q} <% {column}")];
            any.extend(self.contains.iter().map(|contains| format!("{column} like {contains}")));
            for (prefix, long) in &self.tokens {
                any.push(format!("{column} like {prefix}"));
                if let Some((contains, token)) = long {
                    any.push(format!("{column} like {contains}"));
                    any.push(format!("{column} % {token}"));
                }
            }
            format!("({})", any.join(" or "))
        };
        format!("({})", columns.iter().map(of).collect::<Vec<_>>().join(" or "))
    }

    /// `sqlRank`: only which rows a limit keeps.
    pub fn rank(&self, columns: &[String]) -> String {
        let (q, prefix) = (&self.q, &self.prefix);
        let of = |column: &String| {
            format!(
                "coalesce(similarity({column}, {q}), 0), coalesce(word_similarity({q}, {column}), 0),
                (case when {column} like {prefix} then 1.0 else 0 end)"
            )
        };
        format!("greatest({})", columns.iter().map(of).collect::<Vec<_>>().join(", "))
    }
}

fn words(normalized: &str) -> impl Iterator<Item = &str> {
    normalized.split(' ').filter(|word| !word.is_empty())
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn trigrams(text: &str) -> HashSet<[u16; 3]> {
    let padded = |word| units(&format!("  {word} "));
    words(text).flat_map(|word| padded(word).windows(3).map(|w| [w[0], w[1], w[2]]).collect::<Vec<_>>()).collect()
}

fn dice(a: &str, b: &str) -> f64 {
    let (a, b) = (trigrams(a), trigrams(b));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    (2 * a.intersection(&b).count()) as f64 / (a.len() + b.len()) as f64
}

/// Optimal string alignment, up to `most`. More than that is `most + 1`.
fn distance(a: &[u16], b: &[u16], most: usize) -> usize {
    if a == b {
        return 0;
    }
    if a.len().abs_diff(b.len()) > most {
        return most + 1;
    }
    if a.is_empty() || b.is_empty() {
        return a.len().max(b.len());
    }
    let mut before: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut row = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut value = (row[j - 1] + 1).min(last[j] + 1).min(last[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                value = value.min(before[j - 2] + 1);
            }
            row[j] = value;
        }
        if row.iter().all(|value| *value > most) {
            return most + 1;
        }
        before = std::mem::replace(&mut last, row);
    }
    last[b.len()]
}

fn token_similarity(q: &str, t: &str) -> f64 {
    if q == t {
        return 1.0;
    }
    let (qs, ts) = (units(q), units(t));
    let ratio = qs.len() as f64 / ts.len() as f64;
    if t.starts_with(q) {
        let score = 0.82 + 0.18 * ratio;
        return if qs.len() < 2 { score.min(0.55) } else { score };
    }
    if qs.len() >= 3 && t.contains(q) {
        return 0.62 + 0.18 * ratio;
    }
    if qs.len() >= 3 {
        let budget = match qs.len().min(ts.len()) {
            ..=3 => 1,
            4..=6 => 2,
            _ => 3,
        };
        let d = distance(&qs, &ts, budget);
        if d <= 1 || d <= budget && qs[0] == ts[0] {
            let base = (1.0 - d as f64 / qs.len().max(ts.len()) as f64).max(0.0) * 0.95;
            return if d >= 2 { base * 0.88 } else { base };
        }
    }
    dice(q, t) * 0.6
}

fn coverage(query: &[&str], target: &[&str]) -> f64 {
    if query.is_empty() || target.is_empty() {
        return 0.0;
    }
    let (mut weighted, mut weight) = (0.0, 0.0);
    for q in query {
        let best = target.iter().map(|t| token_similarity(q, t)).fold(0.0, f64::max);
        let w = js::len(q).max(1) as f64;
        weighted += best * w;
        weight += w;
    }
    weighted / weight
}

/// `scoreField` of a query that is normalized and a text that is not.
fn score_field(query: &str, field: &str, marks: &Marks) -> f64 {
    let target = fold_words(field, marks);
    if query.is_empty() || target.is_empty() {
        return 0.0;
    }
    if target == query {
        return 1.0;
    }
    let (qs, ts): (Vec<&str>, Vec<&str>) = (words(query).collect(), words(&target).collect());
    let (length, single) = (js::len(query), qs.len() == 1);
    if target.starts_with(query) {
        return 0.95 - 0.1 * (1.0 - length as f64 / js::len(&target) as f64);
    }
    if single && ts.contains(&query) {
        return 0.9;
    }
    if single && length >= 2 && ts.iter().any(|t| t.starts_with(query)) {
        return 0.86;
    }
    if length >= 3 && target.contains(query) {
        return 0.78;
    }
    if single && length >= 2 && ts.len() >= 2 {
        let initials: Vec<u16> = ts.iter().filter_map(|t| t.encode_utf16().next()).collect();
        let query = units(query);
        if initials == query {
            return 0.8;
        }
        if initials.starts_with(&query) {
            return 0.72;
        }
    }
    let (tokens, trigrams) = (coverage(&qs, &ts) * 0.9, dice(query, &target) * 0.7);
    if tokens >= trigrams { tokens } else { trigrams }
}

/// `scoreRecord`: the best field counts, and the others help a little.
pub fn score(query: &str, fields: &[(Option<&str>, f64)], marks: &Marks) -> f64 {
    let (mut best, mut others) = (0.0, 0.0);
    for (value, weight) in fields {
        let score = value.map_or(0.0, |value| score_field(query, value, marks));
        if score < FLOOR {
            continue;
        }
        let weighted = score * weight;
        if weighted > best {
            if best > 0.0 {
                others += best * 0.08;
            }
            best = weighted;
        } else {
            others += weighted * 0.08;
        }
    }
    if best == 0.0 { 0.0 } else { (best + f64::min(others, 0.06)).min(1.0) }
}

/// `withPopularity`: a few hundredths for what many like.
pub fn with_popularity(score: f64, count: i32) -> f64 {
    const CAP: f64 = 0.06;
    if score <= 0.0 {
        return 0.0;
    }
    (score + CAP.min((f64::from(count.max(0)) + 1.0).log10() / 5.0 * CAP)).min(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARKS: &Marks = &[(0x5e, 0x5e), (0x60, 0x60), (0x300, 0x34e)];

    #[test]
    fn a_text_is_folded_as_node_folds_it() {
        for (text, folded) in [
            ("@Renée_D-2", "renee d 2"),
            ("  Ångström  ½ ﬁ", "angstrom 1 2 fi"),
            ("👍", ""),
            ("a^b`c", "abc"),
            ("日本 שלום", "日本 שלום"),
        ] {
            assert_eq!(fold_words(text, MARKS), folded, "{text}");
        }
        assert_eq!(normalize_query(" @#/Ada /x", MARKS), "ada x");
    }

    /// The numbers are Node's (`pnpm exec tsx`, `scoreField`).
    #[test]
    fn a_field_is_scored_as_node_scores_it() {
        for (query, field, score) in [
            ("john", "John", 1.0),
            ("joh", "John Smith", 0.88),
            ("smith", "John Smith", 0.9),
            ("smi", "John Smith", 0.86),
            ("ohn s", "John Smith", 0.78),
            ("rs", "RMH Studios", 0.8),
            ("rs", "RMH Studios Box", 0.72),
            ("jhon", "John Smith", 0.64125),
            ("racing", "Pricing", 0.27999999999999997),
            ("ada lovelac", "Lovelace, Ada", 0.885825),
            ("zz", "Ada", 0.0),
            ("studois of rmh", "RMH Studios of Zürich", 0.8025),
            ("abcdefg", "abdcfeg xyz", 0.5374285714285715),
            ("a b", "bcd ade", 0.49500000000000005),
        ] {
            assert_eq!(score_field(query, field, MARKS), score, "{query} in {field}");
        }
    }
}
