//! What the hub and the page say to each other (`engine/net/events.ts`). The page sees what its seat was sent and
//! nothing else: dice it may not see arrive as `null`, and another's hand as a count.

use kit::json::Raw;
use serde::{Deserialize, Serialize};

use super::data::{BotLevel, HouseRules};
use super::deck::Card;
use super::rules::Change;
use super::table_read::Acc;

pub mod c2s {
    pub const CREATE: &str = "gh:create";
    pub const JOIN: &str = "gh:join";
    pub const QUICKPLAY: &str = "gh:quickplay";
    pub const BROWSE: &str = "gh:browse";
    pub const LEAVE: &str = "gh:leave";
    pub const READY: &str = "gh:ready";
    pub const SETTINGS: &str = "gh:settings";
    pub const START: &str = "gh:start";
    pub const KICK: &str = "gh:kick";
    pub const ADD_BOT: &str = "gh:add-bot";
    pub const REMOVE_BOT: &str = "gh:remove-bot";
    pub const PLAY: &str = "gh:play";
    pub const ROLL: &str = "gh:roll";
    pub const CLAIM: &str = "gh:claim";
    pub const CALL: &str = "gh:call";
    pub const SOUND_END: &str = "gh:end";
    pub const PASS: &str = "gh:pass";
    pub const CHAT: &str = "gh:chat";
    pub const REMATCH: &str = "gh:rematch";
    pub const HOUSE_RULES: &str = "gh:houseRules";
    pub const TICKET: &str = "gh:ticket";
}

pub mod s2c {
    pub const LOBBY: &str = "gh:lobby";
    pub const BROWSE_RESULT: &str = "gh:browseResult";
    pub const JOINED: &str = "gh:joined";
    pub const ERROR: &str = "gh:error";
    pub const COUNTDOWN: &str = "gh:countdown";
    pub const STATE: &str = "gh:state";
    pub const RESULTS: &str = "gh:results";
    pub const CHAT: &str = "gh:chat";
    pub const KICKED: &str = "gh:kicked";
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Bot {
    pub n: i32,
    pub level: BotLevel,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LobbyPlayer {
    pub socket_id: String,
    #[serde(default)]
    pub name: String,
    pub bot: Option<Bot>,
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub ready: bool,
    #[serde(default)]
    pub is_host: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lobby {
    #[serde(default)]
    pub is_public: bool,
    /// Read through `rules::of`: an older hub sends none.
    pub rules: Option<Raw>,
    pub code: String,
    pub host_socket_id: String,
    pub state: String,
    pub players: Vec<LobbyPlayer>,
    pub max_players: i32,
    #[serde(default)]
    pub practice: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicLobby {
    pub code: String,
    pub host_name: String,
    pub player_count: i32,
    #[serde(default)]
    pub bots: i32,
    pub max_players: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub socket_id: String,
    pub seat_no: i32,
    #[serde(default)]
    pub name: String,
    pub bot: Option<Bot>,
    pub avatar_url: Option<String>,
    pub hand_count: i32,
    #[serde(default)]
    pub warded: bool,
    #[serde(default)]
    pub connected: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Dice {
    pub faces: Option<Vec<i32>>,
    pub total: Option<i32>,
    pub glimpsed: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Claim {
    pub socket_id: String,
    pub total: Option<i32>,
    /// Null until the reveal.
    pub lie: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub target_socket_id: String,
    pub correct: bool,
    pub drew_socket_id: Option<String>,
    pub drawn: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub id: i64,
    pub kind: String,
    pub changes: Option<Vec<Change>>,
    pub actor_name: Option<String>,
    pub target_name: Option<String>,
    pub actor_bot: Option<Bot>,
    pub target_bot: Option<Bot>,
    pub amount: Option<i32>,
    pub total: Option<i32>,
    pub effect: Option<String>,
    pub correct: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scry {
    #[serde(default)]
    pub name: String,
    pub bot: Option<Bot>,
    pub cards: Vec<Card>,
}

/// The whole table from one seat.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub code: String,
    pub phase: String,
    pub round: i32,
    pub active_socket_id: String,
    pub self_socket_id: String,
    pub players: Vec<Player>,
    pub hand: Vec<Card>,
    #[serde(default)]
    pub dice: Dice,
    #[serde(default)]
    pub claims: Vec<Claim>,
    pub deck_count: i32,
    pub phase_ends_at: Option<f64>,
    pub end_called_by: Option<String>,
    pub outcome: Option<Outcome>,
    pub scry: Option<Scry>,
    #[serde(default)]
    pub practice: bool,
    pub rules: Option<Raw>,
    #[serde(default)]
    pub log: Vec<LogEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    pub socket_id: String,
    #[serde(default)]
    pub name: String,
    pub bot: Option<Bot>,
    pub avatar_url: Option<String>,
    pub hand_count: i32,
    pub place: i32,
    #[serde(default)]
    pub called_end: bool,
    #[serde(default)]
    pub end_backfired: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadRow {
    pub socket_id: String,
    pub claims: f64,
    pub lies: f64,
    pub calls: f64,
    pub calls_correct: f64,
    pub lie_claim_ms: f64,
    pub truth_claim_ms: f64,
}

impl ReadRow {
    pub fn acc(&self) -> Acc {
        Acc {
            claims: self.claims,
            lies: self.lies,
            calls: self.calls,
            calls_correct: self.calls_correct,
            lie_claim_ms: self.lie_claim_ms,
            truth_claim_ms: self.truth_claim_ms,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Results {
    pub standings: Vec<Standing>,
    #[serde(default)]
    pub rounds: i32,
    #[serde(default)]
    pub abandoned: bool,
    #[serde(default)]
    pub practice: bool,
    #[serde(default)]
    pub table_read: Option<Vec<ReadRow>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chat {
    pub id: String,
    pub socket_id: String,
    pub name: String,
    pub text: String,
}

#[derive(Deserialize)]
pub struct Joined {
    pub code: String,
    #[serde(rename = "socketId")]
    pub socket_id: String,
}

#[derive(Deserialize)]
pub struct Countdown {
    pub seconds: i32,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Refusal {
    pub message: Option<String>,
}

/// What goes with an event the page sends.
#[derive(Serialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
pub enum Out {
    Nothing {},
    Code {
        code: String,
    },
    Settings {
        is_public: bool,
    },
    Ready {
        ready: bool,
    },
    Socket {
        socket_id: String,
    },
    Level {
        level: BotLevel,
    },
    Seat {
        seat_id: String,
    },
    Card {
        card_id: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        target_socket_id: Option<String>,
    },
    Total {
        total: i32,
    },
    Call {
        target_socket_id: String,
        verdict: &'static str,
    },
    Say {
        text: String,
    },
    Rules {
        rules: HouseRules,
    },
    Ticket {
        token: String,
    },
}
