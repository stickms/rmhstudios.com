//! What goes to the hub and the site and what comes back. The hub is unchanged
//! (`server/socket-server/handlers/neon-driftway.ts`): it keeps the lobby, gives the start and the end of a race, ranks
//! it and picks whom an ability slows. The page says where its car is and asks.

use kit::json::{Loose, Raw};
use serde::{Deserialize, Serialize};

pub const PATH: &str = "/socket/";

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LobbyPlayer {
    pub id: String,
    pub name: String,
    pub ready: bool,
    pub is_host: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LobbyState {
    pub room_id: String,
    pub players: Vec<LobbyPlayer>,
    pub game_started: bool,
    pub level_id: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Countdown {
    pub countdown_seconds: f64,
    pub level_id: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Started {
    pub level_id: f64,
}

/// `ndw:playerUpdate` and `ndw:scoreUpdate`.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Update {
    pub id: String,
    pub name: String,
    pub x: f64,
    pub speed: f64,
    pub distance: f64,
    pub score: f64,
    pub lane: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Slowdown {
    pub target_id: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Gone {
    pub id: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Rank {
    pub id: String,
    pub name: String,
    pub score: f64,
    pub rank: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Over {
    pub rankings: Vec<Rank>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Join<'a> {
    pub room_id: &'a str,
    pub player_name: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Room<'a> {
    pub room_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Start<'a> {
    pub room_id: &'a str,
    pub level_id: u8,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Position<'a> {
    pub room_id: &'a str,
    pub x: f64,
    pub speed: f64,
    pub distance: f64,
    pub score: f64,
    pub lane: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Score<'a> {
    pub room_id: &'a str,
    pub score: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finished<'a> {
    pub room_id: &'a str,
    pub final_score: f64,
}

// ── The site ──

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Row {
    pub username: String,
    pub high_score: f64,
}

/// What the score endpoint says of the run against the player's own.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Moment {
    pub kind: String,
    pub score: Loose,
    pub previous: Loose,
    pub rank: Loose,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Scored {
    pub ranked: Option<Loose>,
    pub moment: Option<Raw>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Submit<'a> {
    pub username: &'a str,
    pub score: f64,
    pub distance: f64,
    pub time_ms: f64,
    pub level: u8,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveGhost<'a> {
    pub game: &'static str,
    pub level: u8,
    pub data: &'a crate::engine::ghost::Trace,
    pub score: f64,
    pub duration_ms: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Owner {
    pub name: Option<String>,
    pub handle: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Ghost {
    pub data: crate::engine::ghost::Trace,
    #[serde(default)]
    pub owner: Owner,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct GhostAnswer {
    pub ghost: Option<Ghost>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Friend {
    pub user_id: String,
    pub name: Option<String>,
    pub handle: Option<String>,
    pub time_ms: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Friends {
    pub friends: Vec<Friend>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Assisted {
    pub profile: Option<crate::engine::assist::Profile>,
}

#[derive(Default, Deserialize, Clone, Copy)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub hold_to_press: bool,
    pub speed_floor: Loose,
    pub calm_visuals: bool,
    pub color_safe: bool,
    pub no_timed_input: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Assists {
    pub assists: Option<Settings>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Saved {
    pub save_data: Option<Raw>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Code {
    pub code: Option<String>,
}
