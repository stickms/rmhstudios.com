//! `net_graph`'s numbers from the client's counters, over a window of a second. Loss is snapshots that never came:
//! the newest tick going on by N intervals with fewer than N snapshots.

use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counters {
    pub in_bytes: f64,
    pub in_packets: f64,
    pub snapshots: f64,
    /// 0 before the first.
    pub newest_tick: f64,
    pub snapshot_interval: f64,
    /// Measured by sequence numbers (between browsers), when there is such a measure.
    pub loss_pct: Option<f64>,
    pub choke_pct: Option<f64>,
    pub jitter_ms: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub in_bytes_per_sec: f64,
    pub out_bytes_per_sec: f64,
    pub in_packets_per_sec: f64,
    pub out_packets_per_sec: f64,
    pub loss_pct: f64,
    pub choke_pct: f64,
    pub jitter_ms: Option<f64>,
    pub update_rate: f64,
}

const WINDOW_MS: f64 = 1000.0;

#[derive(Default)]
pub struct Meter {
    /// (time, counters, bytes out, packets out).
    samples: VecDeque<(f64, Counters, f64, f64)>,
    out_bytes: f64,
    out_packets: f64,
}

impl Meter {
    /// One input packet was sent.
    pub fn record_out(&mut self, bytes: usize) {
        self.out_bytes += bytes as f64;
        self.out_packets += 1.0;
    }

    pub fn sample(&mut self, now: f64, c: Counters) {
        self.samples.push_back((now, c, self.out_bytes, self.out_packets));
        while self.samples.len() > 2 && now - self.samples[1].0 >= WINDOW_MS {
            self.samples.pop_front();
        }
    }

    pub fn reset(&mut self) {
        self.samples.clear();
    }

    pub fn stats(&self) -> Option<Stats> {
        let (a, b) = (self.samples.front()?, self.samples.back()?);
        let dt = (b.0 - a.0) / 1000.0;
        if dt <= 0.0 {
            return None;
        }
        let (old, new) = (a.1, b.1);
        let snaps = (new.snapshots - old.snapshots).max(0.0);
        let due = if new.newest_tick > old.newest_tick && old.newest_tick > 0.0 {
            (new.newest_tick - old.newest_tick) / new.snapshot_interval.max(1.0)
        } else {
            0.0
        };
        let loss = if due > 0.0 { ((1.0 - snaps / due) * 100.0).clamp(0.0, 100.0) } else { 0.0 };
        let rate = |to: f64, from: f64| (to - from).max(0.0) / dt;
        Some(Stats {
            in_bytes_per_sec: rate(new.in_bytes, old.in_bytes),
            out_bytes_per_sec: rate(b.2, a.2),
            in_packets_per_sec: rate(new.in_packets, old.in_packets),
            out_packets_per_sec: rate(b.3, a.3),
            loss_pct: new.loss_pct.unwrap_or(loss),
            choke_pct: new.choke_pct.unwrap_or(0.0),
            jitter_ms: new.jitter_ms,
            update_rate: snaps / dt,
        })
    }
}
