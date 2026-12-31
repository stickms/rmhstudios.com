//! Drilling a failed section, and the personal best's ghost (`drill.ts`).

use serde::{Deserialize, Serialize};

use super::constants::HitResult;

/// A stretch of a chart (`beatmap/sections.ts`), of which only the ends matter here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub start: f64,
    pub end: f64,
}

/// One judged note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteLogEntry {
    pub time: f64,
    pub result: HitResult,
    /// Signed ms; negative is early.
    pub offset: f64,
}

fn weight(result: HitResult) -> f64 {
    match result {
        HitResult::Marvelous => 1.0,
        HitResult::Perfect => 0.95,
        HitResult::Great => 0.8,
        HitResult::Good => 0.6,
        HitResult::Bad => 0.3,
        HitResult::Miss | HitResult::None => 0.0,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SectionAccuracy {
    pub notes: u32,
    pub value: f64,
    pub misses: u32,
}

pub fn accuracy_in(log: &[NoteLogEntry], from: f64, to: f64) -> SectionAccuracy {
    let (mut notes, mut sum, mut misses) = (0u32, 0.0, 0);
    for entry in log {
        if entry.time < from || entry.time >= to {
            continue;
        }
        notes += 1;
        sum += weight(entry.result);
        misses += u32::from(entry.result == HitResult::Miss);
    }
    SectionAccuracy { notes, value: if notes == 0 { 0.0 } else { sum / f64::from(notes) }, misses }
}

pub const MIN_DRILL_NOTES: u32 = 8;

/// Every section, worst first.
pub fn section_breakdown(log: &[NoteLogEntry], sections: &[Section]) -> Vec<(Section, SectionAccuracy)> {
    let mut all: Vec<_> = sections.iter().map(|s| (*s, accuracy_in(log, s.start, s.end))).collect();
    all.sort_by(|a, b| a.1.value.total_cmp(&b.1.value));
    all
}

pub fn worst_section(log: &[NoteLogEntry], sections: &[Section]) -> Option<Section> {
    section_breakdown(log, sections).into_iter().find(|(_, acc)| acc.notes >= MIN_DRILL_NOTES).map(|(s, _)| s)
}

pub const DRILL_MIN_RATE: f64 = 0.5;
pub const DRILL_MAX_RATE: f64 = 1.0;
pub const DRILL_CLEAR_ACCURACY: f64 = 0.9;

pub fn next_rate(rate: f64, cleared: bool) -> f64 {
    let next = if cleared { rate + 0.1 } else { rate - 0.1 };
    (DRILL_MIN_RATE.max(DRILL_MAX_RATE.min(next)) * 100.0 + 0.5).floor() / 100.0
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DrillState {
    pub from: f64,
    pub to: f64,
    pub rate: f64,
    pub reps: u32,
    pub streak: u32,
    pub graduated: bool,
}

/// `rate` is 0.7 unless asked otherwise.
pub fn start_drill(section: Section, rate: f64) -> DrillState {
    let rate = DRILL_MIN_RATE.max(DRILL_MAX_RATE.min(rate));
    DrillState { from: section.start, to: section.end, rate, reps: 0, streak: 0, graduated: false }
}

/// Two clears in a row speed it up, one failure slows it down.
pub fn advance_drill(state: DrillState, accuracy: f64) -> DrillState {
    let cleared = accuracy >= DRILL_CLEAR_ACCURACY;
    let streak = if cleared { state.streak + 1 } else { 0 };
    let next = DrillState { reps: state.reps + 1, streak, ..state };
    if !cleared {
        return DrillState { rate: next_rate(state.rate, false), ..next };
    }
    if state.rate >= DRILL_MAX_RATE {
        return DrillState { graduated: true, ..next };
    }
    if streak >= 2 {
        return DrillState { streak: 0, rate: next_rate(state.rate, true), ..next };
    }
    next
}

/// The score at the end of each second of a run, from `(time, score)` in time order.
pub fn sample_curve(log: &[(f64, f64)], duration: f64) -> Vec<f64> {
    let length = (duration.ceil() as usize).max(1);
    let mut out = vec![0.0; length];
    let (mut cursor, mut last) = (0, 0.0);
    for (second, slot) in out.iter_mut().enumerate() {
        while cursor < log.len() && log[cursor].0 <= second as f64 {
            last = log[cursor].1;
            cursor += 1;
        }
        *slot = last;
    }
    let final_score = log.last().map_or(0.0, |entry| entry.1);
    if let Some(end) = out.last_mut()
        && final_score > *end
    {
        *end = final_score;
    }
    out
}

/// How far ahead of the ghost; None before the first second.
pub fn pace_against(curve: &[f64], seconds: f64, score: f64) -> Option<f64> {
    if curve.is_empty() || seconds < 1.0 {
        return None;
    }
    let index = (curve.len() - 1).min(seconds.floor() as usize);
    Some(score - curve[index])
}

/// A stored curve, or None for anything else (`readCurve`).
pub fn read_curve(json: &str) -> Option<Vec<f64>> {
    kit::json::read::<Vec<f64>>(json).filter(|curve| !curve.is_empty())
}
