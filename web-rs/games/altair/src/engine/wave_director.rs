//! `engine/wave-director.ts`.

use kit::data::Text;

use super::types::{EnemyEntity, GameWorld};

#[derive(Clone, Debug, Default)]
pub struct WaveDirectorState {
    pub budget_accumulator: f64,
    pub last_spawn_time: f64,
    /// A `Set`.
    pub boss_spawned: Vec<Text>,
    pub surge_timer: f64,
    pub next_surge_index: usize,
}

#[derive(Clone, Debug, Default)]
pub struct WaveDirectorEvents {
    pub boss_spawn: Option<Text>,
    pub calm_before_storm: bool,
    pub victory: bool,
    pub spawned: Vec<Text>,
}

pub fn create_wave_director_state() -> WaveDirectorState {
    todo!()
}
pub fn update_wave_director(world: &mut GameWorld, state: &mut WaveDirectorState, delta: f64) -> WaveDirectorEvents {
    todo!()
}
/// Pushes onto `world.enemies`; returns a copy of what was pushed. `hp_multiplier` defaults to 1.
pub fn spawn_enemy_at(world: &mut GameWorld, def_id: &str, x: f64, y: f64, hp_multiplier: f64) -> Option<EnemyEntity> {
    todo!()
}
