//! The clock of a match: time that has passed becomes whole ticks of 15 ms on a fixed grid. A wakeup that is late runs its
//! tick late, and the next one is still due where it was. Several that are due run one after another, five at most; what
//! is owed beyond that is dropped and counted, for a page that cannot keep up at 66 ticks a second cannot at 132 either.
//! A browser's timer may fire a little early, so a tick may run up to a millisecond before its place.

use source_formats::math::js;
use source_sim::constants::TICK_INTERVAL;

pub const TICK_MS: f64 = TICK_INTERVAL * 1000.0;
const EARLY_MS: f64 = 1.0;
const CATCH_UP: f64 = 5.0;

#[derive(Clone, Debug)]
pub struct Clock {
    running: bool,
    paused: bool,
    /// `host_timescale`: ticks come this much faster. Each is still 15 ms of the game.
    scale: f64,
    last: f64,
    owed: f64,
    wake_at: Option<f64>,
    pub ticks: u64,
    pub dropped: u64,
}

impl Default for Clock {
    fn default() -> Self {
        Self { running: false, paused: false, scale: 1.0, last: 0.0, owed: 0.0, wake_at: None, ticks: 0, dropped: 0 }
    }
}

impl Clock {
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// When the next tick wants to be run.
    pub fn wake_at(&self) -> Option<f64> {
        self.wake_at
    }

    /// Starts it, or goes on. Nothing is owed for the time it stood.
    pub fn start(&mut self, now: f64) {
        if self.paused || self.wake_at.is_some() {
            return;
        }
        if !self.running {
            self.running = true;
            self.last = now;
            self.owed = 0.0;
        }
        self.plan(now);
    }

    pub fn stop(&mut self) {
        self.running = false;
        self.wake_at = None;
    }

    /// Held, the match stands exactly where it is. The caller starts the clock again.
    pub fn pause(&mut self, paused: bool) {
        self.paused = paused;
        if paused {
            self.stop();
        }
    }

    /// From a tenth to ten times as fast. The part of a tick that has passed stays that part.
    pub fn set_scale(&mut self, scale: f64) {
        let scale = if scale.is_finite() { scale.clamp(0.1, 10.0) } else { 1.0 };
        self.owed *= self.scale / scale;
        self.scale = scale;
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }

    fn tick_ms(&self) -> f64 {
        TICK_MS / self.scale
    }

    /// How many ticks are due. The caller runs them, calls [`Clock::ran`] for each, and then [`Clock::plan`].
    pub fn due(&mut self, now: f64) -> usize {
        self.wake_at = None;
        self.owed += now - self.last;
        self.last = now;
        let due = ((self.owed + EARLY_MS) / self.tick_ms()).floor();
        if due > CATCH_UP {
            let dropped = due - CATCH_UP;
            self.dropped += dropped as u64;
            self.owed -= dropped * self.tick_ms();
        }
        js::max(0.0, js::min(due, CATCH_UP)) as usize
    }

    /// One tick is done, at the pace there was when it was found due.
    pub fn ran(&mut self, tick_ms: f64) {
        self.ticks += 1;
        self.owed -= tick_ms;
    }

    pub fn pace(&self) -> f64 {
        self.tick_ms()
    }

    pub fn plan(&mut self, now: f64) {
        if !self.running || self.paused {
            return;
        }
        let wait = self.tick_ms() - EARLY_MS - self.owed - (now - self.last);
        self.wake_at = Some(if wait > 0.0 { now + js::max(1.0, wait.ceil()) } else { now });
    }
}
