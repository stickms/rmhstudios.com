//! What the app sends and hears beside the games (`lib/rmhbox/schemas.ts`, `types.ts`).

use std::collections::BTreeMap;
use std::fmt;

use kit::json::{self, Raw};
use rmhbox_rules::types::{PublicLobby, Ranking, Standing, VoteCandidate};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A game setting's value. `rmhbox_rules::types::Value` cannot be read by `kit::json`, which needs a type to be asked.
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Bool(bool),
    Num(f64),
    Str(String),
}

impl Val {
    pub fn read(raw: &str) -> Option<Self> {
        match raw.trim() {
            "true" => Some(Val::Bool(true)),
            "false" => Some(Val::Bool(false)),
            t if t.starts_with('"') => json::read(t).map(Val::Str),
            t => json::read(t).map(Val::Num),
        }
    }
    pub fn of(value: &rmhbox_rules::types::Value) -> Self {
        use rmhbox_rules::types::Value;
        match value {
            Value::Bool(b) => Val::Bool(*b),
            Value::Num(n) => Val::Num(*n),
            Value::Text(s) => Val::Str((*s).to_owned()),
            Value::Str(s) => Val::Str(s.clone()),
        }
    }
}

impl fmt::Display for Val {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Val::Bool(b) => write!(f, "{b}"),
            Val::Num(n) => f.write_str(&kit::js::short(*n)),
            Val::Str(s) => f.write_str(s),
        }
    }
}

impl Serialize for Val {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Val::Bool(b) => to.serialize_bool(*b),
            Val::Num(n) if n.fract() == 0.0 && n.abs() < 9e15 => to.serialize_i64(*n as i64),
            Val::Num(n) => to.serialize_f64(*n),
            Val::Str(s) => to.serialize_str(s),
        }
    }
}

impl<'de> Deserialize<'de> for Val {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let raw = Raw::deserialize(from)?;
        Val::read(&raw.0).ok_or_else(|| serde::de::Error::custom("a setting"))
    }
}

pub type Values = BTreeMap<String, Val>;

#[derive(Serialize)]
pub struct Nothing {}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InLobby<'a> {
    pub lobby_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Target<'a> {
    pub lobby_id: &'a str,
    pub target_user_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Promote<'a> {
    pub lobby_id: &'a str,
    pub user_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chat<'a> {
    pub lobby_id: &'a str,
    pub content: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Game<'a> {
    pub lobby_id: &'a str,
    pub minigame_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings<'a, V: Serialize> {
    pub lobby_id: &'a str,
    pub settings: V,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Skip<'a> {
    pub lobby_id: &'a str,
    pub from_state: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Select<'a> {
    pub lobby_id: &'a str,
    pub target_player_id: &'a str,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Created {
    pub lobby_id: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Browse {
    pub lobbies: Vec<PublicLobby>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Failure {
    pub code: String,
    pub message: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SpectatorTarget {
    pub target_player_id: String,
    pub target_player_name: String,
    pub available_players: Vec<Named>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Named {
    pub user_id: String,
    pub user_name: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SettingsOpened {
    pub minigame_id: String,
    pub display_name: String,
    pub current_values: Values,
    pub mode: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SettingsUpdated {
    pub current_values: Values,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct VoteStarted {
    pub candidates: Vec<VoteCandidate>,
    pub duration_seconds: f64,
    pub ends_at: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct VoteUpdate {
    pub tallies: BTreeMap<String, f64>,
    pub ends_at: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Instructions {
    pub title: String,
    pub description: String,
    pub rules: Vec<String>,
    pub tips: Vec<String>,
    pub duration_seconds: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preloading {
    pub user_id: String,
    pub user_name: String,
    pub ready: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub players: Vec<Preloading>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Countdown {
    pub seconds: f64,
}

/// `rmhbox:game:round_results`. An award's words are the server's.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Results {
    pub rankings: Vec<Ranking>,
    pub awards: Vec<rmhbox_rules::types::Award>,
    pub session_standings: Vec<Standing>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Match {
    pub match_id: String,
    pub minigame_display_name: String,
    pub player_count: i64,
    pub winner_user_name: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Session {
    pub standings: Vec<Standing>,
    pub match_history: Vec<Match>,
}

// ─── The numbered changes (`applyLobbyAction`) ───────────────────

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Action {
    #[serde(rename = "type")]
    pub kind: String,
    pub payload: Raw,
    pub seq: Option<i64>,
}

/// Every payload's fields; each change reads the ones it has.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Change {
    pub user_id: String,
    pub user_name: Option<String>,
    pub avatar_url: Option<String>,
    pub new_host_user_id: String,
    pub is_ready: bool,
    pub is_away: bool,
    pub state: Option<rmhbox_rules::types::LobbyState>,
    pub id: String,
    pub content: String,
    pub timestamp: f64,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub game: Option<rmhbox_rules::types::GameInfo<Raw>>,
    pub minigame_id: String,
    pub display_name: String,
    pub total_duration: f64,
    pub time_remaining: Option<f64>,
    pub show_skip: Option<bool>,
    pub current: i64,
    pub total: i64,
}

/// `SETTINGS_UPDATED` carries the settings it changed.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LobbyPatch {
    pub is_public: Option<bool>,
    pub max_players: Option<u32>,
    pub max_spectators: Option<u32>,
    pub allow_mid_game_join: Option<bool>,
    pub allow_spectator_promotion: Option<bool>,
}
