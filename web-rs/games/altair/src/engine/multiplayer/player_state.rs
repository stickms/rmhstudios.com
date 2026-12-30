//! `engine/multiplayer/player-state.ts`. The player's entity is `world.players[i].base`; `swap_in` and `swap_out`
//! are given it and `mem::swap` it with `world.player`, and everything else with the world's and the runtime's slots.

use kit::data::Text;

use crate::engine::catalyst_system::CatalystRuntimeState;
use crate::engine::player_system::ClassAbilityState;
use crate::engine::sim_runtime::SimRuntime;
use crate::engine::store::PlayerStats;
use crate::engine::types::{CatalystState, GameWorld, InputState, PassiveState, PlayerEntity, WeaponState};

#[derive(Clone, Debug)]
pub struct PlayerSim {
    pub class_id: Text,
    pub weapons: Vec<WeaponState>,
    pub passives: Vec<PassiveState>,
    pub catalysts: Vec<CatalystState>,
    pub input_state: InputState,
    pub ability_state: ClassAbilityState,
    pub catalyst_states: Vec<CatalystRuntimeState>,
    pub effective_stats: Option<PlayerStats>,
    pub last_stats_weapon_count: usize,
    pub last_stats_passive_count: usize,
    pub last_stats_catalyst_count: usize,
    pub position_history_accum: f64,
}

pub fn create_player_sim(class_id: Text, weapons: Vec<WeaponState>, input_state: InputState) -> PlayerSim {
    todo!()
}
pub fn swap_in(world: &mut GameWorld, rt: &mut SimRuntime, entity: &mut PlayerEntity, ps: &mut PlayerSim) {
    todo!()
}
pub fn swap_out(world: &mut GameWorld, rt: &mut SimRuntime, entity: &mut PlayerEntity, ps: &mut PlayerSim) {
    todo!()
}
