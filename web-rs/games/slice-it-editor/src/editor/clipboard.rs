//! Clipboard, mirror, quantise, scale and time edits (`clipboard.ts`). Each takes an [`EditContext`] and gives back an
//! [`Outcome`]: a command, or none when nothing would change, and codes and counts for the page to say.

use std::collections::BTreeSet;

use serde::Serialize;

use super::commands::{
    Command, CommandKind, TIME_EPSILON, Tail, TimingMap, bundle, clamp_lane, first_index_at_or_after, paste_notes,
    quantize_time, rewrite_notes, shift_time,
};
use super::nesting::{TIER_ORDER, nested_delete, note_key, tier_index};
use super::snap::{beat_at, meter_at, snap_step_seconds, snap_time, time_at_beat};
use super::types::{Charts, Difficulty, EditorNote, NestingMode, SliceType, SvPoint, TimingPoint};
use super::uuid::new_note_id;
use crate::engine::beatmap::math::round;

pub const SCALE_MIN_PERCENT: f64 = 50.0;
pub const SCALE_MAX_PERCENT: f64 = 200.0;

/// One copied note; `dt` is from the earliest.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipNote {
    pub dt: f64,
    pub lane: i32,
    #[serde(rename = "type")]
    pub kind: SliceType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed_multiplier: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ClipboardData {
    /// Of the chart they were copied from.
    pub keys: i32,
    pub notes: Vec<ClipNote>,
}

/// What an operation reads of the editor.
pub struct EditContext<'a> {
    pub charts: &'a Charts,
    pub difficulty: Difficulty,
    pub keys: i32,
    pub nesting: NestingMode,
    pub timing_points: &'a [TimingPoint],
    pub sv_points: &'a [SvPoint],
    pub snap: u32,
    pub snap_enabled: bool,
    pub playhead: f64,
}

/// What happened.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "code", rename_all = "kebab-case")]
pub enum ClipboardResult {
    NothingSelected,
    ClipboardEmpty,
    NothingChanged,
    Copied { count: usize },
    Cut { count: usize },
    Pasted { count: usize, clamped: usize, skipped: usize, mirrored: bool },
    Duplicated { count: usize, clamped: usize, skipped: usize },
    Mirrored { count: usize, skipped: usize },
    Quantized { count: usize, merged: usize, division: u32 },
    Scaled { count: usize, merged: usize, percent: f64 },
    Inserted { at: f64, division: u32, moved: usize },
    Removed { at: f64, division: u32, moved: usize, deleted: usize },
}

#[derive(Debug)]
pub struct Outcome {
    pub command: Option<Command>,
    pub result: ClipboardResult,
    /// What to select once the command has applied; `Some` of nothing clears the selection.
    pub select: Option<Vec<String>>,
}

fn only(result: ClipboardResult) -> Outcome {
    Outcome { command: None, result, select: None }
}

fn by_time(notes: &[EditorNote]) -> Vec<EditorNote> {
    let mut sorted = notes.to_vec();
    sorted.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));
    sorted
}

pub fn selection_of(charts: &Charts, difficulty: Difficulty) -> Vec<EditorNote> {
    charts[difficulty].notes.iter().filter(|n| n.selected).cloned().collect()
}

fn selected(ctx: &EditContext) -> Vec<EditorNote> {
    selection_of(ctx.charts, ctx.difficulty)
}

pub fn copy_selection(selection: &[EditorNote], keys: i32) -> Option<ClipboardData> {
    let sorted = by_time(selection);
    let start = sorted.first()?.time;
    let notes = sorted
        .iter()
        .map(|note| ClipNote {
            dt: quantize_time(note.time - start),
            lane: note.lane,
            kind: note.kind,
            duration: note.duration,
            speed_multiplier: note.speed_multiplier,
        })
        .collect();
    Some(ClipboardData { keys, notes })
}

struct Placed {
    command: Option<Command>,
    ids: Vec<String>,
    clamped: usize,
    skipped: usize,
}

