//! The lint rules (`beatmap/lint.ts`), which the editor, the upload and the publish gate share.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::types::{Difficulty, SliceType};
pub use super::types::{LintCode, Severity};
use crate::engine::beatmap::math::{fixed, round};
use crate::engine::constants::{HitResult, INPUT_COOLDOWN_MS, hit_window};

/// What a rule needs of a note.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LintNote {
    pub id: String,
    pub time: f64,
    pub lane: i32,
    #[serde(rename = "type")]
    pub kind: SliceType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LintFinding {
    /// None for a finding about a stretch of the song.
    pub note_id: Option<String>,
    pub time: f64,
    pub code: LintCode,
    pub severity: Severity,
    pub message: String,
}

/// The sustained notes a second each tier is budgeted to.
pub fn nps_ceiling(difficulty: Difficulty) -> f64 {
    match difficulty {
        Difficulty::Easy => 2.5,
        Difficulty::Normal => 4.0,
        Difficulty::Hard => 6.5,
        Difficulty::Expert => 10.0,
    }
}

const SPIKE_FACTOR: f64 = 1.6;
const EMPTY_STRETCH_SECONDS: f64 = 8.0;
const LEAD_IN_SECONDS: f64 = 2.0;
const GRID_DIVISIONS: [f64; 6] = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0];
const OFF_GRID_BEAT_TOLERANCE: f64 = 0.02;
/// The full width of the release window.
pub const MIN_HOLD_SECONDS: f64 = hit_window(HitResult::Good) * 2.0;

fn finding(note: Option<&str>, time: f64, code: LintCode, severity: Severity, message: String) -> LintFinding {
    LintFinding { note_id: note.map(str::to_owned), time, code, severity, message }
}

fn by_time(a: f64, b: f64) -> std::cmp::Ordering {
    a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal)
}

/// Every rule, in time order. `beats` (at least two) turns the off-grid rule on.
pub fn lint_notes(
    difficulty: Difficulty,
    notes: &[LintNote],
    duration: f64,
    beats: Option<&[f64]>,
) -> Vec<LintFinding> {
    let mut findings = Vec::new();
    let mut notes: Vec<&LintNote> = notes.iter().collect();
    notes.sort_by(|a, b| by_time(a.time, b.time));
    let beats = beats.filter(|b| b.len() >= 2);
    let mut last_by_lane: BTreeMap<i32, f64> = BTreeMap::new();
    for note in &notes {
        let id = Some(note.id.as_str());
        if let Some(previous) = last_by_lane.insert(note.lane, note.time) {
            let gap = note.time - previous;
            if gap < INPUT_COOLDOWN_MS / 1000.0 {
                let message = format!(
                    "{} ms after the previous note in this lane; the input cooldown is {INPUT_COOLDOWN_MS} ms, so the second press is swallowed.",
                    round(gap * 1000.0)
                );
                findings.push(finding(id, note.time, LintCode::UnhittableJack, Severity::Error, message));
            }
        }
        if note.time < LEAD_IN_SECONDS {
            let message = format!("At {:.2}s, before the player can react to the playfield.", fixed(note.time, 100.0));
            findings.push(finding(id, note.time, LintCode::TooEarly, Severity::Warning, message));
        }
        if note.kind == SliceType::Long {
            let held = note.duration.unwrap_or(0.0);
            if held < MIN_HOLD_SECONDS {
                let message = format!(
                    "{} ms long; shorter than its own {} ms release window, so head and tail judgements overlap.",
                    round(held * 1000.0),
                    round(MIN_HOLD_SECONDS * 1000.0)
                );
                findings.push(finding(id, note.time, LintCode::HoldTooShort, Severity::Error, message));
            }
        }
        if let Some((error, beat_length)) = beats.and_then(|beats| grid_error(note.time, beats))
            && error > beat_length * OFF_GRID_BEAT_TOLERANCE
        {
            let message = format!("{} ms from the nearest subdivision of the beat.", round(error * 1000.0));
            findings.push(finding(id, note.time, LintCode::OffGrid, Severity::Warning, message));
        }
    }
    density_spikes(&notes, nps_ceiling(difficulty), &mut findings);
    empty_stretches(&notes, duration, &mut findings);
    findings.sort_by(|a, b| by_time(a.time, b.time));
    findings
}

