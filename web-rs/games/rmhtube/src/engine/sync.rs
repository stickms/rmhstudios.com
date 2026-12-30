//! The room's timeline and what to do about drift, function for function as `lib/rmhtube/sync-math.ts`,
//! `sync-plan.ts`, `clock.ts` and `sync-stats.ts`. The traces hold them equal.

use serde::{Deserialize, Serialize};

use super::types::{Mode, VideoState};

pub const HOST_STATE_INTERVAL_MS: f64 = 2_000.0;
pub const SYNC_TICK_INTERVAL_MS: f64 = 250.0;
pub const SEEK_COOLDOWN_MS: f64 = 1_500.0;
pub const POSITION_JUMP_TOLERANCE_S: f64 = 0.75;
pub const SOFT_TOLERANCE_S: f64 = 0.5;
pub const HARD_TOLERANCE_S: f64 = 2.0;
pub const PAUSED_TOLERANCE_S: f64 = 0.2;
pub const NUDGE_RATE: f64 = 0.05;
pub const SETTLE_TARGET_S: f64 = 0.1;
pub const NUDGE_ENTER_S: f64 = 0.2;
pub const MAX_NUDGE_RATE: f64 = 0.1;
pub const HARD_TOLERANCE_NUDGE_S: f64 = 1.25;
pub const MAX_SEEK_LEAD_S: f64 = 1.5;
pub const STALL_REPORT_TICKS: u32 = 8;
pub const MIN_BUFFER_AHEAD_S: f64 = 3.0;
pub const CLOCK_SAMPLES: u32 = 5;
pub const CLOCK_INTERVAL_MS: f64 = 30_000.0;
pub const OPTIMISTIC_ANCHOR_TTL_MS: f64 = 3_000.0;

/// `rate || 1`.
pub fn rate_or_one(rate: f64) -> f64 {
    if rate == 0.0 || rate.is_nan() { 1.0 } else { rate }
}

pub fn extrapolate(vs: &VideoState, server_now: f64) -> f64 {
    if !vs.playing || vs.stalled || vs.mode == Mode::Live {
        return vs.current_time;
    }
    let elapsed = (server_now - vs.updated_at).max(0.0);
    vs.current_time + (elapsed / 1000.0) * rate_or_one(vs.playback_rate)
}

pub fn initial(server_now: f64) -> VideoState {
    VideoState { playback_rate: 1.0, updated_at: server_now, ..VideoState::default() }
}

pub fn is_newer(current: &VideoState, next: &VideoState) -> bool {
    if next.rev != current.rev {
        return next.rev > current.rev;
    }
    next.updated_at >= current.updated_at
}

/// A local anchor the leader applied ahead of the server.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Pending {
    pub base_rev: f64,
    pub at: f64,
}

