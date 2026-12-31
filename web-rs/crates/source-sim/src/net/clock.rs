//! `net/clock.ts`: the server's tick from ping round trips, on the best of the last few samples.

use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockSample {
    pub sent_at: f64,
    pub received_at: f64,
    pub server_tick: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct ClockEstimate {
    pub rtt_ms: f64,
    stamped_at: f64,
    tick: f64,
    tick_ms: f64,
}

impl ClockEstimate {
    /// The fractional server tick at local time `at`.
    pub fn tick_at(&self, at: f64) -> f64 {
        self.tick + (at - self.stamped_at) / self.tick_ms
    }
}

#[derive(Clone, Debug)]
pub struct TickClock {
    samples: VecDeque<ClockSample>,
    tick_ms: f64,
    window: usize,
}

impl TickClock {
    pub fn new(tick_ms: f64) -> Self {
        Self { samples: VecDeque::new(), tick_ms, window: 8 }
    }

    pub fn add(&mut self, sample: ClockSample) {
        // Also false for a NaN time.
        if sample.received_at >= sample.sent_at {
            self.samples.push_back(sample);
            if self.samples.len() > self.window {
                self.samples.pop_front();
            }
        }
    }

    pub fn reset(&mut self) {
        self.samples.clear();
    }

    pub fn sample_count(&self) -> usize {
        self.samples.len()
    }

    pub fn estimate(&self) -> Option<ClockEstimate> {
        let mut best: Option<ClockSample> = None;
        for &s in &self.samples {
            if best.is_none_or(|b| s.received_at - s.sent_at < b.received_at - b.sent_at) {
                best = Some(s);
            }
        }
        let best = best?;
        let rtt_ms = best.received_at - best.sent_at;
        Some(ClockEstimate {
            rtt_ms,
            stamped_at: best.received_at - rtt_ms / 2.0,
            tick: best.server_tick,
            tick_ms: self.tick_ms,
        })
    }
}
