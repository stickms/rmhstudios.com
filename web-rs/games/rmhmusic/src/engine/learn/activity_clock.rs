//! `learn/activity-clock.ts`: how long the activity on screen has taken. The page passes its clock.

/// The practice log's two-hour limit (`lib/rmhmusic/history.ts` `MAX_DURATION_MS`).
pub const MAX_DURATION_MS: f64 = 2.0 * 3_600_000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ActivityClock {
    started_at: Option<f64>,
}

impl ActivityClock {
    pub fn begin_activity(&mut self, now: f64) {
        self.started_at = Some(now);
    }

    pub fn activity_duration_ms(&self, now: f64) -> Option<f64> {
        self.started_at.map(|at| (now - at + 0.5).floor().max(0.0).min(MAX_DURATION_MS))
    }

    pub fn end_activity(&mut self) {
        self.started_at = None;
    }
}