/// One finding for a stream, at the note that opened its densest second.
fn density_spikes(notes: &[&LintNote], ceiling: f64, out: &mut Vec<LintFinding>) {
    let threshold = ceiling * SPIKE_FACTOR;
    let mut start = 0;
    let mut covered_until = f64::NEG_INFINITY;
    for end in 0..notes.len() {
        while notes[end].time - notes[start].time > 1.0 {
            start += 1;
        }
        let nps = end - start + 1;
        if nps as f64 <= threshold || notes[start].time < covered_until {
            continue;
        }
        covered_until = notes[end].time + 1.0;
        let message = format!("{nps} notes in one second here; the readable ceiling for this tier is {ceiling}.");
        let at = notes[start];
        out.push(finding(Some(&at.id), at.time, LintCode::DensitySpike, Severity::Warning, message));
    }
}

fn empty_stretches(notes: &[&LintNote], duration: f64, out: &mut Vec<LintFinding>) {
    if duration <= 0.0 || duration.is_nan() {
        return;
    }
    let mut push = |from: f64, to: f64, note: Option<&str>| {
        let gap = to - from;
        if gap > EMPTY_STRETCH_SECONDS {
            let message = format!("{}s with no notes.", round(gap));
            out.push(finding(note, from, LintCode::EmptyStretch, Severity::Warning, message));
        }
    };
    let (Some(first), Some(last)) = (notes.first(), notes.last()) else {
        push(0.0, duration, None);
        return;
    };
    push(0.0, first.time, Some(&first.id));
    for pair in notes.windows(2) {
        push(pair[0].time, pair[1].time, Some(&pair[1].id));
    }
    push(last.time, duration, None);
}

/// The distance to the nearest subdivision of the beat, and that beat's length.
fn grid_error(time: f64, beats: &[f64]) -> Option<(f64, f64)> {
    let mut hi = beats.len() - 1;
    if time <= beats[0] {
        let length = beats[1] - beats[0];
        return (length > 0.0).then(|| ((time - beats[0]).abs(), length));
    }
    if time >= beats[hi] {
        let length = beats[hi] - beats[hi - 1];
        return (length > 0.0).then(|| ((time - beats[hi]).abs(), length));
    }
    let mut lo = 0;
    while hi - lo > 1 {
        let mid = (lo + hi) >> 1;
        if beats[mid] <= time {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let start = beats[lo];
    let length = beats[lo + 1] - start;
    if length <= 0.0 || length.is_nan() {
        return None;
    }
    let fraction = (time - start) / length;
    let best = GRID_DIVISIONS.iter().fold(f64::INFINITY, |best, division| {
        let scaled = fraction * division;
        best.min((scaled - round(scaled)).abs() / division)
    });
    Some((best * length, length))
}

/// The same note in any tier: time to 1 ms, and lane.
pub fn nesting_key(time: f64, lane: i32) -> (i64, i32) {
    (round(time * 1000.0) as i64, lane)
}

/// Notes of the lower tier the higher one lacks.
pub fn lint_nesting(
    lower: Difficulty,
    lower_notes: &[LintNote],
    higher: Difficulty,
    higher_notes: &[LintNote],
) -> Vec<LintFinding> {
    let present: BTreeSet<_> = higher_notes.iter().map(|n| nesting_key(n.time, n.lane)).collect();
    lower_notes
        .iter()
        .filter(|n| !present.contains(&nesting_key(n.time, n.lane)))
        .map(|note| {
            let message = format!("Present on {} but missing from {}.", lower.word(), higher.word());
            finding(Some(&note.id), note.time, LintCode::NestingViolation, Severity::Warning, message)
        })
        .collect()
}

/// Errors block a publish, warnings do not.
pub fn has_blocking_errors(findings: &[LintFinding]) -> bool {
    findings.iter().any(|f| f.severity == Severity::Error)
}

/// `(errors, warnings)`.
pub fn count_by_severity<'a>(findings: impl IntoIterator<Item = &'a LintFinding>) -> (usize, usize) {
    findings.into_iter().fold((0, 0), |(errors, warnings), f| match f.severity {
        Severity::Error => (errors + 1, warnings),
        Severity::Warning => (errors, warnings + 1),
    })
}
