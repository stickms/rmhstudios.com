//! The library's address (`parseLibrarySearch`, `placeIdOf`) and how papers kept in this browser go into an account
//! (`lib/rmh-research/browser-keeps.ts`). A kept paper leaves the browser only once the account holds it and its
//! shelf, so nothing here may be looser than the TypeScript: what does not read back is left where it is.

use serde_json::Value;

use crate::address::{Address, href};

pub const PATH: &str = "/rmh-research/library";
/// The papers one place of the library hangs.
pub const PAGE: usize = 30;
pub const KEPT_KEY: &str = "rr-kept";
const TAGS: usize = 20;
const TAG_LENGTH: usize = 40;
const NOTE: usize = 4000;
const LAST_PAGE: i64 = 100_000;
const KEPT_MAX: usize = 200;

/// At most `max` UTF-16 units (`String.slice`), never half of a pair.
pub fn clip(text: &str, max: usize) -> String {
    let mut units = 0;
    text.chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= max
        })
        .collect()
}

/// A value as the router reads it: JSON where it parses, of which only a string or a number is kept.
fn said(value: &str, max: usize) -> Option<String> {
    let text = match serde_json::from_str::<Value>(value) {
        Ok(Value::String(text)) => text,
        Ok(Value::Number(_)) => value.to_owned(),
        Ok(_) => return None,
        Err(_) => value.to_owned(),
    };
    let text = clip(text.trim(), max);
    (!text.is_empty()).then_some(text)
}

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Query {
    pub q: Option<String>,
    pub tag: Option<String>,
    /// `to_read`, `reading` or `done`.
    pub status: Option<&'static str>,
    /// `added`, `year` or `title`; absent is the order last touched.
    pub sort: Option<&'static str>,
    pub page: Option<u32>,
    pub view: Option<&'static str>,
}

impl Query {
    pub fn read(at: &Address) -> Query {
        let one = |name, options: &[&'static str]| {
            let value = said(at.query(name)?, 20)?;
            options.iter().find(|o| **o == value).copied()
        };
        let page = at.query("page").and_then(|v| said(v, 6)).filter(|v| v.len() <= 5);
        Query {
            q: at.query("q").and_then(|v| said(v, 200)),
            tag: at.query("tag").and_then(|v| said(v, 40)),
            status: one("status", &["to_read", "reading", "done"]),
            sort: one("sort", &["added", "year", "title"]),
            page: page.and_then(|v| v.parse().ok()).filter(|n| (2..=50).contains(n)),
            view: one("view", &["connections", "map", "export"]),
        }
    }

    pub fn filtered(&self) -> bool {
        self.q.is_some() || self.tag.is_some() || self.status.is_some()
    }

    fn pairs(&self) -> [(&'static str, Option<String>); 5] {
        [
            ("q", self.q.clone()),
            ("sort", self.sort.map(str::to_owned)),
            ("status", self.status.map(str::to_owned)),
            ("tag", self.tag.clone()),
            ("page", self.page.map(|p| p.to_string())),
        ]
    }

    fn written(&self, path: &str, more: &[(&str, Option<&str>)]) -> String {
        let pairs = self.pairs();
        let mut query: Vec<(&str, Option<&str>)> = pairs.iter().map(|(n, v)| (*n, v.as_deref())).collect();
        query.extend_from_slice(more);
        href(path, &query)
    }

    /// The canonical address of the library for this query.
    pub fn at(&self) -> String {
        self.written(PATH, &[])
    }

    /// The request for the account's papers: enough for one place and one more.
    pub fn ask(&self) -> String {
        Query { page: None, ..self.clone() }.written("/api/research/library", &[("limit", Some("40"))])
    }
}

/// One tag as the library stores it. `raw` is already in NFC.
fn tidy_tag(raw: &str) -> String {
    clip(&raw.split_whitespace().collect::<Vec<_>>().join(" "), TAG_LENGTH)
}

/// Tags tidied, empty ones and repeats (ignoring case) dropped, at most 20.
pub fn tidy_tags(tags: &[String]) -> Vec<String> {
    let mut seen = Vec::new();
    let mut out: Vec<String> = Vec::new();
    for raw in tags {
        let tag = tidy_tag(raw);
        let key = tag.to_lowercase();
        if !tag.is_empty() && !seen.contains(&key) {
            seen.push(key);
            out.push(tag);
        }
    }
    out.truncate(TAGS);
    out
}

/// A paper kept in this browser, as far as the account is told of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Keep {
    pub id: String,
    pub status: &'static str,
    pub note: String,
    pub tags: Vec<String>,
    pub page: Option<i64>,
}

fn rank(status: &str) -> usize {
    ["to_read", "reading", "done"].iter().position(|s| *s == status).unwrap_or(0)
}

