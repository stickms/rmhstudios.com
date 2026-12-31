//! `persistence.ts`: the ten local slots and the account's save. The storage keys and the endpoint are React's, and a
//! save is written as React writes it, with all it came with.

use kit::json::{self, Raw};
use serde::{Serialize, Serializer};

use super::json::{Ordered, number, raw, read};
use super::progress;
use super::types::State;

pub const SAVE: &str = "/api/versecraft/save";
pub const PROGRESS: &str = "/api/versecraft/progress";
pub const SLOTS: usize = 10;
/// How long the account is waited for, in milliseconds.
pub const TIMEOUT: f64 = 20_000.0;
const VERSION: &str = "0.1.0";

/// The key of a slot; slot 0 is saved by itself.
pub fn key(slot: usize) -> String {
    ["versecraft-save-", &number(slot as f64)].concat()
}

/// The state as a save holds it: without the screens to go back to and the score on show.
struct Saved<'a>(&'a State);

impl Serialize for Saved<'_> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        self.0.write(to, &["currentPoemScore", "screenStack"])
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveFile<'a> {
    version: &'a str,
    slot_id: usize,
    timestamp: f64,
    playtime: f64,
    state: Saved<'a>,
    chapter_title: &'a str,
    player_name: &'a str,
}

/// What is stored under [`key`].
pub fn save_file(state: &State, slot: usize, now: f64) -> Raw {
    raw(&SaveFile {
        version: VERSION,
        slot_id: slot,
        timestamp: now,
        playtime: state.playtime,
        state: Saved(state),
        chapter_title: &state.current_chapter,
        player_name: &state.settings.player_name,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Payload<'a> {
    save_data: Saved<'a>,
    progress: progress::Progress,
}

/// What is posted to [`SAVE`].
pub fn db_payload(state: &State) -> Raw {
    raw(&Payload { save_data: Saved(state), progress: progress::local(state) })
}

/// The object a stored slot is, if it is one (`loadGame`). Its `state` may be taken with [`saved_state`].
pub fn parse(stored: &str) -> Option<Ordered<Raw>> {
    json::read(stored)
}

/// The fields of a save file's state.
pub fn saved_state(file: &Ordered<Raw>) -> Ordered<Raw> {
    file.get("state").and_then(read).unwrap_or_default()
}

/// What the list of slots shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slot {
    pub player_name: String,
    pub chapter_title: String,
    pub playtime: f64,
    /// Milliseconds since 1970.
    pub timestamp: f64,
}

pub fn slot(stored: &str) -> Option<Slot> {
    let file = parse(stored)?;
    let text = |key: &str| file.get(key).and_then(read).unwrap_or_default();
    let figure = |key: &str| file.get(key).and_then(read).unwrap_or_default();
    Some(Slot {
        player_name: text("playerName"),
        chapter_title: text("chapterTitle"),
        playtime: figure("playtime"),
        timestamp: figure("timestamp"),
    })
}

/// `1h 5m`.
pub fn format_playtime(seconds: f64) -> String {
    let hours = (seconds / 3600.0).floor();
    let minutes = [&number((seconds % 3600.0 / 60.0).floor()), "m"].concat();
    if hours > 0.0 { [&number(hours), "h ", &minutes].concat() } else { minutes }
}
