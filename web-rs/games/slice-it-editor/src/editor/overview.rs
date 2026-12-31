//! The density minimap's and issue navigation's arithmetic (`overview.ts`).

use std::collections::BTreeMap;

use serde::Serialize;

use super::types::{Difficulty, EditorNote, LintIssue, Severity};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueRef {
    pub note_id: String,
    pub time: f64,
    pub lane: i32,
    /// The worst of the note's.
    pub severity: Severity,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct DensityBin {
    pub count: usize,
    pub over: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct DensityStretch {
    /// Seconds, inclusive.
    pub start: usize,
    /// Exclusive.
    pub end: usize,
    pub notes: usize,
    pub nps: f64,
}

const SAME_TIME: f64 = 0.001;
pub const MINIMAP_STEP_SECONDS: f64 = 5.0;

/// One bin for each second of the song; a note outside it lands in the first or last.
pub fn density_bins(times: impl IntoIterator<Item = f64>, duration: f64, ceiling: f64) -> Vec<DensityBin> {
    if !duration.is_finite() || duration <= 0.0 {
        return Vec::new();
    }
    let length = duration.ceil() as usize;
    let mut counts = vec![0usize; length];
    for time in times.into_iter().filter(|t| t.is_finite()) {
        counts[(time.floor().max(0.0) as usize).min(length - 1)] += 1;
    }
    counts.into_iter().map(|count| DensityBin { count, over: count as f64 > ceiling }).collect()
}

/// Flagged notes in the order they are visited: time, lane, id.
pub fn issue_order(notes: &[EditorNote], issues: &BTreeMap<String, Vec<LintIssue>>) -> Vec<IssueRef> {
    let mut refs: Vec<IssueRef> = notes
        .iter()
        .filter_map(|note| {
            let list = issues.get(&note.id).filter(|list| !list.is_empty())?;
            let error = list.iter().any(|issue| issue.severity == Severity::Error);
            Some(IssueRef {
                note_id: note.id.clone(),
                time: note.time,
                lane: note.lane,
                severity: if error { Severity::Error } else { Severity::Warning },
            })
        })
        .collect();
    refs.sort_by(|a, b| {
        a.time
            .partial_cmp(&b.time)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.lane.cmp(&b.lane))
            .then_with(|| a.note_id.cmp(&b.note_id))
    });
    refs
}

fn position(order: &[IssueRef], current: Option<&str>) -> Option<usize> {
    let current = current?;
    order.iter().position(|r| r.note_id == current)
}

/// After the selected note, or after the playhead; wraps.
pub fn next_issue<'a>(order: &'a [IssueRef], playhead: f64, current: Option<&str>) -> Option<&'a IssueRef> {
    if let Some(at) = position(order, current) {
        return order.get((at + 1) % order.len());
    }
    order.iter().find(|r| r.time > playhead + SAME_TIME).or_else(|| order.first())
}

pub fn prev_issue<'a>(order: &'a [IssueRef], playhead: f64, current: Option<&str>) -> Option<&'a IssueRef> {
    if let Some(at) = position(order, current) {
        return order.get((at + order.len() - 1) % order.len());
    }
    order.iter().rev().find(|r| r.time < playhead - SAME_TIME).or_else(|| order.last())
}

/// Times of the findings that block publishing on a difficulty.
pub fn error_times(findings: &[super::lint::ScopedFinding], difficulty: Difficulty) -> Vec<f64> {
    findings.iter().filter(|f| f.severity == Severity::Error && f.difficulty == difficulty).map(|f| f.time).collect()
}

/// The densest stretches of `span` seconds that do not overlap, densest first. The page asks for 3 of 5.
pub fn densest_stretches(bins: &[DensityBin], count: usize, span: usize) -> Vec<DensityStretch> {
    let mut picked: Vec<DensityStretch> = Vec::new();
    if bins.is_empty() || count == 0 || span == 0 {
        return picked;
    }
    let width = span.min(bins.len());
    let mut windows: Vec<DensityStretch> = bins
        .windows(width)
        .enumerate()
        .filter_map(|(start, window)| {
            let notes: usize = window.iter().map(|b| b.count).sum();
            (notes > 0).then(|| DensityStretch { start, end: start + width, notes, nps: notes as f64 / width as f64 })
        })
        .collect();
    windows.sort_by(|a, b| b.notes.cmp(&a.notes).then(a.start.cmp(&b.start)));
    for window in windows {
        if picked.len() >= count {
            break;
        }
        if !picked.iter().any(|other| window.start < other.end && other.start < window.end) {
            picked.push(window);
        }
    }
    picked
}

pub fn time_at_fraction(fraction: f64, duration: f64) -> f64 {
    if !duration.is_finite() || duration <= 0.0 {
        return 0.0;
    }
    (fraction * duration).min(duration).max(0.0)
}

/// `m:ss`.
pub fn clock_text(seconds: f64) -> String {
    let whole = if seconds.is_finite() { seconds.floor().max(0.0) as u64 } else { 0 };
    format!("{}:{:02}", whole / 60, whole % 60)
}
