//! The multiplayer protocol (`net/events.ts`): the event names and what each carries. The server's rules of the modes
//! (`net/modes.ts`) are its own; only their words are here.

use serde::{Deserialize, Serialize};

use crate::engine::constants::LOBBY_CODE_LENGTH;
use crate::engine::types::Modifiers;

/// The hub's path, for `cx.join`.
pub const SOCKET_PATH: &str = "/socket/";

/// Client to server.
pub mod c2s {
    pub const CREATE: &str = "slice:create";
    pub const JOIN: &str = "slice:join";
    pub const QUICKPLAY: &str = "slice:quickplay";
    pub const BROWSE: &str = "slice:browse";
    pub const SPECTATE: &str = "slice:spectate";
    pub const LEAVE: &str = "slice:leave";
    pub const READY: &str = "slice:ready";
    pub const SONG: &str = "slice:song";
    pub const TEAM: &str = "slice:team";
    pub const BALANCE: &str = "slice:balance";
    pub const NOMINATE: &str = "slice:nominate";
    pub const VOTE: &str = "slice:vote";
    pub const SETTINGS: &str = "slice:settings";
    pub const MODS: &str = "slice:mods";
    pub const START: &str = "slice:start";
    pub const LOADED: &str = "slice:loaded";
    pub const SCORE: &str = "slice:score";
    pub const FINISH: &str = "slice:finish";
    pub const REMATCH: &str = "slice:rematch";
    pub const ATTACK: &str = "slice:attack";
    pub const QUEUE: &str = "slice:queue";
    pub const UNQUEUE: &str = "slice:unqueue";
    pub const REJOIN: &str = "slice:rejoin";
    pub const CHAT: &str = "slice:chat";
    pub const KICK: &str = "slice:kick";
}

/// Server to client.
pub mod s2c {
    pub const LOBBY: &str = "slice:lobby";
    pub const JOINED: &str = "slice:joined";
    pub const ERROR: &str = "slice:error";
    pub const BROWSE_RESULT: &str = "slice:browseResult";
    pub const LOADING: &str = "slice:loading";
    pub const COUNTDOWN: &str = "slice:countdown";
    pub const START: &str = "slice:start";
    pub const SCORES: &str = "slice:scores";
    pub const RESULTS: &str = "slice:results";
    pub const KICKED: &str = "slice:kicked";
    pub const CHAT: &str = "slice:chat";
    pub const PAUSE: &str = "slice:pause";
    pub const RESUME: &str = "slice:resume";
    pub const ATTACKED: &str = "slice:attacked";
    pub const CHARGES: &str = "slice:charges";
    pub const ELIMINATED: &str = "slice:eliminated";
}

