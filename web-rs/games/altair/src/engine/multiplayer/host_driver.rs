//! `multiplayer/host-driver.ts`. Its callbacks are returned: what `advance` and the rest produce is taken with `drain`.

use super::host_sim::{HostPlayerInit, HostPlayerStats, HostSim, PendingLevelUp};
use super::types::{GameEvent, GameStateSnapshot};
use crate::engine::run_log::RunLog;
use kit::data::Text;

pub const SNAPSHOT_EVERY: u32 = 3;
pub const MAX_STEPS_PER_ADVANCE: u32 = 15;
pub const INPUT_STALE_MS: f64 = 1000.0;

#[derive(Clone, Debug)]
pub struct HostEnd {
    pub victory: bool,
    pub stats: Vec<HostPlayerStats>,
    pub shared_kills: f64,
    pub bosses_defeated: Vec<Text>,
    pub time: f64,
    pub log: Option<RunLog>,
}

#[derive(Clone, Debug)]
pub struct LevelUpOffer {
    pub pending: PendingLevelUp,
    pub level: f64,
}

#[derive(Clone, Debug)]
pub enum HostOut {
    Send(GameStateSnapshot),
    Events(Vec<GameEvent>),
    LevelUpOffer(String, LevelUpOffer),
    End(Box<HostEnd>),
}

#[derive(Clone, Debug, Default)]
pub struct HostDriverOptions {
    pub players: Vec<HostPlayerInit>,
    pub double_time: bool,
    pub seed: u32,
}

/// Add the TypeScript's private fields as needed.
pub struct HostDriver {
    pub sim: HostSim,
    pub last: Option<f64>,
    pub out: Vec<HostOut>,
}

impl HostDriver {
    pub fn new(opts: HostDriverOptions) -> Result<Self, &'static str> {
        todo!()
    }
    pub fn input(&mut self, player_id: &str, dx: f64, dy: f64, now_ms: f64) {
        todo!()
    }
    pub fn local_input(&mut self, player_id: &str, dx: f64, dy: f64) {
        todo!()
    }
    pub fn choose_upgrade(&mut self, player_id: &str, index: usize) -> bool {
        todo!()
    }
    pub fn advance(&mut self, now_ms: f64) -> u32 {
        todo!()
    }
    pub fn is_ended(&self) -> bool {
        todo!()
    }
    pub fn drain(&mut self) -> Vec<HostOut> {
        std::mem::take(&mut self.out)
    }
}
