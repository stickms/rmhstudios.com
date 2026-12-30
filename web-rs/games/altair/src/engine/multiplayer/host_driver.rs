//! `multiplayer/host-driver.ts`. Its callbacks are returned: what `advance` and the rest produce is taken with `drain`.
// NaN goes the way it goes in the TypeScript.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use super::host_sim::{FIXED_DT, HostPlayerInit, HostPlayerStats, HostSim, HostSimOptions, HostStatus, PendingLevelUp};
use super::types::{GameEvent, GameStateSnapshot};
use crate::engine::run_log::RunLog;
use kit::data::Text;

/// One snapshot every this many steps = 20 Hz.
pub const SNAPSHOT_EVERY: u32 = 3;
/// Most steps of one `advance`; the backlog beyond is dropped.
pub const MAX_STEPS_PER_ADVANCE: u32 = 15;
/// A guest whose input has not come for this long stands still.
pub const INPUT_STALE_MS: f64 = 1000.0;

#[derive(Clone, Debug)]
pub struct HostEnd {
    pub victory: bool,
    pub stats: Vec<HostPlayerStats>,
    pub shared_kills: f64,
    pub bosses_defeated: Vec<Text>,
    /// Game-clock seconds.
    pub time: f64,
    /// None when it outgrew the cap (then it cannot be verified).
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
    /// (player id, offer), once for each level-up.
    LevelUpOffer(String, LevelUpOffer),
    End(Box<HostEnd>),
}

#[derive(Clone, Debug, Default)]
pub struct HostDriverOptions {
    pub players: Vec<HostPlayerInit>,
    pub double_time: bool,
    pub seed: u32,
}

pub struct HostDriver {
    pub sim: HostSim,
    pub last: Option<f64>,
    pub out: Vec<HostOut>,
    /// Steps dropped because the page could not keep up.
    pub dropped_steps: f64,
    acc: f64,
    steps_since_snapshot: u32,
    ended: bool,
    offered: Vec<String>,
    /// (player id, when), in the order first heard.
    last_input_at: Vec<(String, f64)>,
}

impl HostDriver {
    pub fn new(opts: HostDriverOptions) -> Result<Self, &'static str> {
        let sim = HostSim::new(HostSimOptions {
            players: opts.players,
            double_time: opts.double_time,
            seed: opts.seed,
            level_up_timeout: None,
        })?;
        Ok(Self {
            sim,
            last: None,
            out: Vec::new(),
            dropped_steps: 0.0,
            acc: 0.0,
            steps_since_snapshot: 0,
            ended: false,
            offered: Vec::new(),
            last_input_at: Vec::new(),
        })
    }

    /// Movement intent from a guest.
    pub fn input(&mut self, player_id: &str, dx: f64, dy: f64, now_ms: f64) {
        match self.last_input_at.iter_mut().find(|(id, _)| id == player_id) {
            Some(slot) => slot.1 = now_ms,
            None => self.last_input_at.push((player_id.to_owned(), now_ms)),
        }
        self.sim.set_input(player_id, dx, dy);
    }

    /// The host's own intent.
    pub fn local_input(&mut self, player_id: &str, dx: f64, dy: f64) {
        self.sim.set_input(player_id, dx, dy);
    }

    pub fn choose_upgrade(&mut self, player_id: &str, index: usize) -> bool {
        self.sim.choose_upgrade(player_id, index)
    }

    /// Advance to `now_ms`. The number of steps run.
    pub fn advance(&mut self, now_ms: f64) -> u32 {
        if self.ended {
            return 0;
        }
        let Some(last) = self.last else {
            self.last = Some(now_ms);
            return 0;
        };
        let dt = (now_ms - last) / 1000.0;
        self.last = Some(now_ms);
        if !(dt > 0.0) {
            return 0;
        }
        self.acc += dt;

        // Guests that went quiet stand still instead of walking on their last intent.
        let sim = &mut self.sim;
        self.last_input_at.retain(|(id, at)| {
            let stale = now_ms - at > INPUT_STALE_MS;
            if stale {
                sim.set_input(id, 0.0, 0.0);
            }
            !stale
        });

        let mut steps = 0;
        while self.acc >= FIXED_DT && steps < MAX_STEPS_PER_ADVANCE {
            self.sim.step();
            self.acc -= FIXED_DT;
            steps += 1;
            self.steps_since_snapshot += 1;
            if self.steps_since_snapshot >= SNAPSHOT_EVERY {
                self.steps_since_snapshot = 0;
                self.emit_snapshot();
            }
            if self.sim.status != HostStatus::Playing {
                self.finish();
                return steps;
            }
        }
        self.announce_level_ups();
        if self.acc >= FIXED_DT {
            self.dropped_steps += (self.acc / FIXED_DT).floor();
            self.acc = 0.0;
        }
        steps
    }

    fn announce_level_ups(&mut self) {
        let pending = self.sim.pending_level_up_players();
        self.offered.retain(|id| pending.contains(id));
        for id in pending {
            if self.offered.contains(&id) {
                continue;
            }
            let Some(p) = self.sim.get_pending_level_up(&id).cloned() else { continue };
            self.offered.push(id.clone());
            let level = self.sim.get_player_progress(&id).map_or(1.0, |(level, ..)| level);
            self.out.push(HostOut::LevelUpOffer(id, LevelUpOffer { pending: p, level }));
        }
    }

    fn emit_snapshot(&mut self) {
        let snapshot = self.sim.get_snapshot();
        self.out.push(HostOut::Send(snapshot));
        let events = self.sim.drain_events();
        if !events.is_empty() {
            self.out.push(HostOut::Events(events));
        }
    }

    fn finish(&mut self) {
        if self.ended {
            return;
        }
        self.ended = true;
        // One last snapshot so every screen shows the final state.
        self.emit_snapshot();
        let sim = &self.sim;
        let end = HostEnd {
            victory: sim.status == HostStatus::Victory,
            stats: sim.get_player_stats(),
            shared_kills: sim.world.shared_kills,
            bosses_defeated: sim.bosses_defeated.clone(),
            time: sim.world.base.time,
            log: (!sim.recorder.overflow).then(|| sim.get_run_log()),
        };
        self.out.push(HostOut::End(Box::new(end)));
    }

    pub fn is_ended(&self) -> bool {
        self.ended
    }

    pub fn drain(&mut self) -> Vec<HostOut> {
        std::mem::take(&mut self.out)
    }
}
