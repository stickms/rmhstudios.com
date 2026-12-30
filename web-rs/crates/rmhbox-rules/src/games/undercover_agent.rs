//! Undercover Agent: what `server/rmhbox/minigames/undercover-agent` and its page say to each other, the schemas'
//! bounds (`lib/rmhbox/undercover-agent/schemas.ts`) and who is who.
//!
//! `N` is a clue's number (a whole number or `"unlimited"`): a `serde_json::Value` on the server, `kit::json::Raw` in
//! the browser.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const CLUE_MAX_LENGTH: usize = 30;
/// How long a disconnected spymaster has to come back before an operative takes over.
pub const SPYMASTER_RECONNECT_GRACE_SECONDS: i64 = 10;
/// Most recent action-log entries carried by a state snapshot.
pub const SNAPSHOT_LOG_LIMIT: usize = 150;
/// Points each player receives when the game ends in a draw.
pub const DRAW_POINTS: f64 = 300.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Phase {
    #[default]
    TeamSetup,
    Setup,
    Clue,
    Guess,
    TurnTransition,
    BoardReveal,
    GameOver,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Team {
    #[default]
    Red,
    Blue,
}

impl Team {
    pub fn other(self) -> Team {
        match self {
            Team::Red => Team::Blue,
            Team::Blue => Team::Red,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Team::Red => "red",
            Team::Blue => "blue",
        }
    }
    /// The tile this team is looking for.
    pub fn agent(self) -> TileType {
        match self {
            Team::Red => TileType::RedAgent,
            Team::Blue => TileType::BlueAgent,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TileType {
    RedAgent,
    BlueAgent,
    Bystander,
    Assassin,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TileState {
    #[default]
    Hidden,
    Revealed,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Tile {
    pub position: u32,
    pub word: String,
    /// `null` for a hidden tile an operative is shown.
    #[serde(rename = "type")]
    pub kind: Option<TileType>,
    pub state: TileState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revealed_by: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TeamInfo {
    pub team_id: Team,
    /// Empty while the team has none.
    pub spymaster_id: String,
    pub operative_ids: Vec<String>,
    pub agents_total: u32,
    pub agents_revealed: u32,
    pub color: String,
}

impl TeamInfo {
    pub fn has(&self, user_id: &str) -> bool {
        self.spymaster_id == user_id || self.operative_ids.iter().any(|id| id == user_id)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Teams {
    pub red: TeamInfo,
    pub blue: TeamInfo,
}

impl Teams {
    pub fn get(&self, team: Team) -> &TeamInfo {
        match team {
            Team::Red => &self.red,
            Team::Blue => &self.blue,
        }
    }
    pub fn get_mut(&mut self, team: Team) -> &mut TeamInfo {
        match team {
            Team::Red => &mut self.red,
            Team::Blue => &mut self.blue,
        }
    }
    pub fn team_of(&self, user_id: &str) -> Option<Team> {
        [Team::Red, Team::Blue].into_iter().find(|team| self.get(*team).has(user_id))
    }
    /// The role and team of a member, spymasters first.
    pub fn role_of(&self, user_id: &str) -> (Role, Option<Team>) {
        if self.red.spymaster_id == user_id {
            (Role::Spymaster, Some(Team::Red))
        } else if self.blue.spymaster_id == user_id {
            (Role::Spymaster, Some(Team::Blue))
        } else if self.red.operative_ids.iter().any(|id| id == user_id) {
            (Role::Operative, Some(Team::Red))
        } else if self.blue.operative_ids.iter().any(|id| id == user_id) {
            (Role::Operative, Some(Team::Blue))
        } else {
            (Role::Spectator, None)
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Spymaster,
    #[default]
    Operative,
    Spectator,
}

impl Role {
    pub fn id(self) -> &'static str {
        match self {
            Role::Spymaster => "spymaster",
            Role::Operative => "operative",
            Role::Spectator => "spectator",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Winner {
    Red,
    Blue,
    Draw,
}

impl Winner {
    pub fn team(self) -> Option<Team> {
        match self {
            Winner::Red => Some(Team::Red),
            Winner::Blue => Some(Team::Blue),
            Winner::Draw => None,
        }
    }
}

impl From<Team> for Winner {
    fn from(team: Team) -> Self {
        match team {
            Team::Red => Winner::Red,
            Team::Blue => Winner::Blue,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clue<N> {
    pub word: String,
    pub number: N,
    pub team_id: Team,
    pub guesses_used: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LogEntry<P> {
    pub seq: u64,
    #[serde(rename = "type")]
    pub kind: String,
    pub timestamp: f64,
    pub payload: P,
}

/// What the page reads of a log entry's payload.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", bound(deserialize = "N: Deserialize<'de>"))]
pub struct LogPayload<N> {
    pub turn_number: Option<u32>,
    pub team: Option<Team>,
    pub team_id: Option<Team>,
    pub spymaster_id: Option<String>,
    pub operative_id: Option<String>,
    pub user_id: Option<String>,
    pub revealed_by: Option<String>,
    pub word: Option<String>,
    pub number: Option<N>,
    #[serde(rename = "type")]
    pub kind: Option<TileType>,
    pub tile_type: Option<TileType>,
    pub correct: Option<bool>,
    pub position: Option<u32>,
    pub reason: Option<String>,
    pub win_condition: Option<String>,
    pub winning_team: Option<Winner>,
    pub red_agents_revealed: Option<u32>,
    pub blue_agents_revealed: Option<u32>,
}

/// `getStateForPlayer` and `getStateForSpectator`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", bound(deserialize = "N: Deserialize<'de>, L: Deserialize<'de>"))]
pub struct Snapshot<N, L> {
    pub phase: Phase,
    pub grid: Vec<Tile>,
    pub teams: Teams,
    pub current_team: Team,
    pub current_clue: Option<Clue<N>>,
    pub guesses_remaining: i64,
    pub turn_number: u32,
    pub winner: Option<Winner>,
    pub win_reason: Option<String>,
    pub my_role: Role,
    pub my_team: Option<Team>,
    pub host_id: String,
    pub is_team_valid: bool,
    /// By tile position.
    pub highlight_counts: BTreeMap<String, u32>,
    pub time_remaining: i64,
    pub turn_timers_enabled: bool,
    pub action_log: Vec<LogEntry<L>>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Revealed {
    pub red: u32,
    pub blue: u32,
}

/// Every `UA_*` action as the page reads it: the fields its `type` carries, the rest absent.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", bound(deserialize = "N: Deserialize<'de>"))]
pub struct Action<N> {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub teams: Option<Teams>,
    #[serde(default)]
    pub is_valid: Option<bool>,
    #[serde(default)]
    pub grid: Option<Vec<Tile>>,
    #[serde(default)]
    pub key_card: Option<Vec<Tile>>,
    #[serde(default)]
    pub current_team: Option<Team>,
    #[serde(default)]
    pub team_id: Option<Team>,
    #[serde(default)]
    pub phase: Option<Phase>,
    #[serde(default)]
    pub turn_number: Option<u32>,
    #[serde(default)]
    pub timeout: Option<i64>,
    #[serde(default)]
    pub word: Option<String>,
    #[serde(default)]
    pub number: Option<N>,
    #[serde(default)]
    pub guesses_remaining: Option<i64>,
    #[serde(default)]
    pub position: Option<u32>,
    #[serde(default)]
    pub tile_type: Option<TileType>,
    #[serde(default)]
    pub revealed_by: Option<String>,
    #[serde(default)]
    pub agents_revealed: Option<Revealed>,
    #[serde(default)]
    pub team_agents_revealed: Option<u32>,
    #[serde(default)]
    pub team_agents_total: Option<u32>,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub winner: Option<Winner>,
    #[serde(default)]
    pub counts: Option<BTreeMap<String, u32>>,
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub time_remaining: Option<i64>,
    #[serde(default)]
    pub action_log_entries: Option<Vec<LogEntry<LogPayload<N>>>>,
}

/// The game's `gameSpecificData`, as its history reads it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", bound(deserialize = "N: Deserialize<'de>"))]
pub struct History<N> {
    #[serde(default)]
    pub game_log: Option<GameLog<N>>,
    /// The match's players with their scores, where whoever asks has them.
    #[serde(default)]
    pub players: Option<Vec<Finalist>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", bound(deserialize = "N: Deserialize<'de>"))]
pub struct GameLog<N> {
    pub initial_state: InitialState,
    pub actions: Vec<LogEntry<LogPayload<N>>>,
    #[serde(default)]
    pub final_results: Vec<Finalist>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Finalist {
    pub user_id: String,
    pub user_name: String,
    pub score: f64,
    pub rank: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct InitialState {
    pub words: Vec<String>,
    pub key_card: Option<KeyCard>,
    #[serde(rename = "teamASpymaster")]
    pub team_a_spymaster: Option<String>,
    #[serde(rename = "teamBSpymaster")]
    pub team_b_spymaster: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct KeyCard {
    #[serde(rename = "teamA")]
    pub team_a: Vec<String>,
    #[serde(rename = "teamB")]
    pub team_b: Vec<String>,
    pub neutral: Vec<String>,
    pub assassin: String,
}

/// `String.prototype.trim`'s and `\s`'s white space: Unicode's, less U+0085, with U+FEFF.
pub fn js_space(c: char) -> bool {
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}
