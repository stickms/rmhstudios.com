//! `server/match-runner.ts`, for one match: the drift-corrected fixed 66.67 Hz clock. The caller gives the time; the
//! runner says how many ticks are due, runs them, and how long to wait.
//!
//! Wall time is accumulated and turned into whole ticks, so timer jitter never becomes drift. A wake that finds
//! several ticks due runs them back to back, at most [`MAX_CATCH_UP_TICKS`], and drops the rest.

use crate::host::{MatchHost, OutgoingPacket};
use source_sim::constants::TICK_INTERVAL;

pub const TICK_INTERVAL_MS: f64 = TICK_INTERVAL * 1000.0;
pub const MAX_CATCH_UP_TICKS: u32 = 5;
/// How early a due tick may run, to absorb timer granularity.
pub const EARLY_MS: f64 = 1.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct RunnerStats {
    pub ticks: u64,
    pub dropped_ticks: u64,
}

/// The clock of one match.
#[derive(Debug)]
pub struct MatchRunner {
    pub stats: RunnerStats,
    running: bool,
    paused: bool,
    last: f64,
    acc: f64,
    interval: f64,
}

impl Default for MatchRunner {
    fn default() -> Self {
        Self {
            stats: RunnerStats::default(),
            running: false,
            paused: false,
            last: 0.0,
            acc: 0.0,
            interval: TICK_INTERVAL_MS,
        }
    }
}

impl MatchRunner {
    /// Holds the match where it is, or releases it: no ticks are owed for the time spent paused.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if paused {
            self.running = false;
        }
    }

    /// Runs every tick due at `now` (milliseconds of a monotonic clock), handing each tick's packets to `deliver`.
    /// Returns the number of ticks run.
    pub fn pump(
        &mut self,
        now: f64,
        host: &mut dyn MatchHost,
        mut deliver: impl FnMut(i64, Vec<OutgoingPacket>),
    ) -> u32 {
        if self.paused {
            return 0;
        }
        if !self.running {
            self.running = true;
            self.last = now;
            self.acc = 0.0;
        }
        self.acc += now - self.last;
        self.last = now;
        let mut due = ((self.acc + EARLY_MS) / self.interval).floor().max(0.0);
        let most = f64::from(MAX_CATCH_UP_TICKS);
        if due > most {
            let dropped = due - most;
            self.stats.dropped_ticks += dropped as u64;
            self.acc -= dropped * self.interval;
            due = most;
        }
        for _ in 0..due as u32 {
            host.tick();
            self.stats.ticks += 1;
            self.acc -= self.interval;
            let packets = host.drain_outgoing();
            if !packets.is_empty() {
                deliver(host.tick_count(), packets);
            }
        }
        due as u32
    }

    /// Milliseconds until the next tick is due, from `now`.
    pub fn wait(&self, now: f64) -> f64 {
        if !self.running {
            return self.interval;
        }
        (self.interval - EARLY_MS - self.acc - (now - self.last)).max(0.0)
    }
}
