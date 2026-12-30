//! What the hub and the page say to each other (`engine/net/events.ts`). The hub has the room, the seed and the clock
//! of a race; each player's page has its own cloth, and says how its round goes.

use serde::{Deserialize, Serialize};

use super::data::Difficulty;
use super::round::Stats;

pub mod c2s {
    pub const CREATE: &str = "ls:create";
    pub const JOIN: &str = "ls:join";
    pub const QUICKPLAY: &str = "ls:quickplay";
    pub const BROWSE: &str = "ls:browse";
    pub const LEAVE: &str = "ls:leave";
    pub const READY: &str = "ls:ready";
    pub const SETTINGS: &str = "ls:settings";
    pub const START: &str = "ls:start";
    pub const KICK: &str = "ls:kick";
    pub const SCORE: &str = "ls:score";
    pub const FINISH: &str = "ls:finish";
    pub const REMATCH: &str = "ls:rematch";
    pub const TICKET: &str = "ls:ticket";
}

pub mod s2c {
    pub const LOBBY: &str = "ls:lobby";
    pub const BROWSE_RESULT: &str = "ls:browseResult";
    pub const JOINED: &str = "ls:joined";
    pub const ERROR: &str = "ls:error";
    pub const COUNTDOWN: &str = "ls:countdown";
    /// The host's press and the hub's answer have one name.
    pub const START: &str = "ls:start";
    pub const SCORES: &str = "ls:scores";
    pub const RESULTS: &str = "ls:results";
    pub const KICKED: &str = "ls:kicked";
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub socket_id: String,
    pub name: String,
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub is_host: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lobby {
    pub code: String,
    pub host_socket_id: String,
    pub is_public: bool,
    pub duration_sec: i32,
    pub difficulty: Difficulty,
    pub state: String,
    pub players: Vec<Player>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicLobby {
    pub code: String,
    pub host_name: String,
    pub player_count: i32,
    pub max_players: i32,
    pub duration_sec: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Joined {
    pub code: String,
    pub socket_id: String,
}

#[derive(Deserialize)]
pub struct Refusal {
    pub message: Option<String>,
}

#[derive(Deserialize)]
pub struct Countdown {
    pub seconds: i32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seat {
    pub socket_id: String,
    pub name: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Start {
    /// The same laundry for everyone in the room.
    pub seed: f64,
    pub duration_sec: i32,
    pub difficulty: Difficulty,
    pub roster: Vec<Seat>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Live {
    pub socket_id: String,
    pub score: f64,
    /// This player's own clock has run out.
    pub done: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    pub socket_id: String,
    pub name: String,
    pub avatar_url: Option<String>,
    pub score: f64,
    pub sorted: i32,
    /// From 1. Equals share one.
    pub place: usize,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Results {
    pub standings: Vec<Standing>,
}

/// What goes out with an event.
#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum Out {
    #[serde(rename_all = "camelCase")]
    Create {
        is_public: bool,
        duration_sec: i32,
        difficulty: Difficulty,
    },
    Code {
        code: String,
    },
    Ready {
        ready: bool,
    },
    #[serde(rename_all = "camelCase")]
    Public {
        is_public: bool,
    },
    #[serde(rename_all = "camelCase")]
    Duration {
        duration_sec: i32,
    },
    Pace {
        difficulty: Difficulty,
    },
    #[serde(rename_all = "camelCase")]
    Player {
        socket_id: String,
    },
    Ticket {
        token: String,
    },
    Report(Report),
    Nothing {},
}

/// A round as its player's page says it goes. The hub bounds it.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    score: i32,
    combo: i32,
    sorted: i32,
    wrong: i32,
    missed: i32,
    best_combo: i32,
}

impl From<Stats> for Report {
    fn from(stats: Stats) -> Self {
        let Stats { score, combo, best_combo, sorted, wrong, missed } = stats;
        Self { score, combo, sorted, wrong, missed, best_combo }
    }
}
