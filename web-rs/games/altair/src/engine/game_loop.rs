//! `engine/game-loop.ts`: the world and the terrain. The loop itself is `ui`'s frame.

use kit::data::Text;

use super::tile_generator::TileGenerator;
use super::types::GameWorld;

pub const PLAYER_RADIUS: f64 = 12.0;
pub const MAX_DELTA: f64 = 1.0 / 15.0;
pub const FIXED_DT: f64 = 1.0 / 60.0;

/// `seed` seeds `world.rng`.
pub fn create_game_world(
    canvas_width: f64,
    canvas_height: f64,
    class_id: Text,
    double_time: bool,
    seed: u32,
) -> GameWorld {
    todo!()
}
pub fn create_tile_generator() -> TileGenerator {
    todo!()
}
