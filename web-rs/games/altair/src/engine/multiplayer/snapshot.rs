//! `multiplayer/snapshot.ts`.

use kit::data::Text;

use super::types::{GameStateSnapshot, PlayerStateSnapshot, SnapshotBossWarning};
use crate::engine::types::{BossWarning, EnemyEntity, PickupEntity, ProjectileEntity};

pub const INTEREST_RADIUS: f64 = 1100.0;
pub const MAX_SNAPSHOT_ENEMIES: usize = 300;
pub const MAX_SNAPSHOT_PROJECTILES: usize = 400;
pub const MAX_SNAPSHOT_PICKUPS: usize = 300;

/// `DEF_IDS`: the enemies, then the bosses.
pub fn def_ids() -> Vec<Text> {
    todo!()
}

pub struct SnapshotSource<'a> {
    pub tick: f64,
    pub time: f64,
    pub shared_kills: f64,
    pub boss_active: bool,
    pub boss_warning: Option<&'a BossWarning>,
    pub players: Vec<PlayerStateSnapshot>,
    pub enemies: &'a [EnemyEntity],
    pub projectiles: &'a [ProjectileEntity],
    pub pickups: &'a [PickupEntity],
}

#[derive(Clone, Debug)]
pub struct DecodedPlayer {
    pub player_id: String,
    pub x: f64,
    pub y: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub facing_x: f64,
    pub facing_y: f64,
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

#[derive(Clone, Copy, Debug)]
pub struct DecodedEnemy {
    pub id: u32,
    pub def_id: Text,
    pub x: f64,
    pub y: f64,
    pub hp_frac: f64,
    pub is_boss: bool,
    pub is_dead: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct DecodedProjectile {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub radius: f64,
    pub is_enemy: bool,
    pub color: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct DecodedPickup {
    pub id: u32,
    pub kind: crate::engine::types::PickupType,
    pub x: f64,
    pub y: f64,
    pub value: f64,
}

#[derive(Clone, Debug)]
pub struct DecodedSnapshot {
    pub tick: f64,
    pub time: f64,
    pub shared_kills: f64,
    pub boss_active: bool,
    pub boss_warning: Option<SnapshotBossWarning>,
    pub players: Vec<DecodedPlayer>,
    pub enemies: Vec<DecodedEnemy>,
    pub projectiles: Vec<DecodedProjectile>,
    pub pickups: Vec<DecodedPickup>,
}

pub fn quantise(v: f64) -> f64 {
    todo!()
}
/// `near` is (x, y) of the players.
pub fn encode_snapshot(src: &SnapshotSource<'_>, near: &[(f64, f64)]) -> GameStateSnapshot {
    todo!()
}
/// Takes what `kit::json::read` made of the hub's message; None where the TypeScript refuses it. Where the TypeScript
/// tests the shape (`unknown`), that reading has done part of it.
pub fn decode_snapshot(raw: &GameStateSnapshot) -> Option<DecodedSnapshot> {
    todo!()
}