/// One entry of the stored list, or None for one the site would not show (`asKeep`).
fn keep(entry: &Value) -> Option<Keep> {
    let rec = entry.get("rec")?.as_object()?;
    let id = entry.get("id")?.as_str()?;
    let shown = !id.is_empty()
        && rec.get("id")?.as_str()? == id
        && rec.get("title")?.is_string()
        && rec.get("authors")?.is_array();
    shown.then(|| {
        let text = |name| entry.get(name).and_then(Value::as_str);
        let status = ["to_read", "reading", "done"].into_iter().find(|s| Some(*s) == text("status"));
        let tags: Vec<String> = entry
            .get("tags")
            .and_then(Value::as_array)
            .map(|tags| tags.iter().filter_map(|t| t.as_str().map(str::to_owned)).collect())
            .unwrap_or_default();
        Keep {
            id: id.to_owned(),
            status: status.unwrap_or("to_read"),
            note: clip(text("note").unwrap_or_default(), NOTE),
            tags: tidy_tags(&tags),
            page: entry.get("page").and_then(Value::as_i64).filter(|p| (1..=LAST_PAGE).contains(p)),
        }
    })
}

/// The keeps of the stored value (`{v: 1, d: […]}`), newest first as stored; none for another version or shape.
pub fn keeps(stored: &Value) -> Vec<Keep> {
    let mut out: Vec<Keep> = Vec::new();
    if stored.get("v").and_then(Value::as_i64) != Some(1) {
        return out;
    }
    for one in stored.get("d").and_then(Value::as_array).into_iter().flatten().filter_map(keep) {
        if !out.iter().any(|k| k.id == one.id) {
            out.push(one);
        }
        if out.len() >= KEPT_MAX {
            break;
        }
    }
    out
}

/// The stored value without the paper `id`; every other entry stays as it was written.
pub fn without(stored: &Value, id: &str) -> Value {
    let mut out = stored.clone();
    if let Some(list) = out.get_mut("d").and_then(Value::as_array_mut) {
        list.retain(|entry| entry.get("id").and_then(Value::as_str) != Some(id));
    }
    out
}

/// The account's copy of a saved paper.
#[derive(serde::Deserialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    pub work_id: String,
    pub tags: Vec<String>,
    pub note: String,
    pub status: String,
    pub last_page: Option<i64>,
}

/// What to change on the account's copy so it holds the browser's shelf too (`mergePatch`): the body of the change,
/// or None when it already does. Nothing written in either place is lost.
pub fn merge(account: &Saved, keep: &Keep) -> Option<Value> {
    let mut patch = serde_json::Map::new();
    let both: Vec<String> = account.tags.iter().chain(&keep.tags).cloned().collect();
    let tags = tidy_tags(&both);
    if tags != account.tags {
        patch.insert("tags".to_owned(), tags.into());
    }
    let mine = keep.note.trim();
    if !mine.is_empty() && !account.note.contains(mine) {
        let theirs = account.note.trim();
        let note = if theirs.is_empty() { mine.to_owned() } else { [theirs, "\n\n", mine].concat() };
        patch.insert("note".to_owned(), clip(&note, NOTE).into());
    }
    if rank(keep.status) > rank(&account.status) {
        patch.insert("status".to_owned(), keep.status.into());
    }
    if let (Some(page), None) = (keep.page, account.last_page) {
        patch.insert("lastPage".to_owned(), page.into());
    }
    if patch.is_empty() {
        return None;
    }
    patch.insert("id".to_owned(), account.work_id.clone().into());
    Some(Value::Object(patch))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn at(query: &str) -> Query {
        Query::read(&Address::matched(PATH, PATH, Some(query)).unwrap())
    }

    #[test]
    fn an_address_keeps_only_what_is_well_formed() {
        let q = at("q=%22a+b%22&tag=true&status=done&sort=updated&page=1&view=x");
        assert_eq!(q, Query { q: Some("a b".into()), status: Some("done"), ..Query::default() });
        assert_eq!(at("tag=2020&page=3&q=x").at(), "/rmh-research/library?q=x&tag=2020&page=3");
        assert_eq!(at("page=3&sort=year").ask(), "/api/research/library?sort=year&limit=40");
    }

    #[test]
    fn a_keep_is_read_as_the_site_reads_it_and_the_rest_stays() {
        let rec = json!({"id": "W1", "title": "T", "authors": []});
        let stored = json!({"v": 1, "d": [
            {"id": "W1", "rec": rec, "status": "odd", "page": 0, "tags": [" a  b ", "A B", 3]},
            {"id": "W1", "rec": rec},
            {"id": "W2", "rec": rec},
            "junk",
        ]});
        let read = keeps(&stored);
        assert_eq!(read.len(), 1);
        assert_eq!((read[0].status, read[0].page, read[0].tags.clone()), ("to_read", None, vec!["a b".to_owned()]));
        assert_eq!(without(&stored, "W1")["d"].as_array().unwrap().len(), 2);
        assert!(keeps(&json!({"v": 2, "d": stored["d"]})).is_empty());
    }

    #[test]
    fn a_merge_loses_nothing() {
        let account = Saved {
            work_id: "W1".into(),
            tags: vec!["ML".into()],
            note: "theirs".into(),
            status: "done".into(),
            last_page: Some(2),
        };
        let mut mine =
            Keep { id: "W1".into(), status: "reading", note: "theirs".into(), tags: vec!["ml".into()], page: Some(9) };
        assert_eq!(merge(&account, &mine), None);
        mine.note = "mine".into();
        mine.tags.push("new".into());
        assert_eq!(merge(&account, &mine), Some(json!({"id": "W1", "tags": ["ML", "new"], "note": "theirs\n\nmine"})));
    }
}
