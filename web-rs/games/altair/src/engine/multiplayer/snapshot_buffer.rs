//! `multiplayer/snapshot-buffer.ts`.

use super::snapshot::DecodedSnapshot;

pub const GUEST_RENDER_DELAY_MS: f64 = 100.0;
pub const HOST_RENDER_DELAY_MS: f64 = 50.0;
pub const MAX_ALPHA: f64 = 2.0;
pub const SNAP_DISTANCE: f64 = 400.0;

pub fn snapshot_alpha(render_time: f64, a_time: f64, b_time: f64) -> f64 {
    todo!()
}
pub fn interpolate_snapshots(a: Option<&DecodedSnapshot>, b: &DecodedSnapshot, alpha: f64) -> DecodedSnapshot {
    todo!()
}

#[derive(Clone, Debug, Default)]
pub struct SnapshotBuffer {
    /// (snapshot, when it came)
    pub entries: Vec<(DecodedSnapshot, f64)>,
}

impl SnapshotBuffer {
    pub fn push(&mut self, snap: DecodedSnapshot, at: f64) -> bool {
        todo!()
    }
    pub fn latest(&self) -> Option<&DecodedSnapshot> {
        todo!()
    }
    pub fn latest_at(&self) -> Option<f64> {
        todo!()
    }
    pub fn clear(&mut self) {
        todo!()
    }
    pub fn sample(&self, render_at: f64) -> Option<DecodedSnapshot> {
        todo!()
    }
}
