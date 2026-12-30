//! `solo/solo-run.ts`. The run store is a field (not process-wide). `SoloHooks` are a queue the screens drain: they
//! never touch the sim. The callbacks are a struct of `store`, the loadout and `hooks`, borrowed beside world and rt.

use kit::data::Text;

use super::loadout::final_coins_for;
use super::sim_runtime::SimRuntime;
use super::solo_log::{SoloEnd, SoloEvent, SoloLoadout, SoloLog, SoloRecorder};
use super::store::{CoinBreakdown, GamePhase, RunStore};
use super::tile_generator::TileGenerator;
use super::types::{Camera, GameWorld, InputState};

pub const FIXED_DT: f64 = 1.0 / 60.0;

#[derive(Clone, Debug)]
pub struct SoloSetup {
    pub seed: u32,
    pub class_id: Text,
    pub double_time: bool,
    pub loadout: SoloLoadout,
}

#[derive(Clone, Copy, Debug)]
pub enum SoloHook {
    PlayerHit,
    Heal,
    Xp(f64),
    LevelUp,
    Coin(f64),
    Kill(Text),
    /// One for each.
    EnemySpawn(Text),
    BossSpawn(Text),
    BossKill(Text),
    WeaponDisable(f64),
    Revive,
    Death(Option<Text>),
    Picked,
    Rerolled,
    Evolved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoloStatus {
    Victory,
    Dead,
    Incomplete,
}

#[derive(Clone, Debug)]
pub struct SoloResult {
    pub status: SoloStatus,
    pub steps: u32,
    pub game_time: f64,
    pub kills: f64,
    pub level: f64,
    pub xp: f64,
    pub run_coins: f64,
    pub final_coins: f64,
    pub coin_breakdown: CoinBreakdown,
    pub bosses_defeated: Vec<Text>,
}

/// Its stream is `world.rng`, seeded from `setup.seed`.
pub struct SoloRun {
    pub world: GameWorld,
    pub tile_gen: TileGenerator,
    pub rt: SimRuntime,
    pub store: RunStore,
    pub setup: SoloSetup,
    pub recorder: SoloRecorder,
    pub tick: u32,
    pub ended: Option<SoloEnd>,
    pub hooks: Vec<SoloHook>,
    pub sim_cam: Camera,
    pub vw: f64,
    pub vh: f64,
    pub initial_vw: f64,
    pub initial_vh: f64,
}

/// `syncStoreToWorld`.
pub fn sync_store_to_world(store: &RunStore, world: &mut GameWorld) {
    todo!()
}

impl SoloRun {
    pub fn new(setup: SoloSetup, viewport_w: f64, viewport_h: f64) -> Self {
        todo!()
    }
    /// `keys` are the `KEY_*` bits. The TypeScript's sim input is `world.input_state`.
    pub fn set_input(&mut self, mdx: f64, mdy: f64, keys: u32) {
        todo!()
    }
    pub fn set_viewport(&mut self, w: f64, h: f64) {
        todo!()
    }
    pub fn can_step(&self) -> bool {
        self.ended.is_none() && self.store.phase == GamePhase::Playing
    }
    /// `live` is the input now; None when replaying.
    pub fn step(&mut self, live: Option<&InputState>) -> bool {
        todo!()
    }
    pub fn pick(&mut self, index: usize) -> bool {
        todo!()
    }
    pub fn reroll(&mut self) -> bool {
        todo!()
    }
    pub fn banish(&mut self, index: usize) -> bool {
        todo!()
    }
    pub fn apply(&mut self, event: SoloEvent) -> bool {
        todo!()
    }
    pub fn result(&self) -> SoloResult {
        todo!()
    }
    pub fn to_log(&self, end: Option<SoloEnd>) -> SoloLog {
        todo!()
    }
    pub fn drain_hooks(&mut self) -> Vec<SoloHook> {
        std::mem::take(&mut self.hooks)
    }
}
