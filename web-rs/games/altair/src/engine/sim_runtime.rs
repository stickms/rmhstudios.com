//! `engine/sim-runtime.ts`: what a run keeps beside the world, the TypeScript's module-level state included.

use kit::data::Text;

use super::boss_system::BossState;
use super::catalyst_system::{CatalystRuntimeState, create_catalyst_runtime_states};
use super::enemy_navigation::NavState;
use super::player_system::{ClassAbilityState, create_class_ability_state};
use super::spatial_hash::SpatialHash;
use super::store::PlayerStats;
use super::tile_generator::DestructibleProp;
use super::types::{GameWorld, Rec};
use super::wave_director::{WaveDirectorState, create_wave_director_state};

/// `GameLoopCallbacks`. Called in the middle of a step, as in the TypeScript: each is lent the world and may change it
/// (a revive removes projectiles), so a caller holds no borrow of the world across a call, and reads again after it.
/// The implementor owns the run store and the UI hooks, not the world or the runtime.
pub trait GameLoopCallbacks {
    fn on_player_damage(&mut self, world: &mut GameWorld, amount: f64, source_def_id: Option<Text>);
    fn on_player_heal(&mut self, world: &mut GameWorld, amount: f64);
    fn on_xp_gain(&mut self, world: &mut GameWorld, amount: f64);
    fn on_coin_gain(&mut self, world: &mut GameWorld, amount: f64);
    fn on_kill(&mut self, world: &mut GameWorld, def_id: Text);
    fn on_enemy_spawns(&mut self, world: &mut GameWorld, def_ids: &[Text]);
    fn on_level_up(&mut self, world: &mut GameWorld);
    fn on_boss_spawn(&mut self, world: &mut GameWorld, boss_id: Text);
    fn on_boss_kill(&mut self, world: &mut GameWorld, boss_id: Text);
    fn on_victory(&mut self, world: &mut GameWorld);
    fn on_weapon_disable(&mut self, world: &mut GameWorld, duration: f64);
}

pub const MAX_PARTICLES: usize = 300;
pub const MAX_PROJECTILES: usize = 500;
/// Seconds a grayed-out corpse is shown.
pub const CORPSE_DURATION: f64 = 1.5;

#[derive(Clone, Debug)]
pub struct SimRuntime {
    // ---- player-slot state (swapped per player in multiplayer) ----
    pub ability_state: ClassAbilityState,
    pub catalyst_states: Vec<CatalystRuntimeState>,
    pub effective_stats: Option<PlayerStats>,
    pub meta_bonuses: Rec,
    pub last_stats_weapon_count: usize,
    pub last_stats_passive_count: usize,
    pub last_stats_catalyst_count: usize,
    /// `player-system.ts` `positionHistoryAccum` (also player-slot state).
    pub position_history_accum: f64,
    // ---- shared state ----
    pub wave_state: WaveDirectorState,
    pub boss_state: Option<BossState>,
    pub prop_hash: SpatialHash<DestructibleProp>,
    pub damageable_prop_hash: SpatialHash<DestructibleProp>,
    /// Which tile generator (`TileGenerator::serial`) and prop revision the two hashes were built from.
    pub prop_hash_source: Option<u32>,
    pub prop_hash_revision: i64,
    /// `enemy-navigation.ts`'s path cache.
    pub nav: NavState,
    /// `pickup-system.ts` `mergeTimer`.
    pub pickup_merge_timer: f64,
}

/// Also does what `resetEnemyNavigation`, `resetPickupSystem` and `resetPositionHistoryAccum` did: all is new.
pub fn create_sim_runtime(world: &GameWorld) -> SimRuntime {
    SimRuntime {
        ability_state: create_class_ability_state(),
        catalyst_states: create_catalyst_runtime_states(&world.catalysts),
        effective_stats: None,
        meta_bonuses: Rec::default(),
        last_stats_weapon_count: 0,
        last_stats_passive_count: 0,
        last_stats_catalyst_count: 0,
        position_history_accum: 0.0,
        wave_state: create_wave_director_state(),
        boss_state: None,
        prop_hash: SpatialHash::new(100.0),
        damageable_prop_hash: SpatialHash::new(100.0),
        prop_hash_source: None,
        prop_hash_revision: -1,
        nav: NavState::default(),
        pickup_merge_timer: 0.0,
    }
}

/// What `loop.start()` resets.
pub fn reset_sim_runtime_for_start(rt: &mut SimRuntime, world: &GameWorld) {
    rt.ability_state = create_class_ability_state();
    rt.wave_state = create_wave_director_state();
    rt.catalyst_states = create_catalyst_runtime_states(&world.catalysts);
    rt.effective_stats = None;
}
