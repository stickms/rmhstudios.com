//! `sim/lagcomp.ts`: a second of every player's position, stance and facing, to move everyone but the
//! shooter back to where the shooter saw them while a shot is traced. [`LagCompensation::rewind`] gives
//! the poses to apply and the caller puts the players back with what it returns.

use crate::Vec3;
use crate::constants::{MAX_PLAYERS, TICK_INTERVAL, time_to_ticks};
use crate::game::v::js;

pub const SV_MAXUNLAG: f64 = 1.0;
/// sv_lagcompensation_teleport_dist, squared.
pub const LAG_COMPENSATION_TELEPORTED_DISTANCE_SQR: f64 = 64.0 * 64.0;
/// sv_maxunlag worth of ticks, plus one: ceil(1 / 0.015) + 1.
pub const LAG_HISTORY_TICKS: usize = 68;

/// Where a player is and how they stand.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Pose {
    pub origin: Vec3,
    pub yaw: f64,
    pub ducked: bool,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
struct Record {
    time: f64,
    pose: Pose,
    alive: bool,
}

/// A ring of records, newest at the back.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
struct Track(std::collections::VecDeque<Record>);

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct LagCompensation {
    tracks: Vec<Track>,
    /// sv_unlag.
    pub enabled: bool,
}

impl Default for LagCompensation {
    fn default() -> Self {
        Self { tracks: vec![Track::default(); MAX_PLAYERS + 1], enabled: true }
    }
}

impl LagCompensation {
    /// Records one player this tick.
    pub fn record(&mut self, player: usize, time: f64, pose: Pose, alive: bool) {
        let Some(t) = self.tracks.get_mut(player) else { return };
        t.0.push_back(Record { time, pose, alive });
        if t.0.len() > LAG_HISTORY_TICKS {
            t.0.pop_front();
        }
    }

    /// Never rewind across a respawn, teleport or leave.
    pub fn reset(&mut self, player: usize) {
        if let Some(t) = self.tracks.get_mut(player) {
            t.0.clear();
        }
    }

    /// The time a command's shot is evaluated at (StartLagCompensation's target tick).
    pub fn target_time(&self, now_tick: i64, cmd_tick: i64, lerp_ticks: i64, latency: f64) -> f64 {
        let mut correct = latency + lerp_ticks as f64 * TICK_INTERVAL;
        correct = js::min(js::max(correct, 0.0), SV_MAXUNLAG);
        let mut target = cmd_tick.saturating_sub(lerp_ticks);
        let delta = correct - now_tick.saturating_sub(target) as f64 * TICK_INTERVAL;
        if delta.abs() > 0.2 {
            target = now_tick - i64::from(time_to_ticks(correct));
        }
        target = target.max(now_tick - LAG_HISTORY_TICKS as i64 + 1).min(now_tick);
        target as f64 * TICK_INTERVAL
    }

    /// Where a player was at `target`, seen from where they are now; `None` leaves them be.
    pub fn backtrack(&self, player: usize, current: Vec3, target: f64) -> Option<Pose> {
        let track = &self.tracks.get(player)?.0;
        let (mut px, mut py) = (current.x, current.y);
        let mut found: Option<Record> = None;
        let mut newer: Option<Record> = None;
        for &r in track.iter().rev() {
            newer = found;
            found = Some(r);
            if !r.alive {
                return None;
            }
            let dx = r.pose.origin.x - px;
            let dy = r.pose.origin.y - py;
            if dx * dx + dy * dy > LAG_COMPENSATION_TELEPORTED_DISTANCE_SQR {
                return None;
            }
            if r.time <= target {
                break;
            }
            px = r.pose.origin.x;
            py = r.pose.origin.y;
        }
        let rec = found?;
        let mut pose = rec.pose;
        if let Some(p) = newer
            && rec.time < target
            && rec.time < p.time
        {
            let frac = (target - rec.time) / (p.time - rec.time);
            pose.origin.x += (p.pose.origin.x - pose.origin.x) * frac;
            pose.origin.y += (p.pose.origin.y - pose.origin.y) * frac;
            pose.origin.z += (p.pose.origin.z - pose.origin.z) * frac;
            let mut turn = p.pose.yaw - pose.yaw;
            turn = ((((turn + 180.0) % 360.0) + 360.0) % 360.0) - 180.0;
            pose.yaw += turn * frac;
            if frac > 0.5 {
                pose.ducked = p.pose.ducked;
            }
        }
        Some(pose)
    }
}
