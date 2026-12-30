//! `engine/multiplayer/host-sim.ts`. Its callbacks are a struct that borrows `players` and `events` while the world and
//! runtime are lent to the step.

use kit::data::Text;

use super::player_state::PlayerSim;
use super::types::{GameEvent, GameEventType, GameStateSnapshot};
use crate::engine::run_log::{RunLog, RunRecorder};
use crate::engine::sim_runtime::SimRuntime;
use crate::engine::store::UpgradeChoice;
use crate::engine::tile_generator::TileGenerator;
use crate::engine::types::{MultiplayerGameWorld, MultiplayerPlayerEntity, PickupEntity};

pub const FIXED_DT: f64 = 1.0 / 60.0;
pub const DOWN_SECONDS: f64 = 25.0;
pub const REVIVE_SECONDS: f64 = 3.0;
pub const REVIVE_RADIUS: f64 = 70.0;
pub const REVIVE_HP_FRACTION: f64 = 0.5;
pub const REVIVE_INVULN: f64 = 2.5;
pub const LEVEL_UP_TIMEOUT: f64 = 10.0;
pub const XP_TRICKLE: f64 = 0.25;
pub const FOCUS_PERIOD: f64 = 2.0;

#[derive(Clone, Debug)]
pub struct HostPlayerInit {
    pub player_id: String,
    pub class_id: Text,
    pub slot: f64,
}

#[derive(Clone, Debug, Default)]
pub struct HostSimOptions {
    pub players: Vec<HostPlayerInit>,
    pub double_time: bool,
    /// The caller draws one when the TypeScript would.
    pub seed: u32,
    pub level_up_timeout: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HostStatus {
    #[default]
    Playing,
    Victory,
    Defeat,
}

#[derive(Clone, Debug)]
pub struct PendingLevelUp {
    pub choices: Vec<UpgradeChoice>,
    pub remaining: f64,
}

#[derive(Clone, Debug)]
pub struct HostPlayerStats {
    pub player_id: String,
    pub class_id: Text,
    pub slot: f64,
    pub level: f64,
    pub kills: f64,
    pub coins: f64,
    pub time_survived: f64,
    pub revives_given: f64,
    pub revives_received: f64,
    pub was_downed: bool,
    pub was_alive_at_end: bool,
}

/// Its entity is in `world.players`, found by `id`.
#[derive(Clone, Debug)]
pub struct HostPlayer {
    pub id: String,
    pub slot: f64,
    pub class_id: Text,
    pub sim: PlayerSim,
    pub intent_x: f64,
    pub intent_y: f64,
    pub xp: f64,
    pub level: f64,
    pub kills: f64,
    pub coins: f64,
    pub revives_given: f64,
    pub revives_received: f64,
    pub was_downed: bool,
    pub level_up_queue: f64,
    pub pending: Option<PendingLevelUp>,
    pub died_at: Option<f64>,
    pub banished: Vec<Text>,
    pub damage_this_step: f64,
}

pub struct HostSim {
    pub world: MultiplayerGameWorld,
    pub rt: SimRuntime,
    pub tile_gen: TileGenerator,
    pub seed: u32,
    pub double_time: bool,
    pub recorder: RunRecorder,
    pub status: HostStatus,
    pub bosses_defeated: Vec<Text>,
    pub tick: u32,
    pub players: Vec<HostPlayer>,
    pub events: Vec<GameEvent>,
    pub level_up_timeout: f64,
    /// Indices into `players`.
    pub current: Option<usize>,
    pub active: Vec<usize>,
    pub buckets: [Vec<PickupEntity>; 4],
    pub main_pickups: Vec<PickupEntity>,
}

impl HostSim {
    /// Err where the TypeScript throws.
    pub fn new(opts: HostSimOptions) -> Result<Self, &'static str> {
        todo!()
    }
    pub fn add_player(&mut self, init: HostPlayerInit) {
        todo!()
    }
    pub fn remove_player(&mut self, player_id: &str) {
        todo!()
    }
    pub fn set_input(&mut self, player_id: &str, dx: f64, dy: f64) {
        todo!()
    }
    pub fn set_quantised_input(&mut self, player_id: &str, qx: f64, qy: f64) {
        todo!()
    }
    pub fn get_pending_level_up(&self, player_id: &str) -> Option<&PendingLevelUp> {
        todo!()
    }
    pub fn pending_level_up_players(&self) -> Vec<String> {
        todo!()
    }
    pub fn choose_upgrade(&mut self, player_id: &str, index: usize) -> bool {
        todo!()
    }
    pub fn get_run_log(&self) -> RunLog {
        todo!()
    }
    pub fn player_ids(&self) -> Vec<String> {
        todo!()
    }
    pub fn get_player(&self, player_id: &str) -> Option<&MultiplayerPlayerEntity> {
        todo!()
    }
    /// (level, xp, kills, coins)
    pub fn get_player_progress(&self, player_id: &str) -> Option<(f64, f64, f64, f64)> {
        todo!()
    }
    /// Look at what the TypeScript returns and widen.
    pub fn get_loadout(&self, player_id: &str) -> Option<&PlayerSim> {
        todo!()
    }
    pub fn get_player_stats(&self) -> Vec<HostPlayerStats> {
        todo!()
    }
    pub fn drain_events(&mut self) -> Vec<GameEvent> {
        todo!()
    }
    pub fn step(&mut self) {
        todo!()
    }
    pub fn get_snapshot(&mut self) -> GameStateSnapshot {
        todo!()
    }
    fn emit(&mut self, kind: GameEventType, player_id: Option<&str>) {
        todo!()
    }
}

pub fn create_host_sim(opts: HostSimOptions) -> Result<HostSim, &'static str> {
    todo!()
}
