//! What is being typed at the caret (`@`, `#`, `:code`), the emoji shortcodes and the picker's lists
//! (`lib/emoji/shortcode-matcher.ts`, `insert-at-caret.ts`, `catalog.ts`). Places are bytes into the text here; the
//! textarea's UTF-16 places are converted at the edge by [`byte_at`] and [`place_of`].

use serde::{Deserialize, Serialize};

/// The byte where UTF-16 place `place` is.
pub fn byte_at(text: &str, place: usize) -> usize {
    let mut units = 0;
    for (at, c) in text.char_indices() {
        if units >= place {
            return at;
        }
        units += c.len_utf16();
    }
    text.len()
}

/// The UTF-16 place of byte `at`.
pub fn place_of(text: &str, at: usize) -> usize {
    text[..at].encode_utf16().count()
}

/// Puts `insertion` over `start..end`, and says where the caret then is.
pub fn insert(text: &str, insertion: &str, start: usize, end: usize) -> (String, usize) {
    let end = end.min(text.len()).max(start.min(text.len()));
    let start = start.min(end);
    ([&text[..start], insertion, &text[end..]].concat(), start + insertion.len())
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sign {
    At,
    Hash,
    Colon,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Trigger {
    pub sign: Sign,
    pub query: String,
    /// Where the sign is.
    pub start: usize,
}

/// `\s` as JavaScript has it.
fn space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

fn code_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-')
}

/// The run of `wanted` characters ending `before`, and what stands before it.
fn run(before: &str, wanted: impl Fn(char) -> bool) -> (&str, &str) {
    let start = before.char_indices().rev().take_while(|(_, c)| wanted(*c)).last().map_or(before.len(), |(at, _)| at);
    before.split_at(start)
}

/// `before` without its last `:`, if that colon begins a word or follows a bracket.
fn colon(before: &str) -> Option<&str> {
    let rest = before.strip_suffix(':')?;
    rest.chars().next_back().is_none_or(|c| space(c) || matches!(c, '(' | '[' | '{')).then_some(rest)
}

/// The token being typed before the caret.
pub fn trigger(text: &str, caret: usize, at_only: bool) -> Option<Trigger> {
    let before = &text[..caret.min(text.len())];
    let (rest, word) = run(before, |c| c.is_ascii_alphanumeric() || c == '_');
    let mut signs = rest.chars().rev();
    let sign = match signs.next() {
        Some('@') => Some(Sign::At),
        Some('#') if !at_only => Some(Sign::Hash),
        _ => None,
    };
    if let Some(sign) = sign
        && signs.next().is_none_or(space)
    {
        return Some(Trigger { sign, query: word.to_owned(), start: rest.len() - 1 });
    }
    if at_only {
        return None;
    }
    // Two characters at least, so a time or an address does not open the list.
    let (rest, code) = run(before, code_char);
    if code.len() < 2 || colon(rest).is_none() {
        return None;
    }
    Some(Trigger { sign: Sign::Colon, query: code.to_ascii_lowercase(), start: rest.len() - 1 })
}

/// A `:name:` just closed before the caret becomes its emoji: the new text and caret.
pub fn complete(text: &str, caret: usize, emoji: impl Fn(&str) -> Option<String>) -> Option<(String, usize)> {
    let caret = caret.min(text.len());
    let inner = text[..caret].strip_suffix(':')?;
    let (rest, name) = run(inner, code_char);
    let start = colon(rest)?.len();
    if name.is_empty() {
        return None;
    }
    Some(insert(text, &emoji(&name.to_ascii_lowercase())?, start, caret))
}

/// The emoji tables, in the site's order (`scripts/web-rs/data.ts`): name, character, category.
#[derive(Default, Serialize, Deserialize)]
pub struct Table(pub Vec<(String, String, u8)>);

impl Table {
    pub fn emoji(&self, name: &str) -> Option<&str> {
        self.0.iter().find(|(n, ..)| n == name).map(|(_, emoji, _)| emoji.as_str())
    }

    /// Names holding `query`: those beginning with it first, then the shorter; one a character.
    pub fn suggest(&self, query: &str, limit: usize) -> Vec<(&str, &str)> {
        let query = query.to_lowercase();
        let mut hits: Vec<_> = self.0.iter().filter(|(name, ..)| name.contains(&query)).collect();
        hits.sort_by_key(|(name, ..)| (!name.starts_with(&query), name.len()));
        let mut out = Vec::<(&str, &str)>::new();
        for (name, emoji, _) in hits {
            if out.len() < limit && !out.iter().any(|(_, seen)| seen == emoji) {
                out.push((name, emoji));
            }
        }
        out
    }

    /// One entry a character, under its first name, in the site's order.
    pub fn catalog(&self) -> Vec<Entry<'_>> {
        let mut at = std::collections::HashMap::<&str, usize>::new();
        let mut out = Vec::<Entry>::new();
        for (name, emoji, category) in &self.0 {
            match at.get(emoji.as_str()) {
                Some(&at) => out[at].aliases.push(name),
                None => {
                    at.insert(emoji, out.len());
                    out.push(Entry { emoji, name, aliases: vec![name], category: *category });
                }
            }
        }
        out
    }
}

