//! `engine/weapon-system.ts`. The `WeakMap` of swing counts is `WeaponState::swing_count`.

use super::store::PlayerStats;
use super::types::{EnemyEntity, GameWorld, MeleeHitbox};

pub fn get_whip_lifesteal(weapon_id: &str) -> f64 {
    todo!()
}
pub fn spawn_inferno_embers(world: &mut GameWorld, x: f64, y: f64, stats: PlayerStats, level: f64) {
    todo!()
}
pub fn fire_weapons(world: &mut GameWorld, stats: PlayerStats, delta: f64) {
    todo!()
}
pub fn update_boomerangs(world: &mut GameWorld, delta: f64) {
    todo!()
}
pub fn apply_eternity_loop_freeze(enemy: &mut EnemyEntity, weapon_id: &str) {
    todo!()
}
pub fn apply_plague_bomb_poison(enemy: &mut EnemyEntity, weapon_id: &str, damage: f64) {
    todo!()
}
pub fn get_windup_speed_multiplier(world: &GameWorld) -> f64 {
    todo!()
}
pub fn get_block_dr(world: &GameWorld) -> f64 {
    todo!()
}
/// `hitbox` is a copy.
pub fn activate_block(world: &mut GameWorld, hitbox: &MeleeHitbox) {
    todo!()
}
