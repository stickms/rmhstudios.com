//! Score integrity (`integrity.ts`).

use serde::{Deserialize, Serialize};

use super::constants::{
    Difficulty, HOLD_RELEASE_POINTS, HOLD_TICK_POINTS_PER_SECOND, HitResult, SliceType, accuracy_weights, hit_points,
};
use super::scoring::calculate_score_multiplier;
use super::types::{BeatMap, Modifiers, Slice, Slices};

/// A run's hit timing, summarised.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimingSummary {
    pub samples: u32,
    /// Mean signed error in ms; negative is early.
    pub mean_ms: f64,
    pub std_dev_ms: f64,
}

pub const MIN_TIMING_SAMPLES: u32 = 30;
pub const MIN_HUMAN_STDDEV_MS: f64 = 4.0;
pub const MAX_HUMAN_MEAN_MS: f64 = 250.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct IntegrityVerdict {
    pub reject: bool,
    pub suspicions: Vec<&'static str>,
}

pub fn check_timing(timing: Option<&TimingSummary>) -> Vec<&'static str> {
    let mut out = Vec::new();
    let Some(timing) = timing.filter(|t| t.samples >= MIN_TIMING_SAMPLES) else { return out };
    if timing.std_dev_ms.is_finite() && timing.std_dev_ms < MIN_HUMAN_STDDEV_MS {
        out.push("timing_too_precise");
    }
    if !timing.mean_ms.is_finite() || timing.mean_ms.abs() > MAX_HUMAN_MEAN_MS {
        out.push("timing_mean_impossible");
    }
    out
}

pub struct Claim<'a> {
    pub score: f64,
    pub accuracy: f64,
    pub max_combo: f64,
    pub notes_resolved: Option<f64>,
    pub chart_notes: Option<f64>,
    pub duration_seconds: f64,
    pub modifiers: Option<&'a Modifiers>,
}

/// Do the numbers describe one run?
pub fn check_consistency(input: &Claim) -> IntegrityVerdict {
    let mut suspicions = Vec::new();
    if let (Some(resolved), Some(chart)) = (input.notes_resolved, input.chart_notes)
        && chart > 0.0
        && resolved > chart * 1.05 + 8.0
    {
        suspicions.push("notes_exceed_chart");
    }
    if input.notes_resolved.is_some_and(|resolved| input.max_combo > resolved) {
        suspicions.push("combo_exceeds_notes");
    }
    if let Some(resolved) = input.notes_resolved.filter(|resolved| *resolved > 0.0)
        && input.score > score_ceiling_for(input, resolved)
    {
        suspicions.push("accuracy_score_mismatch");
    }
    IntegrityVerdict { reject: !suspicions.is_empty(), suspicions }
}

fn score_ceiling_for(input: &Claim, n: f64) -> f64 {
    let mult = input.modifiers.map_or(1.0, |m| calculate_score_multiplier(m, false));
    let floor = input.max_combo.floor();
    let combo = 1.0f64.max(n.min(if floor == 0.0 || floor.is_nan() { 1.0 } else { floor }));
    let marvelous = hit_points(HitResult::Marvelous);
    let by_combo = marvelous * ((n * (n + 1.0)) / 2.0).min(n * combo);
    let accuracy = if input.accuracy.is_finite() { input.accuracy.clamp(0.0, 1.0) } else { 1.0 };
    let best_points_per_weight = marvelous / accuracy_weights(HitResult::Marvelous);
    let by_accuracy = best_points_per_weight * (accuracy * n * 100.0) * combo;
    let releases = HOLD_RELEASE_POINTS * n;
    let duration = if input.duration_seconds.is_finite() { input.duration_seconds.max(0.0) } else { 0.0 };
    let holds = HOLD_TICK_POINTS_PER_SECOND * duration * combo;
    ((by_combo.min(by_accuracy) + releases + holds) * mult * 1.05).ceil()
}

/// Did enough real time pass for this run to have happened?
pub fn check_elapsed(elapsed_ms: f64, duration_seconds: f64, speed: f64) -> IntegrityVerdict {
    let speed = if speed.is_finite() && speed > 0.0 { speed } else { 1.0 };
    let duration = if duration_seconds.is_finite() { duration_seconds.max(0.0) } else { 0.0 };
    if duration <= 0.0 || elapsed_ms >= (duration / speed) * 1000.0 * 0.85 {
        return IntegrityVerdict::default();
    }
    IntegrityVerdict { reject: true, suspicions: vec!["finished_too_fast"] }
}

pub fn merge_verdicts(verdicts: &[IntegrityVerdict]) -> IntegrityVerdict {
    let mut out = IntegrityVerdict::default();
    for verdict in verdicts {
        out.reject |= verdict.reject;
        for code in &verdict.suspicions {
            if !out.suspicions.contains(code) {
                out.suspicions.push(code);
            }
        }
    }
    out
}

/// How many judgements a chart can produce: a hold is judged twice.
pub fn judged_events(slices: &[Slice]) -> u32 {
    slices.iter().map(|slice| if slice.kind == SliceType::Long { 2 } else { 1 }).sum()
}

/// `chartNoteCount`: of the chosen difficulty, None when the chart has no such tier.
pub fn chart_note_count(map: &BeatMap, difficulty: Option<Difficulty>) -> Option<u32> {
    match &map.slices {
        Slices::Flat(list) => Some(judged_events(list)),
        tiers => tiers.tier(difficulty.unwrap_or_default().word()).map(|list| judged_events(list)),
    }
}
