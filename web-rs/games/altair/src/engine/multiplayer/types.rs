//! `multiplayer/types.ts`.

use serde::{Deserialize, Serialize};

pub const POS_Q: f64 = 10.0;
pub const ENEMY_STRIDE: usize = 6;
pub const PROJECTILE_STRIDE: usize = 6;
pub const PICKUP_STRIDE: usize = 5;
pub const ENEMY_FLAG_BOSS: u32 = 1;
pub const ENEMY_FLAG_DEAD: u32 = 2;
pub const PLAYER_ALIVE: u8 = 0;
pub const PLAYER_DOWNED: u8 = 1;
pub const PLAYER_DEAD: u8 = 2;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStateSnapshot {
    pub player_id: String,
    pub x: f64,
    pub y: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub fx: f64,
    pub fy: f64,
    pub state: u8,
    pub down_timer: f64,
    pub revive: f64,
    pub invuln: bool,
    pub class_id: String,
    pub slot: f64,
    pub level: f64,
    pub kills: f64,
    pub coins: f64,
    pub level_up_pending: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotBossWarning {
    pub boss_id: String,
    pub timer: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameStateSnapshot {
    pub tick: f64,
    pub time: f64,
    #[serde(default)]
    pub shared_kills: f64,
    #[serde(default)]
    pub boss_active: bool,
    #[serde(default)]
    pub boss_warning: Option<SnapshotBossWarning>,
    pub players: Vec<PlayerStateSnapshot>,
    pub enemies: Vec<f64>,
    pub projectiles: Vec<f64>,
    pub pickups: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameEventType {
    PlayerDowned,
    PlayerRevived,
    PlayerDead,
    PlayerLevelUp,
    BossSpawn,
    BossKill,
    KillMilestone,
    Victory,
    Tpk,
    HostDisconnected,
    HostReconnected,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameEventData {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boss_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameEvent {
    #[serde(rename = "type")]
    pub kind: GameEventType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<GameEventData>,
    pub timestamp: f64,
}

// ---- Lobby ------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AltairLobbyState {
    #[default]
    Waiting,
    ClassSelect,
    Countdown,
    Playing,
    Results,
    Disbanded,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LobbyVisibility {
    Public,
    FriendsOnly,
    #[default]
    Private,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DropInWindow {
    #[serde(rename = "first_5min")]
    First5Min,
    #[default]
    #[serde(rename = "first_10min")]
    First10Min,
    #[serde(rename = "anytime")]
    Anytime,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AltairLobbySettings {
    /// 2, 3 or 4.
    pub max_players: f64,
    pub visibility: LobbyVisibility,
    pub double_time: bool,
    pub drop_in_allowed: bool,
    pub drop_in_window: DropInWindow,
}

/// `DEFAULT_LOBBY_SETTINGS`.
impl Default for AltairLobbySettings {
    fn default() -> Self {
        Self {
            max_players: 4.0,
            visibility: LobbyVisibility::Private,
            double_time: false,
            drop_in_allowed: true,
            drop_in_window: DropInWindow::First10Min,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AltairClientPlayer {
    pub user_id: String,
    pub user_name: String,
    pub avatar_url: Option<String>,
    pub is_connected: bool,
    pub is_host: bool,
    pub slot: f64,
    pub class_id: Option<String>,
    pub is_ready: bool,
    pub color: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: String,
    pub user_id: String,
    pub user_name: String,
    pub text: String,
    pub is_system: bool,
    pub timestamp: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AltairClientLobbyState {
    pub lobby_id: String,
    pub host_user_id: String,
    pub state: AltairLobbyState,
    pub settings: AltairLobbySettings,
    pub players: Vec<AltairClientPlayer>,
    pub chat: Vec<ChatMessage>,
    pub my_user_id: String,
    pub seq: f64,
    /// The run's random seed, chosen by the hub; sent to the host only, while playing.
    #[serde(default)]
    pub run_seed: Option<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicLobbyInfo {
    pub lobby_id: String,
    pub host_name: String,
    pub player_count: f64,
    pub max_players: f64,
    pub double_time: bool,
    pub drop_in_allowed: bool,
    pub state: AltairLobbyState,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct PlayerInputPacket {
    pub seq: f64,
    pub tick: f64,
    pub dx: f64,
    pub dy: f64,
    pub timestamp: f64,
}

// ---- Pings and quick chat ---------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PingType {
    General,
    Target,
    Boss,
    Help,
    Item,
    Danger,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PingData {
    pub player_id: String,
    #[serde(rename = "type")]
    pub kind: PingType,
    pub x: f64,
    pub y: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_id: Option<f64>,
    pub timestamp: f64,
}

pub const QUICK_CHAT_MESSAGES: [&str; 8] =
    ["Nice!", "Help!", "Spread out!", "Group up!", "Focus boss!", "I'll revive you!", "Watch out!", "GG!"];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickChatData {
    pub player_id: String,
    pub message: String,
    pub timestamp: f64,
}

// ---- Results ----------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultCoinBreakdown {
    pub enemy_drops: f64,
    pub boss_kills: f64,
    pub chest_drops: f64,
    pub survival_bonus: f64,
    pub kill_milestones: f64,
    pub completion_bonus: f64,
    pub first_clear_bonus: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerResultData {
    pub user_id: String,
    pub user_name: String,
    pub class_id: String,
    pub slot: f64,
    pub level: f64,
    pub kills: f64,
    pub coins_earned: f64,
    pub time_survived: f64,
    pub revives_given: f64,
    pub revives_received: f64,
    pub was_downed: bool,
    pub was_alive_at_end: bool,
    pub coin_breakdown: ResultCoinBreakdown,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameResultsData {
    pub lobby_id: String,
    pub victory: bool,
    pub shared_kills: f64,
    pub time_survived: f64,
    pub bosses_defeated: Vec<String>,
    pub double_time: bool,
    /// `host_left` when the run ended for a reason other than winning or losing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_reason: Option<String>,
    pub players: Vec<PlayerResultData>,
}

// ---- Errors -----------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AltairErrorCode {
    AuthRequired,
    AuthFailed,
    SessionExpired,
    DuplicateSession,
    LobbyNotFound,
    LobbyFull,
    LobbyInGame,
    NotHost,
    NotInLobby,
    AlreadyInLobby,
    InvalidPayload,
    InternalError,
    RateLimited,
    DropInClosed,
    NotReady,
    NeedMorePlayers,
    WrongState,
}

/// `details` is not read by any screen.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AltairError {
    pub code: AltairErrorCode,
    pub message: String,
}
