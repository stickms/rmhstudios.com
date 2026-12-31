//! The roster's state (`store.ts`). The server is the source of truth; edits apply at once and are saved per character
//! after a short pause. The caller does the waiting and the requests:
//!
//! - `begin_load` says whether to `GET` [`CHARACTERS_PATH`]; hand the answer to `loaded` (or `load_failed`).
//! - `loaded`, `create`, `add`, `update`, `duplicate` say which to save: after [`SAVE_DELAY_MS`] call `due(id, turn)`
//!   with the number given, which is the body to `PUT` unless a later edit took the turn; then `saved(id, ok)`.
//! - `remove` gives what to put back if the `DELETE` fails (`restore`).

use serde::{Deserialize, Serialize};

use super::factory::{clone_character, new_character, normalize_character};
use super::types::*;
use super::value::Value;

pub const CHARACTERS_PATH: &str = "/api/rmhcharacters/characters";
/// The old local roster, uploaded once.
pub const LEGACY_KEY: &str = "rmhcharacters:roster";
pub const SAVE_DELAY_MS: f64 = 1200.0;
/// Browsers cap a keepalive body at 64 KiB.
pub const KEEPALIVE_MAX: usize = 60_000;

/// `PUT`/`DELETE` of one character.
pub fn character_path(id: &str) -> String {
    format!("{CHARACTERS_PATH}/{id}")
}

/// What the list endpoint answers.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CharacterList {
    pub characters: Vec<Character>,
}

/// What the save endpoint takes.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaveBody {
    pub character: Character,
}

/// The characters of the old local roster (`{ v: 1, d: [...] }`), normalised.
pub fn legacy_roster(stored: Option<&str>, env: &mut dyn Env) -> Vec<Character> {
    let Some(envelope) = stored.and_then(Value::parse) else { return Vec::new() };
    if envelope.get("v").num().is_none_or(|v| v > 1.0) {
        return Vec::new();
    }
    envelope.get("d").arr().iter().filter_map(|c| normalize_character(c, env)).collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SyncState {
    #[default]
    Saved,
    Saving,
    Pending,
    Error,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Idle,
    Loading,
    Ready,
    Error,
}

/// A save to start the pause of.
pub type Turn = (String, u32);

#[derive(Clone, Debug, Default)]
pub struct Roster {
    pub status: Status,
    pub characters: Vec<Character>,
    pub sync: Dict<SyncState>,
    /// Characters uploaded from this browser's old local roster on the last load.
    pub migrated: usize,
    /// Which wait is each character's last.
    waits: Dict<u32>,
    turns: u32,
    /// The old roster's uploads not yet answered, and whether one failed.
    uploading: Vec<String>,
    upload_failed: bool,
}

impl Roster {
    pub fn get(&self, id: &str) -> Option<&Character> {
        self.characters.iter().find(|c| c.id == id)
    }

    pub fn sync_of(&self, id: &str) -> SyncState {
        self.sync.get(id).copied().unwrap_or_default()
    }

    pub fn begin_load(&mut self) -> bool {
        if matches!(self.status, Status::Loading | Status::Ready) {
            return false;
        }
        self.status = Status::Loading;
        true
    }

    /// `local` is [`legacy_roster`]. Those the account does not have come back to be saved at once (`body`, then
    /// `saved`); when `saved` returns true, forget [`LEGACY_KEY`].
    pub fn loaded(&mut self, characters: Vec<Character>, local: Vec<Character>) -> Vec<String> {
        self.status = Status::Ready;
        self.characters = characters;
        let missing: Vec<Character> = local.into_iter().filter(|c| self.get(&c.id).is_none()).collect();
        let ids: Vec<String> = missing.iter().map(|c| c.id.clone()).collect();
        self.migrated = missing.len();
        self.characters.extend(missing);
        self.uploading.clone_from(&ids);
        self.upload_failed = false;
        ids
    }

    pub fn load_failed(&mut self) {
        self.status = Status::Error;
    }

    fn schedule(&mut self, id: &str) -> Turn {
        self.turns += 1;
        self.waits.insert(id, self.turns);
        self.sync.insert(id, SyncState::Pending);
        (id.to_owned(), self.turns)
    }

    pub fn create(&mut self, system: GameSystem, env: &mut dyn Env) -> Turn {
        let c = new_character(system, env);
        let id = c.id.clone();
        self.characters.insert(0, c);
        self.schedule(&id)
    }

    pub fn add(&mut self, list: Vec<Character>) -> Vec<Turn> {
        let ids: Vec<String> = list.iter().map(|c| c.id.clone()).collect();
        self.characters.splice(0..0, list);
        ids.iter().map(|id| self.schedule(id)).collect()
    }

    pub fn update(&mut self, id: &str, now: f64, patch: impl FnOnce(&mut Character)) -> Turn {
        if let Some(c) = self.characters.iter_mut().find(|c| c.id == id) {
            patch(c);
            c.base_mut().updated_at = now;
        }
        self.schedule(id)
    }

    /// `update` with the character already changed.
    pub fn put(&mut self, next: Character, now: f64) -> Turn {
        let id = next.id.clone();
        self.update(&id, now, |c| *c = next)
    }

    pub fn duplicate(&mut self, id: &str, env: &mut dyn Env) -> Option<Turn> {
        let c = self.get(id)?;
        let name = if c.name.is_empty() { String::new() } else { format!("{} (copy)", c.name) };
        let copy = clone_character(c, Some(&name), env);
        let id = copy.id.clone();
        self.characters.insert(0, copy);
        Some(self.schedule(&id))
    }

    /// The pause is over: the body to save, unless the character was edited since (or is gone).
    pub fn due(&mut self, id: &str, turn: u32) -> Option<SaveBody> {
        if self.waits.get(id) != Some(&turn) {
            return None;
        }
        self.waits.remove(id);
        self.body(id)
    }

    /// The body to save now.
    pub fn body(&mut self, id: &str) -> Option<SaveBody> {
        let character = self.get(id)?.clone();
        self.sync.insert(id, SyncState::Saving);
        Some(SaveBody { character })
    }

    /// The save was answered. True once every upload of the old roster has succeeded.
    pub fn saved(&mut self, id: &str, ok: bool) -> bool {
        if !ok {
            self.sync.insert(id, SyncState::Error);
        } else if self.sync.get(id) == Some(&SyncState::Saving) {
            self.sync.insert(id, SyncState::Saved);
        }
        let Some(at) = self.uploading.iter().position(|x| x == id) else { return false };
        self.uploading.remove(at);
        self.upload_failed |= !ok;
        self.uploading.is_empty() && !self.upload_failed
    }

    /// Takes the character out; the list as it was, to `restore` if the request fails.
    pub fn remove(&mut self, id: &str) -> Vec<Character> {
        let before = self.characters.clone();
        self.waits.remove(id);
        self.sync.remove(id);
        self.characters.retain(|c| c.id != id);
        before
    }

    pub fn restore(&mut self, before: Vec<Character>) {
        self.characters = before;
    }

    /// Every pending save, to send now (page hide, leaving the app).
    pub fn flush(&mut self) -> Vec<(String, SaveBody)> {
        let ids: Vec<String> = self.waits.iter().map(|(id, _)| id.to_owned()).collect();
        self.waits = Dict::new();
        ids.into_iter().filter_map(|id| Some((id.clone(), self.body(&id)?))).collect()
    }
}
