//! `engine/collisions.ts`.

use super::catalyst_system::CatalystRuntimeState;
use super::player_system::ClassAbilityState;
use super::sim_runtime::GameLoopCallbacks;
use super::spatial_hash::SpatialHash;
use super::store::PlayerStats;
use super::tile_generator::{DestructibleProp, TileGenerator};
use super::types::{EnemyEntity, GameWorld};

#[derive(Clone, Debug, Default)]
pub struct CollisionOptions {
    pub owner_id: Option<String>,
    /// The TypeScript's default when absent: look before writing `unwrap_or`.
    pub advance_shared: Option<bool>,
    pub step_id: Option<f64>,
    pub skip_deaths: bool,
}

/// (push_x, push_y)
pub fn circle_vs_prop_aabb(cx: f64, cy: f64, cr: f64, prop: &DestructibleProp) -> Option<(f64, f64)> {
    todo!()
}
/// Returns the damage dealt.
pub fn handle_collisions(
    world: &mut GameWorld,
    stats: PlayerStats,
    delta: f64,
    ability_state: &mut ClassAbilityState,
    callbacks: &mut dyn GameLoopCallbacks,
    tile_gen: &mut TileGenerator,
    prop_hash: &SpatialHash<DestructibleProp>,
    damageable_prop_hash: &SpatialHash<DestructibleProp>,
    catalyst_states: &mut [CatalystRuntimeState],
    opts: &CollisionOptions,
) -> f64 {
    todo!()
}
pub fn process_enemy_deaths(
    world: &mut GameWorld,
    stats: PlayerStats,
    ability_state: &mut ClassAbilityState,
    callbacks: &mut dyn GameLoopCallbacks,
    catalyst_states: &mut [CatalystRuntimeState],
    filter: Option<&dyn Fn(&EnemyEntity) -> bool>,
) {
    todo!()
}
pub fn tick_corpses(world: &mut GameWorld, delta: f64) {
    todo!()
}
