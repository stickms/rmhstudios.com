//! What goes to the hub and comes from it (`engine/net/events.ts`), as the React client writes and reads it.

use std::collections::BTreeMap;

use kit::json::{self, Raw};
use serde::{Deserialize, Serialize};

use super::data::{CharId, Difficulty};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LobbyPlayer {
    pub socket_id: String,
    pub user_id: String,
    pub name: String,
    pub slot: usize,
    pub char_id: Option<CharId>,
    pub ready: bool,
    pub is_host: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Lobby {
    pub code: String,
    pub is_public: bool,
    pub difficulty: Option<Difficulty>,
    pub players: Vec<LobbyPlayer>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PublicLobby {
    pub code: String,
    pub host_name: String,
    pub player_count: u32,
    pub max_players: u32,
    pub difficulty: Option<Difficulty>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Browse {
    pub lobbies: Vec<PublicLobby>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Joined {
    pub code: String,
    pub self_id: String,
    pub resume_token: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Failed {
    pub message: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct PeerLeft {
    pub slot: Option<usize>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Seat {
    pub slot: usize,
    pub user_id: String,
    pub name: String,
    pub char_id: CharId,
    #[serde(default)]
    pub is_host: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Start {
    pub seed: f64,
    pub difficulty: Difficulty,
    pub roster: Vec<Seat>,
    pub your_slot: usize,
    #[serde(default)]
    pub run_id: Option<String>,
}

/// A relayed message as it arrives. Its values are numbers, words, flags or null: each is read as the TypeScript's
/// `Number()`, `String()` or `===` would.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Heard {
    pub k: String,
    pub slot: Option<f64>,
    pub d: Option<BTreeMap<String, Raw>>,
}

impl Heard {
    fn raw(&self, key: &str) -> Option<&str> {
        Some(self.d.as_ref()?.get(key)?.0.as_str())
    }

    pub fn num(&self, key: &str) -> f64 {
        match self.raw(key) {
            None => f64::NAN,
            Some("null" | "false") => 0.0,
            Some("true") => 1.0,
            Some(raw) => match json::read::<String>(raw) {
                Some(word) if word.trim().is_empty() => 0.0,
                Some(word) => json::read(word.trim()).unwrap_or(f64::NAN),
                None => json::read(raw).unwrap_or(f64::NAN),
            },
        }
    }

    /// `Number(x) || fallback`.
    pub fn num_or(&self, key: &str, fallback: f64) -> f64 {
        let n = self.num(key);
        if n == 0.0 || n.is_nan() { fallback } else { n }
    }

    /// `x === 1`.
    pub fn is_one(&self, key: &str) -> bool {
        self.raw(key).and_then(json::read::<f64>) == Some(1.0)
    }

    pub fn word(&self, key: &str) -> Option<String> {
        let raw = self.raw(key)?;
        if raw == "null" {
            return None;
        }
        Some(json::read(raw).unwrap_or_else(|| raw.to_owned()))
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Ship {
    pub x: f64,
    pub y: f64,
    pub f: u8,
    pub fo: u8,
    pub l: f64,
    pub b: f64,
    pub d: u8,
    pub s: f64,
    pub p: f64,
    pub m: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Snapshot {
    pub hp: f64,
    pub mx: f64,
    pub idx: usize,
    pub bx: f64,
    pub by: f64,
    pub tl: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum Payload {
    Ship(Ship),
    World(Snapshot),
    Damage { v: f64 },
    Comment { text: String, color: String },
    Command { t: &'static str },
    Phase { t: &'static str, phase: &'static str },
    Stage { t: &'static str, stage: usize },
    Card { t: &'static str, index: usize, captured: u8 },
    Dialogue { t: &'static str, index: usize },
}

/// `dr:relay` going out.
#[derive(Clone, Debug, Serialize)]
pub struct Relay {
    pub k: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub d: Option<Payload>,
}

impl Relay {
    pub fn new(k: &'static str, d: Payload) -> Self {
        Self { k, slot: None, d: Some(d) }
    }
}
