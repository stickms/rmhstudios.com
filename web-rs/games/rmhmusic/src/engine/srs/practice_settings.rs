//! `srs/practice-settings.ts`.

pub const MIN_RETENTION: f64 = 0.8;
pub const MAX_RETENTION: f64 = 0.95;
pub const DEFAULT_RETENTION: f64 = 0.9;
pub const RETENTION_STEP: f64 = 0.01;

pub const MIN_NEW_PER_DAY: f64 = 0.0;
pub const MAX_NEW_PER_DAY: f64 = 50.0;
pub const DEFAULT_NEW_PER_DAY: f64 = 10.0;

/// Repaired into range and to whole percent; not a finite number is the default.
pub fn clamp_retention(v: f64) -> f64 {
    if !v.is_finite() {
        return DEFAULT_RETENTION;
    }
    (v.clamp(MIN_RETENTION, MAX_RETENTION) * 100.0 + 0.5).floor() / 100.0
}

pub fn clamp_new_per_day(v: f64) -> f64 {
    if !v.is_finite() {
        return DEFAULT_NEW_PER_DAY;
    }
    (v + 0.5).floor().clamp(MIN_NEW_PER_DAY, MAX_NEW_PER_DAY)
}

pub fn retention_percent(retention: f64) -> i32 {
    kit::js::round(clamp_retention(retention) * 100.0)
}
