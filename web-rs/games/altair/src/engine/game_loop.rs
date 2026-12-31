//! `engine/game-loop.ts`: the world and the terrain. The loop itself is `ui`'s frame.

use kit::data::Text;

use super::camera::create_camera;
use super::data;
use super::input::create_input_state;
use super::rng::Rng;
use super::tile_generator::TileGenerator;
use super::types::{GameWorld, PlayerEntity, WeaponState};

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
    let class = data::class(&class_id).unwrap_or(&data::CLASSES.0[0]);
    let max_hp = class.base_stats.get("maxHp").copied().filter(|hp| *hp != 0.0).unwrap_or(100.0);
    let mut world = GameWorld {
        class_id,
        player: PlayerEntity {
            id: 1,
            radius: PLAYER_RADIUS,
            facing_x: 1.0,
            hp: max_hp,
            max_hp,
            ..PlayerEntity::default()
        },
        camera: create_camera(canvas_width, canvas_height),
        input_state: create_input_state(),
        weapons: vec![WeaponState { weapon_id: class.starting_weapon_id, level: 1.0, ..WeaponState::default() }],
        time_scale: if double_time { 2.0 } else { 1.0 },
        next_id: 100,
        rng: Rng::new(seed),
        ..GameWorld::default()
    };
    world.camera.x = world.player.x;
    world.camera.y = world.player.y;
    world
}

pub fn create_tile_generator() -> TileGenerator {
    TileGenerator::new()
}
