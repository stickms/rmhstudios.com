//! Scoring rules (`scoring.ts`). The order of every sum is the TypeScript's.

use super::constants::{
    self as c, GRADE_THRESHOLDS, HOLD_TICK_POINTS_PER_SECOND, HitResult, LENIENT_TIMING_FACTOR, SPEED_BONUS_PER_X,
    STRICT_TIMING_FACTOR, bonus,
};
use super::types::Modifiers;

pub use super::constants::BOMB_PENALTY;

/// The multiplier a run's settings are worth; `gauge_broken` forfeits the gauge's bonus.
pub fn calculate_score_multiplier(modifiers: &Modifiers, gauge_broken: bool) -> f64 {
    let mut mult = c::difficulty_multiplier(modifiers.difficulty);
    if modifiers.invisible {
        mult += bonus::INVISIBLE;
    }
    if modifiers.bombs {
        mult += bonus::BOMBS;
    }
    if modifiers.switching {
        mult += bonus::SWITCHING;
    }
    if modifiers.is_s_random() {
        mult += bonus::S_RANDOM;
    }
    if modifiers.spin {
        mult += bonus::SPIN;
    }
    if modifiers.strict_timing {
        mult += bonus::STRICT_TIMING;
    }
    if modifiers.one_track {
        mult += bonus::ONE_TRACK;
    }
    if modifiers.health_gauge && !gauge_broken {
        mult += bonus::HEALTH_GAUGE;
    }
    if modifiers.is_perfectionist() {
        mult += bonus::PERFECTIONIST;
    }
    let speed = if modifiers.speed.is_finite() { modifiers.speed } else { 1.0 };
    if speed > 1.0 {
        mult += (speed - 1.0) * SPEED_BONUS_PER_X;
    }
    mult
}

/// How wide the hit windows are, in seconds of the song for a second of window.
pub fn timing_scale(modifiers: &Modifiers) -> f64 {
    let factor = if modifiers.strict_timing {
        STRICT_TIMING_FACTOR
    } else if modifiers.lenient() {
        LENIENT_TIMING_FACTOR
    } else {
        1.0
    };
    let speed = if modifiers.speed.is_finite() && modifiers.speed > 0.0 { modifiers.speed } else { 1.0 };
    factor * speed
}

/// By how far a press landed from its note, in seconds. Never `None`.
pub fn judge(delta_seconds: f64, scale: f64) -> HitResult {
    let diff = delta_seconds.abs();
    for result in [HitResult::Marvelous, HitResult::Perfect, HitResult::Great, HitResult::Good, HitResult::Bad] {
        if diff <= c::hit_window(result) * scale {
            return result;
        }
    }
    HitResult::Miss
}

pub fn points_for(result: HitResult, combo: u32, multiplier: f64) -> f64 {
    if matches!(result, HitResult::Miss | HitResult::None) {
        return 0.0;
    }
    let base = c::hit_points(result);
    (base * f64::from(combo.max(1)) * multiplier).floor()
}

pub fn accuracy_weight(result: HitResult) -> f64 {
    c::accuracy_weights(result)
}

/// 0 before anything is judged.
pub fn accuracy_of(hit_points: f64, notes_resolved: u32) -> f64 {
    if notes_resolved == 0 {
        return 0.0;
    }
    (hit_points / (f64::from(notes_resolved) * 100.0)).clamp(0.0, 1.0)
}

pub fn grade_for(accuracy: f64) -> &'static str {
    GRADE_THRESHOLDS.iter().find(|(_, min)| accuracy >= *min).map_or("F", |(grade, _)| grade)
}

/// The lowest threshold still out of reach.
pub fn next_grade_above(accuracy: f64) -> Option<(&'static str, f64)> {
    let value = if accuracy.is_finite() { accuracy } else { 0.0 };
    GRADE_THRESHOLDS.iter().rev().find(|(_, min)| *min > value).copied()
}

/// How many more notes may be dropped and still end at `target_accuracy`; None when the count is unknown.
pub fn misses_allowed_for(hit_points: f64, notes_resolved: u32, total_notes: u32, target_accuracy: f64) -> Option<f64> {
    if total_notes == 0 {
        return None;
    }
    let total = f64::from(total_notes);
    let resolved = f64::from(notes_resolved.min(total_notes));
    let best = hit_points + (total - resolved) * 100.0;
    Some(0.0f64.max(((best - target_accuracy * total * 100.0) / 100.0).floor()))
}

pub const MAX_NOTES_PER_SECOND: f64 = 20.0;

pub fn max_plausible_combo(duration_seconds: f64) -> f64 {
    let duration = if duration_seconds.is_finite() && duration_seconds > 0.0 { duration_seconds } else { 0.0 };
    64.0f64.max((duration * MAX_NOTES_PER_SECOND).ceil())
}

/// An upper bound on the score a run of this length could make.
pub fn max_plausible_score(duration_seconds: f64, modifiers: Option<&Modifiers>) -> f64 {
    let duration = if duration_seconds.is_finite() && duration_seconds > 0.0 { duration_seconds } else { 0.0 };
    let notes = max_plausible_combo(duration);
    let mult = modifiers.map_or(1.0, |m| calculate_score_multiplier(m, false));
    let perfect_chain = c::hit_points(HitResult::Marvelous) * ((notes * (notes + 1.0)) / 2.0);
    let hold_ticks = HOLD_TICK_POINTS_PER_SECOND * duration * notes;
    ((perfect_chain + hold_ticks) * mult).ceil()
}
