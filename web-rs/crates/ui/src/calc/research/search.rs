//! A search's address (`parseResearchSearch`): every key optional, every unknown or malformed value dropped.

use crate::address::{Address, href};

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Search {
    pub q: Option<String>,
    /// `works` or `authors`.
    pub kind: Option<&'static str>,
    /// Never `all`: the default stays out of the address.
    pub source: Option<&'static str>,
    pub kind_of: Option<&'static str>,
    pub page: Option<u32>,
    pub from: Option<u32>,
    pub to: Option<u32>,
    pub oa: bool,
    /// Never `relevance`.
    pub sort: Option<&'static str>,
    pub field: Option<u32>,
    pub institution: Option<String>,
    pub author: Option<String>,
    pub venue: Option<String>,
    /// Filters read from the words that the reader removed.
    pub drop: Vec<&'static str>,
    /// `interpret=0`: the words exactly as typed.
    pub as_typed: bool,
}

pub const SOURCES: [&str; 6] = ["openalex", "crossref", "pubmed", "europepmc", "arxiv", "datacite"];
pub const TYPES: [&str; 6] = ["article", "review", "preprint", "book", "dataset", "software"];
pub const DROPS: [&str; 9] = ["institution", "person", "coauthor", "venue", "field", "years", "type", "oa", "sort"];

fn one_of(value: Option<&str>, options: &[&'static str]) -> Option<&'static str> {
    value.and_then(|value| options.iter().find(|o| **o == value).copied())
}

fn int(value: Option<&str>, least: u32, most: u32) -> Option<u32> {
    let value = value?;
    (value.len() <= 5 && value.bytes().all(|b| b.is_ascii_digit()))
        .then(|| value.parse().ok())
        .flatten()
        .filter(|n| (least..=most).contains(n))
}

fn entity(value: Option<&str>, letter: char) -> Option<String> {
    let id = value?.to_ascii_uppercase();
    let rest = id.strip_prefix(letter)?;
    ((2..=12).contains(&rest.len()) && rest.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

impl Search {
    pub fn read(address: &Address) -> Search {
        let q = |name| address.query(name);
        let drop: Vec<&str> = q("drop").unwrap_or_default().split(',').map(str::trim).collect();
        Search {
            q: q("q").map(|v| v.chars().take(300).collect::<String>().trim().to_owned()),
            kind: one_of(q("kind"), &["works", "authors"]),
            source: one_of(q("source"), &SOURCES),
            kind_of: one_of(q("type"), &TYPES),
            page: int(q("page"), 2, 50),
            from: int(q("from"), 1500, 2100),
            to: int(q("to"), 1500, 2100),
            oa: q("oa") == Some("1"),
            sort: one_of(q("sort"), &["cited", "newest"]),
            field: int(q("field"), 11, 36),
            institution: entity(q("institution"), 'I'),
            author: entity(q("author"), 'A'),
            venue: entity(q("venue"), 'S'),
            drop: DROPS.iter().copied().filter(|d| drop.contains(d)).collect(),
            as_typed: q("interpret") == Some("0"),
        }
    }

    pub fn authors(&self) -> bool {
        self.kind == Some("authors")
    }

    /// The query's pairs, in the order every link and request writes them.
    pub fn pairs(&self) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        let mut add = |name, value: Option<String>| {
            if let Some(value) = value {
                out.push((name, value));
            }
        };
        let owned = |v: Option<&str>| v.map(str::to_owned);
        let number = |v: Option<u32>| v.map(|n| n.to_string());
        add("q", self.q.clone());
        add("kind", owned(self.kind));
        add("source", owned(self.source));
        add("type", owned(self.kind_of));
        add("page", number(self.page));
        add("from", number(self.from));
        add("to", number(self.to));
        add("oa", self.oa.then(|| "1".to_owned()));
        add("sort", owned(self.sort));
        add("field", number(self.field));
        add("institution", self.institution.clone());
        add("author", self.author.clone());
        add("venue", self.venue.clone());
        add("drop", (!self.drop.is_empty()).then(|| self.drop.join(",")));
        add("interpret", self.as_typed.then(|| "0".to_owned()));
        out
    }

    /// `path` with this search.
    pub fn at(&self, path: &str) -> String {
        let pairs = self.pairs();
        let query: Vec<(&str, Option<&str>)> = pairs.iter().map(|(n, v)| (*n, Some(v.as_str()))).collect();
        href(path, &query)
    }

    /// The page of these results with `change` made, back at the first page.
    pub fn with(&self, change: impl FnOnce(&mut Search)) -> String {
        let mut next = self.clone();
        next.page = None;
        change(&mut next);
        next.at("/rmh-research/search")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(query: &str) -> Search {
        Search::read(&Address::matched("/rmh-research/search", "/rmh-research/search", Some(query)).unwrap())
    }

    #[test]
    fn only_what_is_well_formed_is_kept() {
        let s = at(
            "q=crispr&kind=authors&source=all&type=review&page=1&from=20&oa=1&sort=relevance&field=40&author=a123&drop=oa,x,years",
        );
        assert_eq!(
            (s.q.as_deref(), s.kind, s.source, s.kind_of),
            (Some("crispr"), Some("authors"), None, Some("review"))
        );
        assert_eq!((s.page, s.from, s.oa, s.sort, s.field), (None, None, true, None, None));
        assert_eq!((s.author.as_deref(), s.drop.as_slice()), (Some("A123"), &["years", "oa"][..]));
        assert_eq!(at("q=a+b&page=3").with(|s| s.sort = Some("newest")), "/rmh-research/search?q=a+b&sort=newest");
    }
}
