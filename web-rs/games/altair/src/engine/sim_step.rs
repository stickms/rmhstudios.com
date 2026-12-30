//! `engine/sim-step.ts`: the fixed step, in its phases.

use super::sim_runtime::{GameLoopCallbacks, SimRuntime};
use super::store::PlayerStats;
use super::tile_generator::TileGenerator;
use super::types::GameWorld;

pub fn recompute_stats(world: &GameWorld, rt: &SimRuntime) -> PlayerStats {
    todo!()
}
pub fn refresh_inventory_stats(world: &mut GameWorld, rt: &mut SimRuntime) {
    todo!()
}
pub fn step_world_prep(world: &mut GameWorld, rt: &mut SimRuntime, tile_gen: &mut TileGenerator, scaled_dt: f64) {
    todo!()
}
pub fn step_player_actions(world: &mut GameWorld, rt: &mut SimRuntime, stats: PlayerStats, scaled_dt: f64) {
    todo!()
}
pub fn step_enemies_and_boss(
    world: &mut GameWorld,
    rt: &mut SimRuntime,
    callbacks: &mut dyn GameLoopCallbacks,
    scaled_dt: f64,
) {
    todo!()
}
pub fn step_collisions(
    world: &mut GameWorld,
    rt: &mut SimRuntime,
    stats: PlayerStats,
    callbacks: &mut dyn GameLoopCallbacks,
    tile_gen: &mut TileGenerator,
    scaled_dt: f64,
) -> f64 {
    todo!()
}
pub fn step_player_post(
    world: &mut GameWorld,
    rt: &mut SimRuntime,
    stats: PlayerStats,
    callbacks: &mut dyn GameLoopCallbacks,
    scaled_dt: f64,
    damage_dealt: f64,
) {
    todo!()
}
/// `wave_delta` is `scaled_dt` in single-player.
pub fn step_world_post(
    world: &mut GameWorld,
    rt: &mut SimRuntime,
    callbacks: &mut dyn GameLoopCallbacks,
    scaled_dt: f64,
    animate_player: bool,
    wave_delta: f64,
) {
    todo!()
}
pub fn step_simulation(
    world: &mut GameWorld,
    rt: &mut SimRuntime,
    tile_gen: &mut TileGenerator,
    callbacks: &mut dyn GameLoopCallbacks,
    fixed_dt: f64,
) {
    todo!()
}
pub fn drain_tile_pickups(world: &mut GameWorld, tile_gen: &mut TileGenerator) {
    todo!()
}