/* ─── Words ──────────────────────────────────────────────────────────────── */

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LobbyState {
    #[default]
    Waiting,
    Loading,
    Countdown,
    Playing,
    Results,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TeamId {
    A,
    B,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LobbyMode {
    #[default]
    Standard,
    Coop,
    Elimination,
    Attack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CoopSplit {
    Lane,
    Section,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AttackKind {
    LaneCover,
    Blackout,
    Shake,
}

/* ─── What the server sends ──────────────────────────────────────────────── */

/// A Discord guest, for one session.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuestIdentity {
    pub name: String,
    pub avatar_url: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LobbyPlayer {
    pub socket_id: String,
    /// None for a guest seat.
    pub user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guest: Option<GuestIdentity>,
    pub name: String,
    pub avatar_url: Option<String>,
    pub ready: bool,
    pub is_host: bool,
    pub disconnected: bool,
    pub spectating: bool,
    pub team: Option<TeamId>,
    pub modifiers: Modifiers,
    pub score_multiplier: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LobbySong {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub cover_url: Option<String>,
    pub duration: f64,
    pub bpm: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VoteNomination {
    pub song: LobbySong,
    pub nominated_by: String,
    /// Socket ids.
    pub voters: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VoteState {
    /// Server ms.
    pub closes_at: f64,
    pub nominations: Vec<VoteNomination>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LobbySnapshot {
    pub code: String,
    pub host_socket_id: String,
    pub is_public: bool,
    pub state: LobbyState,
    pub players: Vec<LobbyPlayer>,
    pub max_players: u32,
    pub song: Option<LobbySong>,
    pub queue: Vec<LobbySong>,
    /// An index into `players`.
    pub picker_seat: u32,
    pub mode: LobbyMode,
    pub teams_enabled: bool,
    pub voting_enabled: bool,
    pub vote: Option<VoteState>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PublicLobbyInfo {
    pub code: String,
    pub host_name: String,
    pub player_count: u32,
    pub max_players: u32,
    pub song_title: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LoadingSeat {
    pub socket_id: String,
    pub name: String,
    pub loaded: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LoadingStatus {
    pub players: Vec<LoadingSeat>,
    pub deadline: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CountdownPayload {
    pub seconds: f64,
    pub starts_at: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RosterSeat {
    pub socket_id: String,
    pub user_id: Option<String>,
    pub name: String,
    pub avatar_url: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MatchStartPayload {
    pub song: LobbySong,
    pub started_at: f64,
    pub roster: Vec<RosterSeat>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LiveScore {
    pub socket_id: String,
    pub score: f64,
    pub combo: f64,
    pub max_combo: f64,
    /// 0 to 1.
    pub accuracy: f64,
    pub health: f64,
    pub done: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FinalStanding {
    pub socket_id: String,
    pub user_id: Option<String>,
    pub name: String,
    pub avatar_url: Option<String>,
    pub score: f64,
    pub max_combo: f64,
    pub accuracy: f64,
    pub modifiers: Modifiers,
    pub score_multiplier: f64,
    /// From 1; ties share.
    pub place: u32,
    pub finished: bool,
    pub team: Option<TeamId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TeamTotal {
    pub team: TeamId,
    pub score: f64,
    pub accuracy: f64,
    pub players: u32,
    pub place: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MatchResults {
    pub standings: Vec<FinalStanding>,
    pub song: Option<LobbySong>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub teams: Option<Vec<TeamTotal>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PausedPeer {
    pub user_id: Option<String>,
    pub user_name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PausePayload {
    pub peers: Vec<PausedPeer>,
    /// Server ms when the room stops waiting.
    pub kick_at: f64,
    pub pauses_left: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ResumePayload {
    pub resume_at: f64,
    pub countdown_seconds: f64,
    pub dropped_names: Vec<String>,
}

/// Also what a `slice:chat` carries to the client.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChatMessage {
    pub id: String,
    pub socket_id: String,
    pub name: String,
    pub text: String,
    pub at: f64,
}

/// `code` is one of: not_found, full, in_progress, not_host, no_song, too_few_players, auth_required, rate_limited,
/// lobby_limit, song_unavailable, code_taken, invalid_code, vote_closed, teams_disabled, not_allowed, song_not_found.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LobbyError {
    pub code: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Joined {
    pub code: String,
    pub socket_id: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kicked {
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attacked {
    /// What was delivered, which may differ from what was thrown.
    pub kind: AttackKind,
    pub from: String,
    pub until_ms: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Charges {
    pub charges: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Eliminated {
    pub socket_id: String,
    pub name: String,
    pub rank: u32,
}

/* ─── What the client sends ──────────────────────────────────────────────── */

/// For the events whose payload says nothing: quickplay, browse, leave, balance, start, loaded, rematch.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Empty {}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Create {
    pub is_public: bool,
    /// A preferred code, in capitals.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

/// join, spectate, rejoin.
#[derive(Clone, Debug, Serialize)]
pub struct Code<'a> {
    pub code: &'a str,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Ready {
    pub ready: bool,
}

/// song, nominate, vote, queue, unqueue.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongId<'a> {
    pub song_id: &'a str,
}

/// None is "neither side", and is written as null.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Team {
    pub team: Option<TeamId>,
}

/// What is left out stays as it is.
#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_public: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub teams: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voting: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<LobbyMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coop_split: Option<CoopSplit>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Mods {
    pub modifiers: Modifiers,
}

/// score and finish.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreReport {
    pub score: f64,
    pub combo: f64,
    pub max_combo: f64,
    pub accuracy: f64,
    pub health: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Chat<'a> {
    pub text: &'a str,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kick<'a> {
    pub socket_id: &'a str,
}

#[derive(Clone, Debug, Serialize)]
pub struct Attack<'a> {
    pub target: &'a str,
    pub kind: AttackKind,
}

/* ─── Codes ──────────────────────────────────────────────────────────────── */

/// The shape of a code the server makes. Whether it names a lobby only the server can say.
pub fn is_lobby_code(code: &str) -> bool {
    code.len() == LOBBY_CODE_LENGTH && code.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// What was typed or linked, as a code, or None (`normalizeLobbyCode` of `net/client.ts`).
pub fn normalize_lobby_code(code: &str) -> Option<String> {
    let normalized = code.trim().to_uppercase();
    is_lobby_code(&normalized).then_some(normalized)
}
