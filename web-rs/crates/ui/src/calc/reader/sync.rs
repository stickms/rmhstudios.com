//! A reader's place, bookmarks and notes: what the device keeps (`BookState`, `lib/library/reader-store.ts`) and how it
//! is merged with the account's copy (`lib/library/reader-sync.ts`). The rules are the server's too: change neither
//! alone. A field this version does not know is carried through, so that a newer version's data is not lost.

use std::cmp::Ordering;
use std::collections::HashMap;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

pub const MAX_BATCH: usize = 50;
pub const TOMBSTONE_TTL_MS: i64 = 30 * 24 * 60 * 60 * 1000;
pub const PLACE_PUSH_INTERVAL_MS: f64 = 10_000.0;
pub const HISTORY_BEAT_INTERVAL_MS: f64 = 15_000.0;
pub const MAX_NOTE: usize = 2000;
pub const DEFAULT_NOTE_COLOR: &str = "#ffd479";

/// A whole number, however it was written.
fn whole<'de, D: Deserializer<'de>>(from: D) -> Result<i64, D::Error> {
    Ok(Option::<f64>::deserialize(from)?.unwrap_or_default() as i64)
}

fn whole_or_none<'de, D: Deserializer<'de>>(from: D) -> Result<Option<i64>, D::Error> {
    Ok(Option::<f64>::deserialize(from)?.map(|n| n as i64))
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Record {
    pub id: String,
    pub kind: String,
    #[serde(deserialize_with = "whole")]
    pub page: i64,
    pub location: Option<String>,
    pub label: Option<String>,
    pub body: Option<String>,
    #[serde(deserialize_with = "whole")]
    pub created_at: i64,
    #[serde(deserialize_with = "whole")]
    pub updated_at: i64,
    #[serde(deserialize_with = "whole_or_none")]
    pub deleted_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub page: i64,
    pub location: Option<String>,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Bookmark {
    pub id: String,
    #[serde(deserialize_with = "whole")]
    pub page: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loc: Option<String>,
    pub label: String,
    #[serde(deserialize_with = "whole")]
    pub created_at: i64,
    #[serde(deserialize_with = "whole_or_none", skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<i64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Note {
    pub id: String,
    #[serde(deserialize_with = "whole")]
    pub page: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loc: Option<String>,
    pub text: String,
    pub color: String,
    #[serde(deserialize_with = "whole")]
    pub created_at: i64,
    #[serde(deserialize_with = "whole")]
    pub updated_at: i64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One row of the `books` store of `rmh-library-reader`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BookState {
    pub slug: String,
    /// 0 before the book was ever opened.
    #[serde(deserialize_with = "whole")]
    pub page: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loc: Option<String>,
    #[serde(deserialize_with = "whole_or_none", skip_serializing_if = "Option::is_none")]
    pub place_at: Option<i64>,
    pub bookmarks: Vec<Bookmark>,
    pub notes: Vec<Note>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tombstones: Option<Vec<Record>>,
    #[serde(deserialize_with = "whole")]
    pub updated_at: i64,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

pub fn bookmark_record(b: &Bookmark) -> Record {
    Record {
        id: b.id.clone(),
        kind: "bookmark".into(),
        page: b.page,
        location: b.loc.clone(),
        label: Some(b.label.clone()),
        body: None,
        created_at: b.created_at,
        updated_at: b.updated_at.unwrap_or(b.created_at),
        deleted_at: None,
    }
}

pub fn note_record(n: &Note) -> Record {
    Record {
        id: n.id.clone(),
        kind: "note".into(),
        page: n.page,
        location: n.loc.clone(),
        label: Some(n.color.clone()),
        body: Some(n.text.clone()),
        created_at: n.created_at,
        updated_at: n.updated_at,
        deleted_at: None,
    }
}

impl BookState {
    /// The live bookmarks and notes and the remembered deletions, as records.
    pub fn records(&self) -> Vec<Record> {
        let mut out: Vec<Record> =
            self.bookmarks.iter().map(bookmark_record).chain(self.notes.iter().map(note_record)).collect();
        let live = out.len();
        for gone in self.tombstones.iter().flatten() {
            if !out[..live].iter().any(|r| r.id == gone.id) {
                out.push(gone.clone());
            }
        }
        out
    }

    /// Replaces the bookmarks, notes and deletions with a merged set. The place is untouched.
    pub fn apply(&mut self, merged: &[Record]) {
        let live = |kind: &'static str| merged.iter().filter(move |r| r.deleted_at.is_none() && r.kind == kind);
        let at = |r: &Record| r.location.clone().filter(|l| !l.is_empty());
        let bookmarks = live("bookmark")
            .map(|r| Bookmark {
                id: r.id.clone(),
                page: r.page,
                loc: at(r),
                label: r.label.clone().unwrap_or_default(),
                created_at: r.created_at,
                updated_at: Some(r.updated_at),
                extra: self.bookmarks.iter().find(|b| b.id == r.id).map(|b| b.extra.clone()).unwrap_or_default(),
            })
            .collect();
        let notes = live("note")
            .map(|r| Note {
                id: r.id.clone(),
                page: r.page,
                loc: at(r),
                text: r.body.clone().unwrap_or_default(),
                color: r.label.clone().unwrap_or_else(|| DEFAULT_NOTE_COLOR.into()),
                created_at: r.created_at,
                updated_at: r.updated_at,
                extra: self.notes.iter().find(|n| n.id == r.id).map(|n| n.extra.clone()).unwrap_or_default(),
            })
            .collect();
        self.bookmarks = bookmarks;
        self.notes = notes;
        self.tombstones = Some(merged.iter().filter(|r| r.deleted_at.is_some()).cloned().collect());
    }

    /// Ids the server would refuse are replaced, and deletions older than 30 days forgotten (`prepareForSync`).
    pub fn prepare(&mut self, mut new_id: impl FnMut() -> String, now: i64) {
        let ids = self.bookmarks.iter_mut().map(|b| &mut b.id).chain(self.notes.iter_mut().map(|n| &mut n.id));
        for id in ids {
            if !valid_id(id) {
                *id = new_id();
            }
        }
        let mut gone = self.tombstones.take().unwrap_or_default();
        gone.retain(|t| !expired(t, now));
        self.tombstones = Some(gone);
    }

    /// Remembers deletions; a newer one of an id replaces the older.
    pub fn bury(&mut self, added: Vec<Record>) {
        if added.is_empty() {
            return;
        }
        let gone = self.tombstones.get_or_insert_default();
        gone.retain(|t| !added.iter().any(|a| a.id == t.id));
        gone.extend(added);
    }
}

/// `^[A-Za-z0-9_-]{21,40}$`
pub fn valid_id(id: &str) -> bool {
    (21..=40).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// What a deletion leaves behind: no caption and no words.
pub fn tombstone(mut record: Record, now: i64) -> Record {
    let at = now.max(record.updated_at + 1);
    record.label = None;
    record.body = None;
    record.updated_at = at;
    record.deleted_at = Some(at);
    record
}

/// Whether a record changed since it was last sent.
pub fn fingerprint(r: &Record) -> String {
    let deleted = r.deleted_at.map(|d| d.to_string()).unwrap_or_default();
    [
        r.kind.as_str(),
        &r.page.to_string(),
        r.location.as_deref().unwrap_or_default(),
        r.label.as_deref().unwrap_or_default(),
        r.body.as_deref().unwrap_or_default(),
        &r.updated_at.to_string(),
        &deleted,
    ]
    .join("\u{1}")
}

/// JavaScript's order of strings: by UTF-16 unit.
fn units(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

fn content(r: &Record) -> String {
    format!(
        "{}\u{1}{}\u{1}{}\u{1}{}\u{1}{}",
        r.kind,
        r.page,
        r.location.as_deref().unwrap_or_default(),
        r.label.as_deref().unwrap_or_default(),
        r.body.as_deref().unwrap_or_default()
    )
}

/// The newer wins; on a tie a deletion, then the larger content.
pub fn winner(a: &Record, b: &Record) -> Record {
    let first = if a.updated_at != b.updated_at {
        a.updated_at > b.updated_at
    } else if a.deleted_at.is_some() != b.deleted_at.is_some() {
        a.deleted_at.is_some()
    } else {
        units(&content(a), &content(b)) != Ordering::Less
    };
    if first { a.clone() } else { b.clone() }
}

fn expired(r: &Record, now: i64) -> bool {
    r.deleted_at.is_some_and(|at| now - at > TOMBSTONE_TTL_MS)
}

/// The union of the device's records and the server's, one winner per id (`mergeMarks(..).merged`).
pub fn merge(local: &[Record], remote: &[Record], now: i64) -> Vec<Record> {
    let mut by_id: HashMap<&str, Record> = remote.iter().map(|r| (r.id.as_str(), r.clone())).collect();
    for mine in local {
        let kept = by_id.get(mine.id.as_str()).map_or_else(|| mine.clone(), |other| winner(mine, other));
        by_id.insert(&mine.id, kept);
    }
    let mut merged: Vec<Record> = by_id.into_values().filter(|r| !expired(r, now)).collect();
    merged.sort_by(|a, b| {
        a.page.cmp(&b.page).then(a.created_at.cmp(&b.created_at)).then_with(|| units(&a.id, &b.id))
    });
    merged
}

/// The server's answer to a batch folded back in (`adoptCanonical`): its record replaces the one sent, unless that mark
/// changed again meanwhile. None when nothing differs.
pub fn adopt(local: &[Record], canonical: &[Record], sent: &[Record]) -> Option<Vec<Record>> {
    let sent: HashMap<&str, String> = sent.iter().map(|r| (r.id.as_str(), fingerprint(r))).collect();
    let mut changed = false;
    let out = local
        .iter()
        .map(|mine| {
            let theirs = canonical.iter().find(|c| c.id == mine.id);
            match theirs {
                Some(theirs) if sent.get(mine.id.as_str()) == Some(&fingerprint(mine)) => {
                    let mut next = theirs.clone();
                    next.location = next.location.or_else(|| mine.location.clone());
                    changed |= next != *mine;
                    next
                }
                _ => mine.clone(),
            }
        })
        .collect();
    changed.then_some(out)
}

pub struct Pick {
    pub page: i64,
    pub loc: Option<String>,
    pub at: i64,
    /// The server's place differs from the device's: say so.
    pub continued: bool,
}

/// The server's place, if it is the newer one (`pickPlace`). None keeps the device's.
pub fn pick_place(device: &BookState, server: Option<&Place>) -> Option<Pick> {
    let device_at = if device.page > 0 { device.place_at.unwrap_or(0) } else { 0 };
    let server = server.filter(|s| s.page >= 1 && s.updated_at > device_at)?;
    Some(Pick {
        page: server.page,
        loc: server.location.clone(),
        at: server.updated_at,
        continued: server.page != device.page || server.location != device.loc,
    })
}

/// 0 to 100.
pub fn percent_read(page: i64, pages: i64) -> i64 {
    if pages <= 0 || page <= 0 {
        return 0;
    }
    ((page.min(pages) as f64 / pages as f64 * 100.0).round() as i64).clamp(0, 100)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ID: &str = "aaaaaaaaaaaaaaaaaaaaa";

    fn record(updated: i64, deleted: Option<i64>, body: &str) -> Record {
        Record {
            id: ID.into(),
            kind: "note".into(),
            page: 1,
            body: Some(body.into()),
            updated_at: updated,
            deleted_at: deleted,
            ..Record::default()
        }
    }

    #[test]
    fn the_newer_wins_and_a_tie_goes_to_the_deletion() {
        let (old, new, gone) = (record(1, None, "a"), record(2, None, "b"), record(2, Some(2), ""));
        assert_eq!(winner(&old, &new), new);
        assert_eq!(winner(&new, &old), new);
        assert_eq!(winner(&new, &gone), gone);
        assert_eq!(winner(&gone, &new), gone);
        assert_eq!(winner(&record(2, None, "a"), &new), new);
        assert!(merge(&[gone], &[old], TOMBSTONE_TTL_MS + 3).is_empty());
    }

    #[test]
    fn a_saved_row_goes_round_unchanged() {
        let row = json!({
            "slug": "a", "page": 3, "loc": "e1:0:1/2:5", "placeAt": 10, "updatedAt": 11, "later": true,
            "bookmarks": [{ "id": ID, "page": 2, "label": "Page 2", "createdAt": 5 }], "notes": []
        });
        let state: BookState = serde_json::from_value(row.clone()).unwrap();
        assert_eq!(serde_json::to_value(&state).unwrap(), row);
        assert_eq!(state.records()[0].updated_at, 5);
    }

    #[test]
    fn the_newer_place_wins() {
        let state = BookState { page: 4, place_at: Some(100), ..BookState::default() };
        let server = |page, at| Place { page, location: None, updated_at: at };
        assert!(pick_place(&state, Some(&server(9, 100))).is_none());
        assert!(pick_place(&state, Some(&server(9, 101))).is_some_and(|p| p.continued));
        assert!(pick_place(&state, Some(&server(4, 101))).is_some_and(|p| !p.continued));
        assert_eq!(percent_read(3, 12), 25);
    }
}
