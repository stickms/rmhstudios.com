//! `multiplayer/snapshot-buffer.ts`, and the interpolation of `multiplayer/snapshot.ts`.
// NaN goes the way it goes in the TypeScript.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use std::collections::HashMap;
use std::hash::Hash;

use super::snapshot::DecodedSnapshot;

pub const GUEST_RENDER_DELAY_MS: f64 = 100.0;
pub const HOST_RENDER_DELAY_MS: f64 = 50.0;
/// alpha runs 0 (at `a`) to 1 (at `b`) and may extrapolate up to this.
pub const MAX_ALPHA: f64 = 2.0;
/// A jump larger than this is a teleport, not motion.
pub const SNAP_DISTANCE: f64 = 400.0;
const KEEP: usize = 6;

/// Where render time lies between two arrival times, in [0, `MAX_ALPHA`].
pub fn snapshot_alpha(render_time: f64, a_time: f64, b_time: f64) -> f64 {
    let span = b_time - a_time;
    if !(span > 0.0) {
        return 1.0;
    }
    let alpha = (render_time - a_time) / span;
    if !(alpha >= 0.0) {
        return 0.0;
    }
    alpha.min(MAX_ALPHA)
}

/// Moves each of `to` that was in `from` to where it is at `alpha`.
fn glide<T, K: Eq + Hash>(
    from: &[T],
    to: &mut [T],
    alpha: f64,
    key: impl Fn(&T) -> K,
    at: impl Fn(&T) -> (f64, f64),
    put: impl Fn(&mut T, f64, f64),
) {
    let before: HashMap<K, (f64, f64)> = from.iter().map(|e| (key(e), at(e))).collect();
    for e in to {
        let Some(&(fx, fy)) = before.get(&key(e)) else { continue };
        let (tx, ty) = at(e);
        let (dx, dy) = (tx - fx, ty - fy);
        if dx * dx + dy * dy > SNAP_DISTANCE * SNAP_DISTANCE {
            continue;
        }
        put(e, fx + dx * alpha, fy + dy * alpha);
    }
}

/// Entities of both are blended, those only in `b` stand where `b` has them, those only in `a` are gone.
pub fn interpolate_snapshots(a: Option<&DecodedSnapshot>, b: &DecodedSnapshot, alpha: f64) -> DecodedSnapshot {
    let mut out = b.clone();
    let Some(a) = a else { return out };
    let alpha = if !(alpha >= 0.0) { 0.0 } else { alpha.min(MAX_ALPHA) };
    glide(&a.players, &mut out.players, alpha, |p| p.player_id.clone(), |p| (p.x, p.y), |p, x, y| (p.x, p.y) = (x, y));
    glide(&a.enemies, &mut out.enemies, alpha, |e| e.id, |e| (e.x, e.y), |e, x, y| (e.x, e.y) = (x, y));
    glide(&a.projectiles, &mut out.projectiles, alpha, |p| p.id, |p| (p.x, p.y), |p, x, y| (p.x, p.y) = (x, y));
    glide(&a.pickups, &mut out.pickups, alpha, |p| p.id, |p| (p.x, p.y), |p, x, y| (p.x, p.y) = (x, y));
    out.time = a.time + (b.time - a.time) * alpha;
    out
}

#[derive(Clone, Debug, Default)]
pub struct SnapshotBuffer {
    /// (snapshot, when it came)
    pub entries: Vec<(DecodedSnapshot, f64)>,
}

impl SnapshotBuffer {
    /// Stale and repeated ticks are dropped; true when kept.
    pub fn push(&mut self, snap: DecodedSnapshot, at: f64) -> bool {
        let time = match self.entries.last() {
            Some((last, _)) if snap.tick <= last.tick => return false,
            Some(&(_, last_at)) if at <= last_at => last_at + 1.0,
            _ => at,
        };
        self.entries.push((snap, time));
        if self.entries.len() > KEEP {
            self.entries.remove(0);
        }
        true
    }

    pub fn latest(&self) -> Option<&DecodedSnapshot> {
        self.entries.last().map(|(s, _)| s)
    }

    pub fn latest_at(&self) -> Option<f64> {
        self.entries.last().map(|&(_, at)| at)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// The world as it should be drawn at `render_at`.
    pub fn sample(&self, render_at: f64) -> Option<DecodedSnapshot> {
        let n = self.entries.len();
        if n < 2 {
            return self.latest().cloned();
        }
        let Some(i) = self.entries.iter().rposition(|&(_, at)| at <= render_at) else {
            return Some(self.entries[0].0.clone());
        };
        // Past the newest, the pair before it is carried on.
        let i = i.min(n - 2);
        let (a, a_at) = &self.entries[i];
        let (b, b_at) = &self.entries[i + 1];
        Some(interpolate_snapshots(Some(a), b, snapshot_alpha(render_at, *a_at, *b_at)))
    }
}
