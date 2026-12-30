//! `engine/enemy-system.ts`. `_propHash` is an argument. The functions on one dead or hurt enemy are lent a copy of it
//! when they also take the world.

use super::enemy_navigation::NavState;
use super::spatial_hash::SpatialHash;
use super::tile_generator::DestructibleProp;
use super::types::{EnemyEntity, GameWorld, ProjectileEntity};

#[derive(Clone, Debug, Default)]
pub struct EnemySystemEvents {
    pub enemy_projectiles: Vec<ProjectileEntity>,
    /// The duration.
    pub weapons_disabled: Option<f64>,
    pub split_spawns: Vec<EnemyEntity>,
}

pub fn update_enemy_ai(
    world: &mut GameWorld,
    prop_hash: &SpatialHash<DestructibleProp>,
    nav: &mut NavState,
    delta: f64,
) -> EnemySystemEvents {
    todo!()
}
pub fn on_bone_golem_death(enemy: &EnemyEntity, world: &mut GameWorld, events: &mut EnemySystemEvents) {
    todo!()
}
pub fn on_shadow_damaged(enemy: &mut EnemyEntity) {
    todo!()
}
pub fn on_plague_bearer_death(enemy: &EnemyEntity, world: &mut GameWorld, events: &mut EnemySystemEvents) {
    todo!()
}
pub fn process_lich_damage(enemy: &mut EnemyEntity, damage: f64) -> f64 {
    todo!()
}
pub fn process_bone_golem_damage(enemy: &mut EnemyEntity, damage: f64) -> f64 {
    todo!()
}
