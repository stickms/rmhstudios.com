//! `multiplayer/types.ts`. The lobby's types serve the screens; add what is missing there.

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
    pub shared_kills: f64,
    pub boss_active: bool,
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
