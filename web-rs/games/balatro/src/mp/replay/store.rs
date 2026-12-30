//! My Replays (`store.ts`): the record kept per match, its checks, retention and the in-memory store. The IndexedDB one
//! is `host::replay_store`. Every storage failure degrades to "no replays".

use std::cell::RefCell;

use super::super::bridge_protocol::MatchOutcome;
use super::super::types::{ReplayEvent, name_of};
use super::super::value::{Record, Value, to_value};
use super::log::{event_from_value, replay_limits};

pub const REPLAY_DB: &str = "rmh-balatro-replays";
pub const REPLAY_STORE: &str = "matches";

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ReplayPlayer {
    pub id: String,
    pub name: String,
}

/// The same keys as the TypeScript's records, so each client opens the other's.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayRecord {
    /// The match's runId.
    pub id: String,
    /// When the match started (ms since the epoch).
    pub at: f64,
    pub saved_at: f64,
    /// `match`, `practice` or `spectated`.
    pub kind: String,
    /// Whose replay this is.
    pub me: String,
    pub queue_mode: String,
    pub ruleset: String,
    pub players: Vec<ReplayPlayer>,
    pub result: Option<MatchOutcome>,
    /// Per player id: the contiguous log as received.
    pub logs: Record<Vec<ReplayEvent>>,
    /// Per player id: a log that hit a cap.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncated: Option<Record<bool>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReplayListEntry {
    pub id: String,
    pub at: f64,
    pub queue_mode: String,
    pub ruleset: String,
    pub players: Vec<String>,
    pub result: Option<MatchOutcome>,
}

/// `get` and `list` answer later; writes are done in the order they were asked for.
pub trait ReplayStore {
    fn put(&self, rec: ReplayRecord);
    fn get(&self, id: &str, done: Box<dyn FnOnce(Option<ReplayRecord>)>);
    /// Newest first, at most `KEEP_MATCHES`.
    fn list(&self, done: Box<dyn FnOnce(Vec<ReplayListEntry>)>);
    fn delete(&self, id: &str);
}

pub fn list_entry(r: &ReplayRecord) -> ReplayListEntry {
    ReplayListEntry {
        id: r.id.clone(),
        at: r.at,
        queue_mode: r.queue_mode.clone(),
        ruleset: r.ruleset.clone(),
        players: r.players.iter().take(16).map(|p| super::player_feed::slice16(&p.name, 64)).collect(),
        result: r.result,
    }
}

/// Newest first.
pub fn sort_newest(all: &mut [ReplayRecord]) {
    all.sort_by(|a, b| {
        b.at.total_cmp(&a.at).then_with(|| b.saved_at.total_cmp(&a.saved_at)).then_with(|| a.id.cmp(&b.id))
    });
}

/// The ids past the newest `keep` (to delete).
pub fn over_retention(all: &[ReplayRecord], keep: usize) -> Vec<String> {
    let mut all: Vec<&ReplayRecord> = all.iter().collect();
    all.sort_by(|a, b| {
        b.at.total_cmp(&a.at).then_with(|| b.saved_at.total_cmp(&a.saved_at)).then_with(|| a.id.cmp(&b.id))
    });
    all.into_iter().skip(keep).map(|r| r.id.clone()).collect()
}

/// `isReplayRecord`, then typed: exactly as strict as the TypeScript, whose store deletes what fails it. None for a
/// value that is not a usable record.
pub fn record_from_value(v: &Value) -> Option<ReplayRecord> {
    let o = v.as_object()?;
    let text = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_owned);
    let num = |k: &str| o.get(k).and_then(Value::as_f64);
    let (id, at, saved_at) = (text("id")?, num("at")?, num("savedAt")?);
    let (me, queue_mode, ruleset) = (text("me")?, text("queueMode")?, text("ruleset")?);
    let players = o
        .get("players")?
        .as_array()?
        .iter()
        .map(|p| {
            let s = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
            ReplayPlayer { id: s("id"), name: s("name") }
        })
        .collect();
    let mut logs = Record::new();
    let mut file = |key: String, list: &Value| -> Option<()> {
        let events = list.as_array()?.iter().map(event_from_value).collect::<Option<Vec<_>>>()?;
        logs.insert(key, events);
        Some(())
    };
    match o.get("logs")? {
        Value::Obj(all) => {
            for (key, list) in all.iter() {
                file(key.clone(), list)?;
            }
        }
        Value::Arr(all) => {
            for (at, list) in all.iter().enumerate() {
                file(at.to_string(), list)?;
            }
        }
        _ => return None,
    }
    let result = match o.get("result").and_then(Value::as_str) {
        Some("win") => Some(MatchOutcome::Win),
        Some("lose") => Some(MatchOutcome::Lose),
        Some("draw") => Some(MatchOutcome::Draw),
        _ => None,
    };
    let truncated = o
        .get("truncated")
        .and_then(Value::as_object)
        .map(|t| t.iter().map(|(k, v)| (k.clone(), v.as_bool().unwrap_or(false))).collect::<Record<bool>>());
    let kind = text("kind").unwrap_or_else(|| "match".to_owned());
    Some(ReplayRecord { id, at, saved_at, kind, me, queue_mode, ruleset, players, result, logs, truncated })
}

/// The record as the value that is stored.
pub fn record_to_value(r: &ReplayRecord) -> Value {
    to_value(r)
}

/// `QueueMode` as a record holds it.
pub fn mode_name(mode: &super::super::types::QueueMode) -> String {
    name_of(mode)
}

/// In-memory store (tests, and the fallback where IndexedDB is unavailable).
pub struct MemoryReplayStore {
    rows: RefCell<Vec<ReplayRecord>>,
    keep: usize,
}

impl Default for MemoryReplayStore {
    fn default() -> Self {
        Self::new(replay_limits::KEEP_MATCHES)
    }
}

impl MemoryReplayStore {
    pub fn new(keep: usize) -> Self {
        Self { rows: RefCell::new(Vec::new()), keep }
    }

    pub fn size(&self) -> usize {
        self.rows.borrow().len()
    }
}

impl ReplayStore for MemoryReplayStore {
    fn put(&self, rec: ReplayRecord) {
        let mut rows = self.rows.borrow_mut();
        rows.retain(|r| r.id != rec.id);
        rows.push(rec);
        sort_newest(&mut rows);
        rows.truncate(self.keep);
    }

    fn get(&self, id: &str, done: Box<dyn FnOnce(Option<ReplayRecord>)>) {
        let found = self.rows.borrow().iter().find(|r| r.id == id).cloned();
        done(found);
    }

    fn list(&self, done: Box<dyn FnOnce(Vec<ReplayListEntry>)>) {
        let list = self.rows.borrow().iter().take(self.keep).map(list_entry).collect();
        done(list);
    }

    fn delete(&self, id: &str) {
        self.rows.borrow_mut().retain(|r| r.id != id);
    }
}
