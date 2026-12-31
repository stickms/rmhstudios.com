//! `lib/rmhbox/types.ts`. Names on the wire are the TypeScript's; an optional field is left out where TypeScript leaves
//! it out and `null` where TypeScript writes `null`. Where a value may be anything, the type takes a parameter `V`: the
//! server puts `serde_json::Value` there, the page `kit::json::Raw`.

use std::collections::BTreeMap;
use std::fmt;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A game setting's value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    Num(f64),
    Text(&'static str),
    Str(String),
}

impl Value {
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn as_num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Text(s) => Some(s),
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Value::Bool(b) => to.serialize_bool(*b),
            // As `JSON.stringify` writes a whole number.
            Value::Num(n) if n.fract() == 0.0 && n.abs() < 9e15 => to.serialize_i64(*n as i64),
            Value::Num(n) => to.serialize_f64(*n),
            Value::Text(s) => to.serialize_str(s),
            Value::Str(s) => to.serialize_str(s),
        }
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Any;
        impl Visitor<'_> for Any {
            type Value = Value;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a setting")
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Value, E> {
                Ok(Value::Bool(v))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<Value, E> {
                Ok(Value::Num(v as f64))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<Value, E> {
                Ok(Value::Num(v as f64))
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> Result<Value, E> {
                Ok(Value::Num(v))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Value, E> {
                Ok(Value::Str(v.to_owned()))
            }
        }
        from.deserialize_any(Any)
    }
}

pub type SettingValues = BTreeMap<String, Value>;

#[derive(Debug, Serialize)]
pub struct Setting {
    pub key: &'static str,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub default: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub options: &'static [&'static str],
    #[serde(rename = "maxLength", skip_serializing_if = "Option::is_none")]
    pub max_length: Option<f64>,
}

#[derive(Debug)]
pub struct Minigame {
    pub id: &'static str,
    pub display_name: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    pub icon: &'static str,
    pub min_players: usize,
    pub max_players: usize,
    pub estimated_seconds: u32,
    pub supports_teams: bool,
    pub instruction_seconds: u32,
    pub preload_images: &'static [&'static str],
    pub preload_sounds: &'static [&'static str],
    pub preload_data: &'static [&'static str],
    pub preload_bytes: u64,
    pub join_policy: &'static str,
    pub tags: &'static [&'static str],
    pub settings: &'static [Setting],
}

/// `'shared-privileged' | 'competitive-individual'`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpectatorMode {
    SharedPrivileged,
    CompetitiveIndividual,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LobbyState {
    #[default]
    Waiting,
    Voting,
    GameSettings,
    Instructions,
    Preloading,
    Countdown,
    Playing,
    RoundResults,
    SessionResults,
    Disbanded,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LobbySettings {
    pub is_public: bool,
    pub max_players: u32,
    pub max_spectators: u32,
    pub allow_mid_game_join: bool,
    pub allow_spectator_promotion: bool,
    pub auto_start_threshold: Option<u32>,
    pub game_duration_override: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerInfo {
    pub user_id: String,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub is_connected: bool,
    pub is_ready: bool,
    pub is_away: bool,
    pub score: f64,
    pub round_score: f64,
    pub is_host: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpectatorInfo {
    pub user_id: String,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub is_connected: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", bound(deserialize = "V: Deserialize<'de> + Default"))]
pub struct GameInfo<V> {
    pub minigame_id: String,
    pub display_name: String,
    /// `instructions`, `preloading`, `countdown`, `playing` or `results`.
    pub phase: String,
    pub time_remaining: Option<f64>,
    #[serde(default)]
    pub public_state: V,
    #[serde(default)]
    pub private_state: V,
    #[serde(default)]
    pub spectator_mode: Option<SpectatorMode>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectedGame {
    pub minigame_id: String,
    pub display_name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: String,
    pub user_id: String,
    pub user_name: String,
    pub content: String,
    pub timestamp: f64,
    /// `user` or `system`.
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerSnapshot {
    /// -1 is endless.
    pub total: i64,
    pub remaining: i64,
    pub paused: bool,
    pub infinite: bool,
    pub show_skip: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", bound(deserialize = "V: Deserialize<'de> + Default"))]
pub struct LobbyView<V> {
    pub lobby_id: String,
    pub host_user_id: String,
    pub state: LobbyState,
    pub settings: LobbySettings,
    pub players: Vec<PlayerInfo>,
    pub spectators: Vec<SpectatorInfo>,
    pub current_game: Option<GameInfo<V>>,
    pub selected_game: Option<SelectedGame>,
    pub round_number: u32,
    pub chat: Vec<ChatMessage>,
    /// `player` or `spectator`.
    pub my_role: String,
    pub my_user_id: String,
    pub seq: u64,
    pub match_history: Vec<V>,
    #[serde(default)]
    pub timer: Option<TimerSnapshot>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicLobby {
    pub lobby_id: String,
    pub host_name: String,
    pub player_count: u32,
    pub max_players: u32,
    pub spectator_count: u32,
    pub state: LobbyState,
    pub current_game: Option<String>,
    pub selected_game: Option<String>,
    pub round_number: u32,
}

/// A sequenced change to the lobby (`rmhbox:game:action` with `seq`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameAction<V> {
    #[serde(rename = "type")]
    pub kind: String,
    pub payload: V,
    pub seq: u64,
    pub timestamp: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ranking {
    pub user_id: String,
    pub user_name: String,
    pub score: f64,
    pub rank: u32,
    pub deltas: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Award {
    pub user_id: String,
    pub title: String,
    pub description: String,
    pub icon: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    pub user_id: String,
    pub user_name: String,
    pub total_score: f64,
    pub wins: u32,
    pub rank: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundResults {
    pub minigame_id: String,
    pub rankings: Vec<Ranking>,
    pub awards: Vec<Award>,
    pub round_number: u32,
    pub session_standings: Vec<Standing>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoteCandidate {
    pub minigame_id: String,
    pub display_name: String,
    pub description: String,
    pub category: String,
    pub icon: String,
    pub player_range: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Error {
    pub code: String,
    pub message: String,
}
