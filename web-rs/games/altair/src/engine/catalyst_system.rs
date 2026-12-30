//! `engine/catalyst-system.ts`.

use kit::data::Text;

use super::store::PlayerStats;
use super::types::{CatalystState, GameWorld, ProjectileEntity, Rec};

#[derive(Clone, Debug, Default)]
pub struct CatalystRuntimeState {
    pub catalyst_id: Text,
    pub level: f64,
    pub timer: f64,
    pub accumulator: f64,
    pub charges: f64,
    pub cooldown_timer: f64,
    pub active: bool,
    pub extra_state: Rec,
}

#[derive(Clone, Copy, Debug)]
pub struct HitContext {
    pub enemy_id: u32,
    pub damage: f64,
    pub weapon_id: Text,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct KillContext {
    pub enemy_id: u32,
    pub x: f64,
    pub y: f64,
    pub was_poisoned: bool,
    pub enemy_tier: f64,
}

pub fn create_catalyst_runtime_states(catalysts: &[CatalystState]) -> Vec<CatalystRuntimeState> {
    todo!()
}
pub fn update_catalysts(world: &mut GameWorld, stats: PlayerStats, states: &mut [CatalystRuntimeState], delta: f64) {
    todo!()
}
pub fn on_catalyst_hit(
    states: &mut [CatalystRuntimeState],
    world: &mut GameWorld,
    stats: PlayerStats,
    context: HitContext,
) {
    todo!()
}
pub fn on_catalyst_kill(
    states: &mut [CatalystRuntimeState],
    world: &mut GameWorld,
    stats: PlayerStats,
    context: KillContext,
) {
    todo!()
}
pub fn on_catalyst_damage_taken(
    states: &mut [CatalystRuntimeState],
    world: &mut GameWorld,
    stats: PlayerStats,
    damage: f64,
) {
    todo!()
}
pub fn on_catalyst_attack(
    states: &mut [CatalystRuntimeState],
    world: &mut GameWorld,
    stats: PlayerStats,
    weapon_id: Text,
) {
    todo!()
}
/// `expired` is a copy, not an element of `world.projectiles`.
pub fn on_catalyst_projectile_miss(
    states: &mut [CatalystRuntimeState],
    world: &mut GameWorld,
    stats: PlayerStats,
    expired: &ProjectileEntity,
) -> Option<ProjectileEntity> {
    todo!()
}