/// The clipboard's notes with the earliest at `at`. Lanes clamp; a note on a taken place is skipped.
fn place_clip(ctx: &EditContext, clip: &ClipboardData, at: f64, mirrored: bool, label: &str) -> Placed {
    let keys = ctx.keys.max(1);
    let mut clamped = 0;
    let mut built = Vec::new();
    for copied in &clip.notes {
        let lane = clamp_lane(copied.lane, keys);
        if lane != copied.lane {
            clamped += 1;
        }
        built.push(EditorNote {
            id: new_note_id(),
            time: quantize_time(at + copied.dt).max(0.0),
            kind: copied.kind,
            lane: if mirrored { keys - 1 - lane } else { lane },
            duration: copied.duration,
            speed_multiplier: copied.speed_multiplier,
            selected: false,
            auto: false,
        });
    }
    let from = tier_index(ctx.difficulty);
    let to = if ctx.nesting == NestingMode::Cascade { TIER_ORDER.len() } else { from + 1 };
    let (mut commands, mut ids, mut skipped) = (Vec::new(), Vec::new(), 0);
    for &tier in &TIER_ORDER[from..to] {
        let mut occupied: BTreeSet<_> = ctx.charts[tier].notes.iter().map(note_key).collect();
        let mut added = Vec::new();
        for note in &built {
            if !occupied.insert(note_key(note)) {
                continue;
            }
            // A fresh id for each tier.
            added.push(if tier == ctx.difficulty {
                note.clone()
            } else {
                EditorNote { id: new_note_id(), ..note.clone() }
            });
        }
        if tier == ctx.difficulty {
            skipped = built.len() - added.len();
            ids = added.iter().map(|n| n.id.clone()).collect();
        }
        if !added.is_empty() {
            commands.push(paste_notes(tier, added, label));
        }
    }
    Placed { command: bundle(label, commands), ids, clamped, skipped }
}

fn snapped_playhead(ctx: &EditContext) -> f64 {
    if ctx.snap_enabled { snap_time(ctx.playhead, ctx.snap, ctx.timing_points) } else { ctx.playhead }
}

/// At the playhead, snapped when snap is on.
pub fn paste_at(ctx: &EditContext, clip: Option<&ClipboardData>, mirrored: bool) -> Outcome {
    let Some(clip) = clip.filter(|c| !c.notes.is_empty()) else { return only(ClipboardResult::ClipboardEmpty) };
    let label = if mirrored { "Paste mirrored" } else { "Paste" };
    let Placed { command, ids, clamped, skipped } = place_clip(ctx, clip, snapped_playhead(ctx), mirrored, label);
    let result = ClipboardResult::Pasted { count: ids.len(), clamped, skipped, mirrored };
    Outcome { command, result, select: Some(ids) }
}

/// One measure after `time`, walking beats.
pub fn measure_after(time: f64, points: &[TimingPoint]) -> f64 {
    time_at_beat(beat_at(time, points) + meter_at(time, points), points) - time
}

fn earliest(notes: &[EditorNote]) -> f64 {
    notes.iter().fold(f64::INFINITY, |min, n| min.min(n.time))
}

pub fn duplicate_selection(ctx: &EditContext) -> Outcome {
    let selection = selected(ctx);
    let Some(clip) = copy_selection(&selection, ctx.keys) else { return only(ClipboardResult::NothingSelected) };
    let start = earliest(&selection);
    let at = quantize_time(start + measure_after(start, ctx.timing_points));
    let Placed { command, ids, clamped, skipped } = place_clip(ctx, &clip, at, false, "Duplicate");
    let result = ClipboardResult::Duplicated { count: ids.len(), clamped, skipped };
    Outcome { command, result, select: Some(ids) }
}

/// Copy and delete; the clipboard is None when nothing was selected.
pub fn cut_selection(ctx: &EditContext) -> (Outcome, Option<ClipboardData>) {
    let selection = selected(ctx);
    let Some(clipboard) = copy_selection(&selection, ctx.keys) else {
        return (only(ClipboardResult::NothingSelected), None);
    };
    let command = nested_delete(ctx.nesting, ctx.charts, ctx.difficulty, &selection);
    let result = ClipboardResult::Cut { count: selection.len() };
    (Outcome { command, result, select: None }, Some(clipboard))
}

/// Changed and collided notes of the open tier.
#[derive(Default)]
struct Summary {
    changed: usize,
    collided: usize,
}

