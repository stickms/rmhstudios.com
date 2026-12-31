//! `sprint/scoring.ts`.

use serde::{Deserialize, Serialize};

use super::levels::{Kind, LevelId, ZERO_AT_PAR, par_ms};
use crate::engine::scoring::stars::{score_from_points, stars_for};

pub fn prompt_points(kind: Kind, ms: f64, correct: bool, notes: usize) -> f64 {
    if !correct || !ms.is_finite() || ms < 0.0 {
        return 0.0;
    }
    let par = par_ms(kind, notes);
    if ms <= par {
        return 100.0;
    }
    let zero = par * ZERO_AT_PAR;
    if ms >= zero {
        return 0.0;
    }
    ((100.0 * (zero - ms)) / (zero - par) + 0.5).floor()
}

/// One prompt's outcome, in the shape the server takes it (the order of its fields is the order React sends).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptResult {
    pub level: LevelId,
    pub kind: Kind,
    pub correct: bool,
    /// From the prompt being drawn to the answer being complete; `null` when skipped.
    pub ms: Option<f64>,
    /// Each note's time from the one before (the first from the prompt being drawn).
    pub note_ms: Vec<f64>,
    pub points: f64,
    /// A chord on the microphone: not asked, not scored, never wrong.
    pub skipped: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// 0..100, the mean of the played prompts' points.
    pub score: f64,
    pub stars: u8,
    pub correct: u32,
    /// Prompts played (not skipped).
    pub played: u32,
    pub skipped: u32,
    /// Mean time of the right answers, rounded ms; `null` when none was right.
    pub avg_ms: Option<i64>,
}

pub fn summarize(results: &[PromptResult]) -> Summary {
    let points: Vec<f64> = results.iter().filter(|r| !r.skipped).map(|r| r.points).collect();
    let score = score_from_points(&points);
    let (mut right, mut sum) = (0u32, 0.0);
    for r in results.iter().filter(|r| !r.skipped && r.correct) {
        if let Some(ms) = r.ms.filter(|ms| ms.is_finite()) {
            right += 1;
            sum += ms;
        }
    }
    let played = points.len() as u32;
    Summary {
        score,
        stars: stars_for(score),
        correct: right,
        played,
        skipped: results.len() as u32 - played,
        avg_ms: (right > 0).then(|| (sum / f64::from(right) + 0.5).floor() as i64),
    }
}
