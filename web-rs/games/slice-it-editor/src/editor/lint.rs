//! The editor's side of the linter (`lint.ts`): every difficulty of a snapshot, and the findings by note.

use std::collections::BTreeMap;

use serde::Serialize;

pub use super::chart_lint::{LintFinding, LintNote, count_by_severity, has_blocking_errors};
use super::chart_lint::{lint_nesting, lint_notes};
use super::snap::time_at_beat;
use super::store::EditorState;
use super::types::{
    Charts, DIFFICULTIES, Difficulty, LintCode, LintIssue, NestingMode, Severity, TimingPoint, single_timing_point,
};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LintChartRequest {
    pub difficulty: Difficulty,
    pub notes: Vec<LintNote>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LintRequest {
    /// The store's revision of this snapshot.
    pub revision: u64,
    pub duration: f64,
    /// Empty turns the off-grid rule off.
    pub beats: Vec<f64>,
    pub charts: Vec<LintChartRequest>,
    pub check_nesting: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Counts {
    pub errors: usize,
    pub warnings: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ScopedFinding {
    #[serde(flatten)]
    pub finding: LintFinding,
    pub difficulty: Difficulty,
}

impl std::ops::Deref for ScopedFinding {
    type Target = LintFinding;
    fn deref(&self) -> &LintFinding {
        &self.finding
    }
}

/// The default is the empty result (`EMPTY_LINT`), older than any run.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LintResult {
    /// -1 before the first run.
    pub revision: i64,
    pub findings: Vec<ScopedFinding>,
    pub errors: usize,
    pub warnings: usize,
    /// Publishing is blocked.
    pub blocked: bool,
    /// In [`DIFFICULTIES`]' order.
    pub per_difficulty: [Counts; 4],
}

impl Default for LintResult {
    fn default() -> Self {
        Self {
            revision: -1,
            findings: Vec::new(),
            errors: 0,
            warnings: 0,
            blocked: false,
            per_difficulty: Default::default(),
        }
    }
}

const MAX_BEATS: usize = 10_000;

/// Beat times of the timing map over the song.
pub fn beat_times(points: &[TimingPoint], duration: f64) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    if points.is_empty() || duration <= 0.0 || duration.is_nan() {
        return out;
    }
    for beat in 0..MAX_BEATS {
        let time = time_at_beat(beat as f64, points);
        if !time.is_finite() || time > duration || out.last().is_some_and(|&last| time <= last) {
            break;
        }
        out.push(time);
    }
    out
}

pub fn build_lint_request(
    charts: &Charts,
    timing_points: &[TimingPoint],
    duration: f64,
    revision: u64,
    check_nesting: bool,
) -> LintRequest {
    let charts = DIFFICULTIES
        .into_iter()
        .map(|difficulty| LintChartRequest {
            difficulty,
            notes: charts[difficulty]
                .notes
                .iter()
                .map(|n| LintNote { id: n.id.clone(), time: n.time, lane: n.lane, kind: n.kind, duration: n.duration })
                .collect(),
        })
        .collect();
    LintRequest { revision, duration, beats: beat_times(timing_points, duration), charts, check_nesting }
}

/// The open document's request (`useLint.ts`): None until it is loaded.
pub fn request_of(state: &EditorState) -> Option<LintRequest> {
    let song = state.song.as_ref()?;
    Some(build_lint_request(
        &state.charts,
        &state.timing_points,
        song.duration,
        state.revision,
        state.nesting_mode != NestingMode::Off,
    ))
}

/// Every rule over every difficulty that has notes.
pub fn run_lint(request: &LintRequest) -> LintResult {
    let mut findings = Vec::new();
    let scoped = |difficulty| move |finding| ScopedFinding { finding, difficulty };
    for chart in request.charts.iter().filter(|c| !c.notes.is_empty()) {
        let beats = Some(request.beats.as_slice());
        findings.extend(
            lint_notes(chart.difficulty, &chart.notes, request.duration, beats)
                .into_iter()
                .map(scoped(chart.difficulty)),
        );
    }
    if request.check_nesting {
        for pair in request.charts.windows(2) {
            let (lower, higher) = (&pair[0], &pair[1]);
            if lower.notes.is_empty() || higher.notes.is_empty() {
                continue;
            }
            findings.extend(
                lint_nesting(lower.difficulty, &lower.notes, higher.difficulty, &higher.notes)
                    .into_iter()
                    .map(scoped(lower.difficulty)),
            );
        }
    }
    findings.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
    let mut per_difficulty = [Counts::default(); 4];
    for finding in &findings {
        let bucket = &mut per_difficulty[finding.difficulty as usize];
        match finding.severity {
            Severity::Error => bucket.errors += 1,
            Severity::Warning => bucket.warnings += 1,
        }
    }
    let (errors, warnings) = count_by_severity(findings.iter().map(|f| &f.finding));
    LintResult { revision: request.revision as i64, findings, errors, warnings, blocked: errors > 0, per_difficulty }
}

/// One stored chart, as the publish gate lints it.
pub fn lint_wire_chart(
    difficulty: Difficulty,
    notes: &[LintNote],
    duration: f64,
    timing_points: Option<&[TimingPoint]>,
    bpm: Option<f64>,
) -> Vec<LintFinding> {
    let fallback;
    let points = match timing_points.filter(|p| !p.is_empty()) {
        Some(points) => points,
        None => {
            fallback = single_timing_point(bpm.filter(|b| *b > 0.0).unwrap_or(120.0), 4.0);
            &fallback
        }
    };
    lint_notes(difficulty, notes, duration, Some(&beat_times(points, duration)))
}

/// A difficulty's findings by note id, for the timeline.
pub fn issues_by_note(result: &LintResult, difficulty: Difficulty) -> BTreeMap<String, Vec<LintIssue>> {
    let mut map: BTreeMap<String, Vec<LintIssue>> = BTreeMap::new();
    for finding in result.findings.iter().filter(|f| f.difficulty == difficulty) {
        let Some(id) = &finding.note_id else { continue };
        map.entry(id.clone()).or_default().push(LintIssue {
            code: finding.code,
            severity: finding.severity,
            message: finding.message.clone(),
        });
    }
    map
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LintGroup {
    pub code: LintCode,
    pub severity: Severity,
    pub findings: Vec<ScopedFinding>,
}

/// By code, errors first, then by count.
pub fn group_findings(result: &LintResult, difficulty: Option<Difficulty>) -> Vec<LintGroup> {
    let mut groups: Vec<LintGroup> = Vec::new();
    for finding in result.findings.iter().filter(|f| difficulty.is_none_or(|d| f.difficulty == d)) {
        match groups.iter_mut().find(|g| g.code == finding.code) {
            Some(group) => group.findings.push(finding.clone()),
            None => groups.push(LintGroup {
                code: finding.code,
                severity: finding.severity,
                findings: vec![finding.clone()],
            }),
        }
    }
    groups.sort_by(|a, b| {
        (a.severity != Severity::Error)
            .cmp(&(b.severity != Severity::Error))
            .then(b.findings.len().cmp(&a.findings.len()))
    });
    groups
}
