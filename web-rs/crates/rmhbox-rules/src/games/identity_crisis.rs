//! Identity Crisis's wire (`server/rmhbox/minigames/identity-crisis`) and the limits of what is typed. The draw, the
//! cleaning of text and the matching of a guess are the server's alone, as in TypeScript.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const ASSIGN_SECONDS: i64 = 6;
pub const VOTE_SECONDS: i64 = 15;
pub const RESULT_SECONDS: i64 = 4;
pub const FINAL_SECONDS: i64 = 30;
pub const REVEAL_SECONDS: i64 = 10;
pub const DEFAULT_ASK_SECONDS: i64 = 20;
pub const DEFAULT_QUESTIONS_PER_PLAYER: i64 = 3;
pub const MIN_QUESTION_LENGTH: usize = 3;
pub const MAX_QUESTION_LENGTH: usize = 200;
pub const MIN_GUESS_LENGTH: usize = 1;
pub const MAX_GUESS_LENGTH: usize = 100;

/// What may be known of an identity: never its id or aliases.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IdentityView {
    pub name: String,
    pub category: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Counts {
    pub yes: u32,
    pub no: u32,
    pub maybe: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Other {
    pub user_id: String,
    pub user_name: String,
    pub identity: IdentityView,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Revealed {
    pub user_id: String,
    pub user_name: String,
    pub identity: IdentityView,
    /// `early`, `final` or `missed`.
    pub outcome: String,
    pub points: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Question {
    pub turn_number: i64,
    pub asker_id: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PastQuestion {
    pub turn_number: i64,
    pub asker_id: String,
    pub asker_name: String,
    pub text: String,
    pub counts: Option<Counts>,
    /// `yes`, `no`, `maybe` or `split`.
    pub plurality: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Verdict {
    pub counts: Counts,
    pub plurality: String,
}

/// A guess as its guesser (no text) or a spectator (with whose and what) has it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GuessView {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    /// `early` or `final`.
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    pub correct: bool,
    pub points: i64,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct VoteTotals {
    pub received: u32,
    pub total: u32,
}

/// `GAME_STATE_SNAPSHOT`. A player's has no identity of their own and no `guesses`; while a pack loads there is only
/// `viewer`, and no phase.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Snapshot {
    pub viewer: String,
    pub phase: Option<String>,
    pub questions_per_player: i64,
    pub order: Vec<String>,
    pub cursor: i64,
    pub total_slots: i64,
    pub turn_number: i64,
    pub asker_id: Option<String>,
    pub asker_name: Option<String>,
    pub question: Option<Question>,
    pub votes_received: u32,
    pub total_voters: u32,
    pub result: Option<Verdict>,
    pub question_history: Vec<PastQuestion>,
    pub statuses: BTreeMap<String, String>,
    pub slots_left: BTreeMap<String, i64>,
    pub finalists: Vec<String>,
    pub final_guessed_ids: Vec<String>,
    pub scores: BTreeMap<String, i64>,
    pub time_remaining: i64,
    pub paused: bool,
    pub others: Vec<Other>,
    pub asker_identity: Option<IdentityView>,
    pub my_status: Option<String>,
    pub my_vote: Option<String>,
    pub my_final_guessed: bool,
    pub my_guesses: Vec<GuessView>,
    pub guesses: Option<Vec<GuessView>>,
    pub vote_totals: Option<VoteTotals>,
    pub reveal: Option<Vec<Revealed>>,
}

/// The fields of every `IC_*` action; each carries its own.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Action {
    pub order: Option<Vec<String>>,
    pub questions_per_player: Option<i64>,
    pub total_slots: Option<i64>,
    pub duration: Option<i64>,
    pub others: Option<Vec<Other>>,
    pub turn_number: Option<i64>,
    pub asker_id: Option<String>,
    pub asker_name: Option<String>,
    pub slots_left: Option<i64>,
    pub asker_identity: Option<IdentityView>,
    pub text: Option<String>,
    pub total_voters: Option<u32>,
    pub vote: Option<String>,
    pub received: Option<u32>,
    pub total: Option<u32>,
    pub counts: Option<Counts>,
    pub plurality: Option<String>,
    pub finalists: Option<Vec<String>>,
    pub players: Option<Vec<Revealed>>,
    pub scores: Option<BTreeMap<String, i64>>,
    /// `early` or `final`.
    pub kind: Option<String>,
    pub correct: Option<bool>,
    pub points: Option<i64>,
    pub new_total_score: Option<i64>,
    pub user_id: Option<String>,
    pub status: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub struct Text {
    pub text: String,
}

#[derive(Serialize, Deserialize)]
pub struct CastVote {
    pub vote: String,
}