pub struct Entry<'a> {
    pub emoji: &'a str,
    pub name: &'a str,
    pub aliases: Vec<&'a str>,
    pub category: u8,
}

/// The picker's search: an exact name before a beginning before a part.
pub fn search<'a, 'b>(entries: &'b [Entry<'a>], query: &str, limit: usize) -> Vec<&'b Entry<'a>> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let score = |alias: &&str| {
        if **alias == *query {
            3
        } else if alias.starts_with(&query) {
            2
        } else {
            u8::from(alias.contains(&query))
        }
    };
    let mut scored: Vec<_> = entries
        .iter()
        .filter_map(|entry| Some((entry.aliases.iter().map(score).max().filter(|&s| s > 0)?, entry)))
        .collect();
    scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    scored.into_iter().take(limit).map(|(_, entry)| entry).collect()
}

pub const FREQUENT_KEY: &str = "rmh-emoji-frequent";
const FREQUENT_MAX: usize = 32;

/// A character, or `custom:<id>` for a pack's picture, and how often it was chosen.
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Used {
    pub key: String,
    pub count: u32,
}

/// The kept list; anything wrong in it is left out.
pub fn frequent(stored: &str) -> Vec<Used> {
    let list: Vec<serde_json::Value> = serde_json::from_str(stored).unwrap_or_default();
    list.into_iter()
        .filter_map(|one| serde_json::from_value::<Used>(one).ok().filter(|u| u.count > 0))
        .take(FREQUENT_MAX)
        .collect()
}

pub fn record(key: &str, mut list: Vec<Used>) -> Vec<Used> {
    match list.iter_mut().find(|u| u.key == key) {
        Some(used) => used.count += 1,
        None => list.push(Used { key: key.to_owned(), count: 1 }),
    }
    list.sort_by_key(|u| std::cmp::Reverse(u.count));
    list.truncate(FREQUENT_MAX);
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Option<(Sign, String, usize)> {
        trigger(text, text.len(), false).map(|t| (t.sign, t.query, t.start))
    }

    #[test]
    fn a_sign_beginning_a_word_opens_the_list() {
        assert_eq!(found("@"), Some((Sign::At, "".into(), 0)));
        assert_eq!(found("hi @ad"), Some((Sign::At, "ad".into(), 3)));
        assert_eq!(found("é #tag"), Some((Sign::Hash, "tag".into(), 3)));
        assert_eq!(found("a@b.com"), None);
        assert_eq!(found("x#1"), None);
        assert_eq!(trigger("#a", 2, true), None);
        assert_eq!(found("(:Sm"), Some((Sign::Colon, "sm".into(), 1)));
        for no in ["10:30", "https://x", ":a", "word:ab"] {
            assert_eq!(found(no), None, "{no}");
        }
    }

    #[test]
    fn a_closed_code_becomes_its_emoji() {
        let map = |name: &str| (name == "smile").then(|| "😄".to_owned());
        assert_eq!(complete("hi :Smile:", 10, map), Some(("hi 😄".into(), 7)));
        assert_eq!(complete(":smile: x", 7, map), Some(("😄 x".into(), 4)));
        assert_eq!(complete("a:smile:", 8, map), None);
        assert_eq!(complete(":nope:", 6, map), None);
    }

    #[test]
    fn places_are_converted_both_ways() {
        let text = "a😀b";
        assert_eq!((byte_at(text, 3), byte_at(text, 9)), (5, 6));
        assert_eq!(place_of(text, 5), 3);
        assert_eq!(insert("abc", "X", 1, 2), ("aXc".into(), 2));
        assert_eq!(insert("abc", "X", 9, 9), ("abcX".into(), 4));
    }

    fn table() -> Table {
        let row = |n: &str, e: &str| (n.to_owned(), e.to_owned(), 0);
        Table(vec![row("graduation_cat", "🎓"), row("cat", "🐱"), row("kitty", "🐱"), row("cat2", "🐈")])
    }

    #[test]
    fn suggestions_prefer_beginnings_and_shorter_names() {
        let table = table();
        assert_eq!(table.suggest("cat", 8), [("cat", "🐱"), ("cat2", "🐈"), ("graduation_cat", "🎓")]);
        assert_eq!(table.suggest("cat", 1).len(), 1);
        assert_eq!(table.emoji("kitty"), Some("🐱"));
    }

    #[test]
    fn the_catalog_has_one_entry_a_character() {
        let table = table();
        let catalog = table.catalog();
        assert_eq!(catalog.len(), 3);
        assert_eq!((catalog[1].name, catalog[1].aliases.len()), ("cat", 2));
        let names: Vec<_> = search(&catalog, " CAT ", 60).iter().map(|e| e.name).collect();
        assert_eq!(names, ["cat", "cat2", "graduation_cat"]);
        assert!(search(&catalog, "", 60).is_empty());
    }

    #[test]
    fn frequent_emoji_are_counted() {
        let list = record("b", record("a", record("b", Vec::new())));
        assert_eq!(list[0], Used { key: "b".into(), count: 2 });
        assert_eq!(frequent(r#"[{"key":"a","count":1},{"key":2},{"key":"z","count":0}]"#).len(), 1);
        assert!(frequent("{}").is_empty());
    }
}
