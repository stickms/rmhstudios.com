//! What the site's API and the race hub say (`lib/rmhtype/*.contract.ts`, `types.ts`), and what they are sent.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RoomSettings {
    pub difficulty: String,
    pub passage_length: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Player {
    pub user_id: String,
    pub user_name: String,
    pub is_host: bool,
    pub is_ready: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Progress {
    pub user_id: String,
    pub user_name: String,
    pub chars_typed: f64,
    pub total_chars: f64,
    pub wpm: f64,
    pub finished: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Rank {
    pub user_id: String,
    pub user_name: String,
    pub wpm: f64,
    pub accuracy: f64,
    pub score: f64,
    pub rank: f64,
    pub did_not_finish: bool,
    pub reason: Option<String>,
    pub total_score: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RoundResults {
    pub round: f64,
    pub rankings: Vec<Rank>,
    pub is_last_round: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct FinalResults {
    pub rankings: Vec<Rank>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Banned {
    pub user_id: String,
    pub user_name: String,
    pub banned_at: f64,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Chat {
    pub id: String,
    pub user_id: String,
    pub user_name: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Room {
    pub room_code: String,
    pub host_user_id: String,
    pub is_public: bool,
    pub status: String,
    pub settings: RoomSettings,
    pub players: Vec<Player>,
    pub banned_users: Vec<Banned>,
    pub chat: Vec<Chat>,
    pub my_user_id: String,
    pub current_round: f64,
    pub total_rounds: f64,
    pub passage: Option<String>,
    pub progress: Vec<Progress>,
    pub round_results: Option<RoundResults>,
    pub final_results: Option<FinalResults>,
    pub countdown_seconds: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PublicRoom {
    pub room_id: String,
    pub host_user_name: String,
    pub player_count: f64,
    pub max_players: f64,
    pub difficulty: String,
    pub passage_length: String,
    pub rounds: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Rooms {
    pub rooms: Vec<PublicRoom>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Peer {
    pub user_name: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Waiting {
    pub peers: Vec<Peer>,
    pub kick_at: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Countdown {
    pub seconds: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Generating {
    pub topic: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PassageSet {
    pub text: String,
    pub round: f64,
    pub total_rounds: f64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Finished {
    pub user_id: String,
    pub wpm: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Ghost {
    pub passage_id: String,
    pub wpm: f64,
    pub time_ms: f64,
    pub samples: Vec<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct GhostAnswer {
    pub ghost: Option<Ghost>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SoloChallenge {
    pub id: String,
    pub challenger_name: String,
    pub ghost: Ghost,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Started {
    pub passage: String,
    pub passage_id: String,
    pub challenge: Option<SoloChallenge>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChallengeResult {
    pub outcome: String,
    pub finished: bool,
    pub challenger_wpm: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SoloResult {
    pub wpm: f64,
    pub accuracy: f64,
    pub time_ms: f64,
    pub timed_out: bool,
    pub reason: Option<String>,
    pub score_posted: Option<bool>,
    pub practice: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct HubError {
    pub message: Option<String>,
    pub code: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Leader {
    pub rank: f64,
    pub user_id: String,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub best_wpm: f64,
    pub best_wpm_accuracy: f64,
    pub leaderboard_score: f64,
    pub total_games_played: f64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Leaderboard {
    pub leaderboard: Vec<Leader>,
    pub difficulty: Option<String>,
}

// What is sent to the hub.

#[derive(Serialize)]
pub struct Empty {}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Code<'a> {
    pub room_code: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoloStart<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub challenge_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passage_length: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub topic: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<&'a str>,
}

/// `RunFinishPayload`.
#[derive(Serialize)]
pub struct Finish {
    pub position: f64,
    pub errors: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub samples: Option<Vec<f64>>,
}

#[derive(Serialize)]
pub struct Fetch<'a> {
    pub limit: u32,
    pub difficulty: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSettings<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passage_length: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rounds: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_public: Option<bool>,
}

#[derive(Serialize)]
pub struct WithSettings<'a> {
    pub settings: NewSettings<'a>,
}

#[derive(Serialize)]
pub struct Say<'a> {
    #[serde(rename = "roomCode")]
    pub room_code: &'a str,
    pub message: &'a str,
}

#[derive(Serialize)]
pub struct Target<'a> {
    #[serde(rename = "targetUserId")]
    pub target_user_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'a str>,
}