/// `transform` on the selection, and on its twins in the other tiers under the cascade. A note that would land on one
/// that stays is dropped (`merge`) or left where it was.
fn rewrite_selection(
    ctx: &EditContext,
    kind: CommandKind,
    label: &str,
    selection: &[EditorNote],
    transform: impl Fn(&EditorNote) -> EditorNote,
    merge: bool,
) -> (Option<Command>, Summary) {
    let selected_keys: BTreeSet<_> = selection.iter().map(note_key).collect();
    let mut commands = Vec::new();
    let mut summary = Summary::default();
    let tiers: &[Difficulty] =
        if ctx.nesting == NestingMode::Cascade { &TIER_ORDER } else { std::slice::from_ref(&ctx.difficulty) };
    for &tier in tiers {
        let chart = &ctx.charts[tier];
        let targets = if tier == ctx.difficulty {
            by_time(selection)
        } else {
            chart.notes.iter().filter(|n| selected_keys.contains(&note_key(n))).cloned().collect()
        };
        if targets.is_empty() {
            continue;
        }
        let target_ids: BTreeSet<&str> = targets.iter().map(|n| n.id.as_str()).collect();
        let mut occupied: BTreeSet<_> =
            chart.notes.iter().filter(|n| !target_ids.contains(n.id.as_str())).map(note_key).collect();
        let (mut before, mut after, mut moving) = (Vec::new(), Vec::new(), Vec::new());
        let (mut changed, mut collided) = (0, 0);
        // Notes that do not move take their place first.
        for note in &targets {
            let next = transform(note);
            if next.time == note.time && next.lane == note.lane && next.duration == note.duration {
                occupied.insert(note_key(note));
            } else {
                moving.push((note, next));
            }
        }
        for (note, next) in moving {
            let key = note_key(&next);
            if occupied.contains(&key) {
                collided += 1;
                if merge {
                    before.push(note.clone()); // merged away: in `before`, not in `after`
                } else {
                    occupied.insert(note_key(note));
                }
                continue;
            }
            occupied.insert(key);
            before.push(note.clone());
            after.push(next);
            changed += 1;
        }
        if tier == ctx.difficulty {
            summary = Summary { changed, collided };
        }
        if !before.is_empty() {
            commands.push(rewrite_notes(kind, label, tier, before, after));
        }
    }
    (bundle(label, commands), summary)
}

/// Lane `l` becomes `keys - 1 - l`.
pub fn mirror_lanes(ctx: &EditContext) -> Outcome {
    let selection = selected(ctx);
    if selection.is_empty() {
        return only(ClipboardResult::NothingSelected);
    }
    let keys = ctx.keys.max(1);
    let flip =
        |note: &EditorNote| EditorNote { lane: keys - 1 - clamp_lane(note.lane, keys), auto: false, ..note.clone() };
    let (command, summary) = rewrite_selection(ctx, CommandKind::Mirror, "Mirror notes", &selection, flip, false);
    if command.is_none() {
        return only(ClipboardResult::NothingChanged);
    }
    let result = ClipboardResult::Mirrored { count: summary.changed, skipped: summary.collided };
    Outcome { command, result, select: None }
}

/// Each selected note's time, and a hold's tail, to the snap division.
pub fn quantize_selection(ctx: &EditContext) -> Outcome {
    let selection = selected(ctx);
    if selection.is_empty() {
        return only(ClipboardResult::NothingSelected);
    }
    let points = ctx.timing_points;
    let snap = |note: &EditorNote| {
        let time = quantize_time(snap_time(note.time, ctx.snap, points)).max(0.0);
        let mut next = EditorNote { time, auto: false, ..note.clone() };
        if let Some(duration) = note.duration.filter(|d| *d > 0.0) {
            let tail = quantize_time(snap_time(note.time + duration, ctx.snap, points));
            // A hold's tail stays at least one unit out.
            next.duration =
                Some(quantize_time(if tail > time { tail - time } else { snap_step_seconds(time, ctx.snap, points) }));
        }
        next
    };
    let (command, summary) = rewrite_selection(ctx, CommandKind::Quantize, "Quantize notes", &selection, snap, true);
    if command.is_none() {
        return only(ClipboardResult::NothingChanged);
    }
    let result = ClipboardResult::Quantized {
        count: summary.changed + summary.collided,
        merged: summary.collided,
        division: ctx.snap,
    };
    Outcome { command, result, select: None }
}

