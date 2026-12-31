//! `engine/multiplayer/player-state.ts`. The player's entity is `world.players[i].base`; `swap_in` and `swap_out`
//! are given it and `mem::swap` it with `world.player`, and the lists with the world's and the runtime's slots. What is
//! a value in the TypeScript (stats, counts) is copied, so that `ps` keeps reading the old one until `swap_out`.

use std::mem::swap;

use kit::data::Text;

use crate::engine::catalyst_system::{CatalystRuntimeState, create_catalyst_runtime_states};
use crate::engine::player_system::{ClassAbilityState, create_class_ability_state};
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
    /// player-system's position-history accumulator, per player.
    pub position_history_accum: f64,
}

pub fn create_player_sim(class_id: Text, weapons: Vec<WeaponState>, input_state: InputState) -> PlayerSim {
    PlayerSim {
        class_id,
        weapons,
        passives: Vec::new(),
        catalysts: Vec::new(),
        input_state,
        ability_state: create_class_ability_state(),
        catalyst_states: create_catalyst_runtime_states(&[]),
        effective_stats: None,
        last_stats_weapon_count: 0,
        last_stats_passive_count: 0,
        last_stats_catalyst_count: 0,
        position_history_accum: 0.0,
    }
}

/// The lists change places; a second call puts them back.
fn exchange(world: &mut GameWorld, rt: &mut SimRuntime, entity: &mut PlayerEntity, ps: &mut PlayerSim) {
    swap(&mut world.player, entity);
    swap(&mut world.weapons, &mut ps.weapons);
    swap(&mut world.passives, &mut ps.passives);
    swap(&mut world.catalysts, &mut ps.catalysts);
    swap(&mut world.input_state, &mut ps.input_state);
    swap(&mut rt.ability_state, &mut ps.ability_state);
    swap(&mut rt.catalyst_states, &mut ps.catalyst_states);
}

/// Point the world's and the runtime's single-player slots at `ps`.
pub fn swap_in(world: &mut GameWorld, rt: &mut SimRuntime, entity: &mut PlayerEntity, ps: &mut PlayerSim) {
    exchange(world, rt, entity, ps);
    world.class_id = ps.class_id;
    rt.effective_stats = ps.effective_stats;
    rt.last_stats_weapon_count = ps.last_stats_weapon_count;
    rt.last_stats_passive_count = ps.last_stats_passive_count;
    rt.last_stats_catalyst_count = ps.last_stats_catalyst_count;
    rt.position_history_accum = ps.position_history_accum;
}

/// Give `ps` and `entity` back what `swap_in` took, with what the systems made of it.
pub fn swap_out(world: &mut GameWorld, rt: &mut SimRuntime, entity: &mut PlayerEntity, ps: &mut PlayerSim) {
    exchange(world, rt, entity, ps);
    ps.effective_stats = rt.effective_stats;
    ps.last_stats_weapon_count = rt.last_stats_weapon_count;
    ps.last_stats_passive_count = rt.last_stats_passive_count;
    ps.last_stats_catalyst_count = rt.last_stats_catalyst_count;
    ps.position_history_accum = rt.position_history_accum;
}
