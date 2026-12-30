//! `engine/multiplayer/player-helpers.ts`. Players are lent as `world.players`, so an enemy of the same world may be
//! changed beside them.

use crate::engine::rng::Rng;
use crate::engine::types::{EnemyEntity, MultiplayerPlayerEntity};

pub fn get_alive_players(players: &[MultiplayerPlayerEntity]) -> Vec<&MultiplayerPlayerEntity> {
    todo!()
}
pub fn get_nearest_player(players: &[MultiplayerPlayerEntity], x: f64, y: f64) -> Option<&MultiplayerPlayerEntity> {
    todo!()
}
pub fn get_highest_threat_player(players: &[MultiplayerPlayerEntity]) -> Option<&MultiplayerPlayerEntity> {
    todo!()
}
pub fn get_lowest_dps_player(players: &[MultiplayerPlayerEntity]) -> Option<&MultiplayerPlayerEntity> {
    todo!()
}
pub fn get_most_stationary_player(players: &[MultiplayerPlayerEntity]) -> Option<&MultiplayerPlayerEntity> {
    todo!()
}
/// (dx, dy, dist)
pub fn dist_to_nearest_player(enemy: &EnemyEntity, players: &[MultiplayerPlayerEntity]) -> (f64, f64, f64) {
    todo!()
}
pub fn move_toward_nearest_player(
    enemy: &mut EnemyEntity,
    players: &[MultiplayerPlayerEntity],
    delta: f64,
    speed: f64,
) {
    todo!()
}
pub fn maintain_range_from_nearest_player(
    enemy: &mut EnemyEntity,
    players: &[MultiplayerPlayerEntity],
    delta: f64,
    preferred_range: f64,
    speed: f64,
) {
    todo!()
}
pub fn get_spawn_position_around_player(rng: &mut Rng, player: &MultiplayerPlayerEntity) -> (f64, f64) {
    todo!()
}
pub fn get_equidistant_position(players: &[MultiplayerPlayerEntity]) -> (f64, f64) {
    todo!()
}
