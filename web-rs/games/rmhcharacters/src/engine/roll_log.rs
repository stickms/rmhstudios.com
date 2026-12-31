//! The roll log: the last 50 rolls of one character, on this device only (`roll-log.ts`). The caller reads and writes
//! the storage; these say what is in it (`lib/core/persist`'s envelope `{ v, d }`).

use serde::{Deserialize, Serialize};

use super::value::{Value, obj};

pub const ROLL_LOG_PREFIX: &str = "rmhcharacters:rolls:";
pub const ROLL_LOG_MAX: usize = 50;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RollLogEntry {
    /// Epoch milliseconds.
    pub at: f64,
    pub label: String,
    /// The roll written out.
    pub text: String,
    pub total: f64,
}

/// The storage key of one character's log.
pub fn key(character_id: &str) -> String {
    format!("{ROLL_LOG_PREFIX}{character_id}")
}

fn entry(v: &Value) -> Option<RollLogEntry> {
    Some(RollLogEntry {
        at: v.get("at").num()?,
        label: v.get("label").str()?.to_owned(),
        text: v.get("text").str()?.to_owned(),
        total: v.get("total").num()?,
    })
}

/// What is under the key, newest first; a corrupt or newer one reads as empty.
pub fn read(stored: Option<&str>) -> Vec<RollLogEntry> {
    let Some(envelope) = stored.and_then(Value::parse) else { return Vec::new() };
    if envelope.get("v").num().is_none_or(|v| v > 1.0) {
        return Vec::new();
    }
    envelope.get("d").arr().iter().filter_map(entry).take(ROLL_LOG_MAX).collect()
}

/// The log with the roll at its head, and the text to store.
pub fn append(stored: Option<&str>, new: RollLogEntry) -> (Vec<RollLogEntry>, String) {
    let mut next = vec![new];
    next.extend(read(stored));
    next.truncate(ROLL_LOG_MAX);
    let list: Vec<Value> = next
        .iter()
        .map(|e| obj! { "at": e.at, "label": e.label.clone(), "text": e.text.clone(), "total": e.total })
        .collect();
    let text = obj! { "v": 1, "d": Value::Arr(list) }.text();
    (next, text)
}