pub fn accept(current: &VideoState, next: &VideoState, pending: Option<Pending>, now: f64) -> bool {
    if is_newer(current, next) {
        return true;
    }
    pending.is_some_and(|p| now - p.at > OPTIMISTIC_ANCHOR_TTL_MS && next.rev >= p.base_rev)
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Sample {
    pub position: f64,
    pub paused: bool,
    pub ended: bool,
    pub ready: bool,
    pub buffering: bool,
    pub rate: f64,
    pub seekable_end: Option<f64>,
    pub seekable_start: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlanInput {
    pub state: VideoState,
    pub server_now: f64,
    pub sample: Sample,
    pub can_correct: bool,
    pub can_nudge: bool,
    pub force: bool,
    pub nudging: bool,
    pub seek_lead_s: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "action", rename_all = "kebab-case")]
pub enum Plan {
    Hold { reason: String, drift: f64 },
    Seek { to: f64, drift: f64, lead: f64 },
    Rate { rate: f64, drift: f64 },
    Settled { rate: f64, drift: f64 },
}

fn target(state: &VideoState, server_now: f64, sample: &Sample) -> f64 {
    let mut target = extrapolate(state, server_now).max(0.0);
    if let Some(start) = sample.seekable_start {
        target = target.max(start);
    }
    if let Some(end) = sample.seekable_end {
        target = target.min(end);
    }
    target
}

fn hold(reason: &str, drift: f64) -> Plan {
    Plan::Hold { reason: reason.into(), drift }
}

pub fn plan(input: &PlanInput) -> Plan {
    let PlanInput { state, sample, .. } = input;
    let room_rate = rate_or_one(state.playback_rate);
    if state.mode == Mode::Live {
        return hold("live", 0.0);
    }
    if !input.can_correct {
        return hold("suspended", 0.0);
    }
    if !sample.ready {
        return hold("not-ready", 0.0);
    }
    let target = target(state, input.server_now, sample);
    let drift = target - sample.position;
    let abs = drift.abs();
    if sample.ended && !input.force {
        return hold("ended", drift);
    }
    if sample.buffering && drift > 0.0 && !input.force {
        return hold("buffering", drift);
    }
    let hard = if input.can_nudge { HARD_TOLERANCE_NUDGE_S } else { HARD_TOLERANCE_S };
    if input.force || abs > hard {
        let lead = if state.playing { input.seek_lead_s.max(0.0).min(MAX_SEEK_LEAD_S) * room_rate } else { 0.0 };
        let to = sample.seekable_end.map_or(target + lead, |end| (target + lead).min(end));
        return Plan::Seek { to, drift, lead: to - target };
    }
    if !state.playing {
        return if abs > PAUSED_TOLERANCE_S {
            Plan::Seek { to: target, drift, lead: 0.0 }
        } else {
            hold("paused", drift)
        };
    }
    let band = if !input.can_nudge {
        SOFT_TOLERANCE_S
    } else if input.nudging {
        SETTLE_TARGET_S
    } else {
        NUDGE_ENTER_S
    };
    if abs <= band {
        return Plan::Settled { rate: room_rate, drift };
    }
    if input.can_nudge {
        let amount = (abs * 0.25).max(NUDGE_RATE).min(MAX_NUDGE_RATE);
        let rate = room_rate * if drift > 0.0 { 1.0 + amount } else { 1.0 - amount };
        return Plan::Rate { rate, drift };
    }
    hold("coarse-rate", drift)
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
pub struct Observation {
    pub delta: f64,
    pub expected: f64,
    pub jumped: bool,
    pub stalled: bool,
}

pub fn observe(previous: f64, current: f64, elapsed_ms: f64, rate: f64, playing: bool, tolerance: f64) -> Observation {
    let delta = current - previous;
    let expected = if playing { (elapsed_ms / 1000.0) * rate_or_one(rate) } else { 0.0 };
    Observation {
        delta,
        expected,
        jumped: (delta - expected).abs() > tolerance,
        stalled: playing && elapsed_ms > 0.0 && delta <= 0.0 && expected > 0.0,
    }
}

pub fn refine_lead(current: f64, lead_used: f64, drift_after: f64, room_rate: f64) -> f64 {
    let measured = ((lead_used - drift_after) / rate_or_one(room_rate)).max(0.0).min(MAX_SEEK_LEAD_S);
    if current == 0.0 { measured } else { current * 0.6 + measured * 0.4 }
}

/// The offset to the server's clock (`clock.ts`): the sample with the shortest round trip of a burst wins.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Clock {
    pub offset: f64,
    pub synced: bool,
    pub best: Option<f64>,
}

impl Clock {
    pub fn pong(&mut self, client_time: f64, server_time: f64, now: f64) {
        let rtt = now - client_time;
        if rtt < 0.0 {
            return;
        }
        if self.best.is_none_or(|best| rtt <= best) {
            self.best = Some(rtt);
            self.offset = server_time + rtt / 2.0 - now;
            self.synced = true;
        }
    }
    pub fn burst(&mut self) {
        self.best = None;
    }
    pub fn now(&self, local: f64) -> f64 {
        local + self.offset
    }
}

/// What the player's tick last saw, for the status chip.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    /// `leader`, `viewer` or nothing.
    pub role: Option<&'static str>,
    pub drift_s: Option<f64>,
    pub rate: f64,
    pub seeks: u32,
    pub seek_lead_s: f64,
    pub buffering: bool,
    pub local_pause: bool,
    pub updated_at: f64,
}

pub fn health(stats: &Stats, now: f64) -> &'static str {
    match stats.role {
        Some(role) if now - stats.updated_at <= 2_000.0 => {
            if role == "leader" {
                "leader"
            } else if stats.local_pause {
                "paused"
            } else if stats.buffering {
                "buffering"
            } else if stats.drift_s.is_none_or(|d| d.abs() <= SOFT_TOLERANCE_S) {
                "synced"
            } else {
                "catching-up"
            }
        }
        _ => "idle",
    }
}
