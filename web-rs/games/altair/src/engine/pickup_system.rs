//! `engine/pickup-system.ts`. `mergeTimer` is `SimRuntime::pickup_merge_timer`.

use super::store::PlayerStats;
use super::types::{EnemyEntity, GameWorld, PickupType};

#[derive(Clone, Copy, Debug, Default)]
pub struct PickupEvents {
    pub xp_gained: f64,
    pub coins_gained: f64,
    pub healed: f64,
    pub magnet_activated: bool,
    pub vacuum_activated: bool,
    pub rosary_activated: bool,
    pub chest_opened: bool,
    pub clock_activated: bool,
    pub shield_orb_collected: bool,
    pub bomb_activated: bool,
}

pub fn spawn_enemy_drops(world: &mut GameWorld, enemy: &EnemyEntity, luck: f64) {
    todo!()
}
pub fn spawn_prop_drops(world: &mut GameWorld, x: f64, y: f64) {
    todo!()
}
pub fn spawn_boss_drops(world: &mut GameWorld, x: f64, y: f64, coin_min: f64, coin_max: f64) {
    todo!()
}
pub fn spawn_pickup(world: &mut GameWorld, x: f64, y: f64, kind: PickupType, value: f64) {
    todo!()
}
pub fn update_pickups(world: &mut GameWorld, merge_timer: &mut f64, stats: PlayerStats, delta: f64) -> PickupEvents {
    todo!()
}