/// Stretches the selection about its first note, 50 to 200 %.
pub fn scale_selection(ctx: &EditContext, percent: f64) -> Outcome {
    let selection = selected(ctx);
    if selection.is_empty() {
        return only(ClipboardResult::NothingSelected);
    }
    let percent = round(percent.clamp(SCALE_MIN_PERCENT, SCALE_MAX_PERCENT));
    let factor = percent / 100.0;
    let start = earliest(&selection);
    let scale = |note: &EditorNote| EditorNote {
        time: quantize_time(start + (note.time - start) * factor).max(0.0),
        duration: note.duration.map(|d| quantize_time(d * factor)),
        auto: false,
        ..note.clone()
    };
    let (command, summary) = rewrite_selection(ctx, CommandKind::Scale, "Scale timing", &selection, scale, true);
    if command.is_none() {
        return only(ClipboardResult::NothingChanged);
    }
    let result =
        ClipboardResult::Scaled { count: summary.changed + summary.collided, merged: summary.collided, percent };
    Outcome { command, result, select: None }
}

trait Timed: Copy {
    fn time(&self) -> f64;
    fn at(self, time: f64) -> Self;
}

macro_rules! timed {
    ($($point:ty),*) => {$(impl Timed for $point {
        fn time(&self) -> f64 {
            self.time
        }
        fn at(self, time: f64) -> Self {
            Self { time, ..self }
        }
    })*};
}
timed!(TimingPoint, SvPoint);

/// The points after the cut moved by `delta`. Of those inside a removed span, the last moves to the cut.
fn shift_points<P: Timed>(points: &[P], at: f64, delta: f64, protect_first: bool) -> Vec<P> {
    let cut = at - TIME_EPSILON;
    let end = if delta < 0.0 { at - delta } else { at };
    let mut out = Vec::new();
    let mut last_in_span = None;
    for (index, &point) in points.iter().enumerate() {
        if (protect_first && index == 0) || point.time() < cut {
            out.push(point);
        } else if delta < 0.0 && point.time() < end - TIME_EPSILON {
            last_in_span = Some(point);
        } else {
            out.push(point.at(quantize_time(point.time() + delta)));
        }
    }
    if let Some(point) = last_in_span {
        let moved = point.at(quantize_time(at));
        if !out.iter().any(|p| (p.time() - moved.time()).abs() < TIME_EPSILON) {
            out.push(moved);
        }
    }
    out.sort_by(|a, b| a.time().partial_cmp(&b.time()).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn shift_outcome(ctx: &EditContext, insert: bool) -> Outcome {
    let at = snapped_playhead(ctx);
    let unit = snap_step_seconds(at, ctx.snap, ctx.timing_points);
    let delta = if insert { unit } else { -unit };
    let cut = at - TIME_EPSILON;
    let end = at + unit;
    let (mut moved, mut deleted) = (0, 0);
    let mut tails = Vec::new();
    for difficulty in TIER_ORDER {
        let notes = &ctx.charts[difficulty].notes;
        let before = notes[first_index_at_or_after(notes, cut)..].to_vec();
        let mut after = Vec::new();
        for note in &before {
            if !insert && note.time < end - TIME_EPSILON {
                deleted += 1;
                continue;
            }
            after.push(EditorNote { time: quantize_time(note.time + delta).max(0.0), ..note.clone() });
            moved += 1;
        }
        tails.push(Tail { difficulty, before, after });
    }
    let before = TimingMap { timing_points: ctx.timing_points.to_vec(), sv_points: ctx.sv_points.to_vec() };
    let after = TimingMap {
        timing_points: shift_points(ctx.timing_points, at, delta, true),
        sv_points: shift_points(ctx.sv_points, at, delta, false),
    };
    if moved == 0 && deleted == 0 && before == after {
        return only(ClipboardResult::NothingChanged);
    }
    let label = if insert { "Insert time" } else { "Remove time" };
    let command = Some(shift_time(label, at, tails, before, after));
    let result = if insert {
        ClipboardResult::Inserted { at, division: ctx.snap, moved }
    } else {
        ClipboardResult::Removed { at, division: ctx.snap, moved, deleted }
    };
    Outcome { command, result, select: None }
}

/// Everything from the playhead on moves later by one snap unit, on every difficulty.
pub fn insert_time(ctx: &EditContext) -> Outcome {
    shift_outcome(ctx, true)
}

/// One snap unit at the playhead goes, and the gap closes, on every difficulty.
pub fn remove_time(ctx: &EditContext) -> Outcome {
    shift_outcome(ctx, false)
}
