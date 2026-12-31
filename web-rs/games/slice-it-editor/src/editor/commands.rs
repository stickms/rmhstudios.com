//! Every change to the notes as a command that can be taken back (`commands.ts`).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use super::types::{Charts, Difficulty, EditorNote, SliceType, SvPoint, TimingPoint};
use crate::engine::beatmap::math::round;

kit::names!(CommandKind {
    Place = "place",
    Delete = "delete",
    Move = "move",
    Retype = "retype",
    SetDuration = "set-duration",
    Composite = "composite",
    Generate = "generate",
    Paste = "paste",
    Mirror = "mirror",
    Quantize = "quantize",
    Scale = "scale",
    ShiftTime = "shift-time",
    Restore = "restore",
});

/// The song's timing map.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TimingMap {
    pub timing_points: Vec<TimingPoint>,
    pub sv_points: Vec<SvPoint>,
}

/// What one difficulty had and has from the cut on (`shift_time`).
#[derive(Clone, Debug, PartialEq)]
pub struct Tail {
    pub difficulty: Difficulty,
    pub before: Vec<EditorNote>,
    pub after: Vec<EditorNote>,
}

#[derive(Clone, Debug, PartialEq)]
enum Op {
    Place(Difficulty, EditorNote),
    Delete {
        difficulty: Difficulty,
        restored: Vec<EditorNote>,
    },
    Move {
        difficulty: Difficulty,
        originals: Vec<EditorNote>,
        delta_time: f64,
        delta_lane: i32,
        keys: i32,
    },
    /// Notes changed for others of the same ids.
    Replace {
        difficulty: Difficulty,
        originals: Vec<EditorNote>,
        next: Vec<EditorNote>,
    },
    /// The whole list.
    Set {
        difficulty: Difficulty,
        previous: Vec<EditorNote>,
        next: Vec<EditorNote>,
    },
    Paste {
        difficulty: Difficulty,
        fresh: Vec<EditorNote>,
    },
    /// Notes changed, or merged away.
    Rewrite {
        difficulty: Difficulty,
        originals: Vec<EditorNote>,
        next: Vec<EditorNote>,
    },
    Shift {
        at: f64,
        tails: Vec<Tail>,
        before: TimingMap,
        after: TimingMap,
    },
    Composite(Vec<Command>),
}

/// One step of the history.
#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub kind: CommandKind,
    /// For debugging: the page translates its own words.
    pub label: String,
    op: Op,
}

/// The order a note list is always in: time, then lane, then id.
pub fn compare_notes(a: &EditorNote, b: &EditorNote) -> Ordering {
    a.time
        .partial_cmp(&b.time)
        .unwrap_or(Ordering::Equal)
        .then_with(|| a.lane.cmp(&b.lane))
        .then_with(|| a.id.cmp(&b.id))
}

/// Index of the first note that does not sort before `note`.
pub fn lower_bound(notes: &[EditorNote], note: &EditorNote) -> usize {
    notes.partition_point(|n| compare_notes(n, note) == Ordering::Less)
}

pub fn insert_sorted(notes: &[EditorNote], note: &EditorNote) -> Vec<EditorNote> {
    let mut out = notes.to_vec();
    out.insert(lower_bound(notes, note), note.clone());
    out
}

pub fn sort_notes(mut notes: Vec<EditorNote>) -> Vec<EditorNote> {
    notes.sort_by(compare_notes);
    notes
}

pub fn with_notes(
    charts: &Charts,
    difficulty: Difficulty,
    update: impl FnOnce(&[EditorNote]) -> Vec<EditorNote>,
) -> Charts {
    let mut out = charts.clone();
    let chart = &mut out[difficulty];
    chart.notes = Rc::new(update(&chart.notes));
    chart.dirty = true;
    out
}

/// Lane moves clamp, never wrap.
pub fn clamp_lane(lane: i32, keys: i32) -> i32 {
    lane.min(keys.max(1) - 1).max(0)
}

/// Note times are kept to the microsecond.
pub fn quantize_time(seconds: f64) -> f64 {
    round(seconds * 1e6) / 1e6
}

fn command(kind: CommandKind, label: impl Into<String>, op: Op) -> Command {
    Command { kind, label: label.into(), op }
}

pub fn place_note(difficulty: Difficulty, note: EditorNote) -> Command {
    command(CommandKind::Place, "Place note", Op::Place(difficulty, note))
}

fn counted(one: &str, many: &str, count: usize) -> String {
    if count == 1 { one.to_owned() } else { format!("{many} {count} notes") }
}

pub fn delete_notes(difficulty: Difficulty, removed: &[EditorNote]) -> Command {
    let label = counted("Delete note", "Delete", removed.len());
    command(CommandKind::Delete, label, Op::Delete { difficulty, restored: removed.to_vec() })
}

/// Moves notes by a time and lane delta. `before` is the notes exactly as they were.
pub fn move_notes(
    difficulty: Difficulty,
    before: &[EditorNote],
    delta_time: f64,
    delta_lane: i32,
    keys: i32,
) -> Command {
    let label = counted("Move note", "Move", before.len());
    let op = Op::Move { difficulty, originals: before.to_vec(), delta_time, delta_lane, keys };
    command(CommandKind::Move, label, op)
}

pub fn retype_notes(difficulty: Difficulty, before: &[EditorNote], kind: SliceType) -> Command {
    let next = before
        .iter()
        .map(|n| EditorNote {
            kind,
            // A type that has no duration must not keep one.
            duration: (kind == SliceType::Long).then(|| n.duration.unwrap_or(0.25)),
            speed_multiplier: (kind == SliceType::Speed).then(|| n.speed_multiplier.unwrap_or(1.5)),
            auto: false,
            ..n.clone()
        })
        .collect();
    let label = format!("Set type to {}", kind.word());
    command(CommandKind::Retype, label, Op::Replace { difficulty, originals: before.to_vec(), next })
}

pub fn set_duration(difficulty: Difficulty, before: &[EditorNote], duration: f64) -> Command {
    let next = before
        .iter()
        .map(|n| EditorNote { duration: Some(quantize_time(duration).max(0.0)), auto: false, ..n.clone() })
        .collect();
    let op = Op::Replace { difficulty, originals: before.to_vec(), next };
    command(CommandKind::SetDuration, "Set hold length", op)
}

/// Swaps a difficulty's whole list: what Apply in the generator's panel commits.
pub fn replace_chart_notes(
    difficulty: Difficulty,
    before: &[EditorNote],
    after: &[EditorNote],
    label: &str,
) -> Command {
    let op = Op::Set { difficulty, previous: before.to_vec(), next: after.to_vec() };
    command(CommandKind::Generate, label, op)
}

/// A version brought back (`restore.rs`).
pub(super) fn restore_notes(
    difficulty: Difficulty,
    previous: Vec<EditorNote>,
    next: Vec<EditorNote>,
    label: &str,
) -> Command {
    command(CommandKind::Restore, label, Op::Set { difficulty, previous, next })
}

/// Several commands as one step.
pub fn composite(label: &str, commands: Vec<Command>) -> Command {
    command(CommandKind::Composite, label, Op::Composite(commands))
}

/// One step of a list, without a wrapper around a single command.
pub fn bundle(label: &str, mut commands: Vec<Command>) -> Option<Command> {
    match commands.len() {
        0 | 1 => commands.pop(),
        _ => Some(composite(label, commands)),
    }
}

fn merge_sorted(a: &[EditorNote], b: &[EditorNote]) -> Vec<EditorNote> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if compare_notes(&a[i], &b[j]) != Ordering::Greater {
            out.push(a[i].clone());
            i += 1;
        } else {
            out.push(b[j].clone());
            j += 1;
        }
    }
    out.extend_from_slice(&a[i..]);
    out.extend_from_slice(&b[j..]);
    out
}

/// Adds notes in one step: paste and duplicate.
pub fn paste_notes(difficulty: Difficulty, added: Vec<EditorNote>, label: &str) -> Command {
    command(CommandKind::Paste, label, Op::Paste { difficulty, fresh: sort_notes(added) })
}

/// Every note in `before` is replaced by its entry in `after` (same id), or removed when it has none. `kind` is
/// `Mirror`, `Quantize` or `Scale`.
pub fn rewrite_notes(
    kind: CommandKind,
    label: &str,
    difficulty: Difficulty,
    before: Vec<EditorNote>,
    after: Vec<EditorNote>,
) -> Command {
    command(kind, label, Op::Rewrite { difficulty, originals: before, next: after })
}

/// Notes within this of the cut are on it.
pub const TIME_EPSILON: f64 = 1e-6;

/// Index of the first note at or after `time`.
pub fn first_index_at_or_after(notes: &[EditorNote], time: f64) -> usize {
    notes.partition_point(|n| n.time < time)
}

/// Insert or remove time, on every difficulty and the timing map, as one command.
pub fn shift_time(label: &str, at: f64, tails: Vec<Tail>, before: TimingMap, after: TimingMap) -> Command {
    command(CommandKind::ShiftTime, label, Op::Shift { at, tails, before, after })
}

fn moved(originals: &[EditorNote], delta_time: f64, delta_lane: i32, keys: i32) -> Vec<EditorNote> {
    originals
        .iter()
        .map(|n| EditorNote {
            time: quantize_time(n.time + delta_time).max(0.0),
            lane: clamp_lane(n.lane + delta_lane, keys),
            auto: false,
            ..n.clone()
        })
        .collect()
}

/// `to` in the place of the notes of the same ids, in order.
fn swap(notes: &[EditorNote], to: &[EditorNote]) -> Vec<EditorNote> {
    let by_id: BTreeMap<&str, &EditorNote> = to.iter().map(|n| (n.id.as_str(), n)).collect();
    sort_notes(notes.iter().map(|n| (*by_id.get(n.id.as_str()).unwrap_or(&n)).clone()).collect())
}

fn ids(notes: &[EditorNote]) -> BTreeSet<&str> {
    notes.iter().map(|n| n.id.as_str()).collect()
}

fn without(notes: &[EditorNote], gone: &BTreeSet<&str>) -> Vec<EditorNote> {
    notes.iter().filter(|n| !gone.contains(n.id.as_str())).cloned().collect()
}

impl Command {
    pub fn apply(&self, charts: &Charts) -> Charts {
        self.run(charts, true)
    }

    pub fn invert(&self, charts: &Charts) -> Charts {
        self.run(charts, false)
    }

    fn run(&self, charts: &Charts, forward: bool) -> Charts {
        match &self.op {
            Op::Place(difficulty, note) => with_notes(charts, *difficulty, |notes| {
                if forward {
                    insert_sorted(notes, note)
                } else {
                    notes.iter().filter(|n| n.id != note.id).cloned().collect()
                }
            }),
            Op::Delete { difficulty, restored } => with_notes(charts, *difficulty, |notes| {
                let mut left = without(notes, &ids(restored));
                if forward {
                    return left;
                }
                left.extend_from_slice(restored);
                sort_notes(left)
            }),
            Op::Move { difficulty, originals, delta_time, delta_lane, keys } => {
                with_notes(charts, *difficulty, |notes| {
                    if forward {
                        swap(notes, &moved(originals, *delta_time, *delta_lane, *keys))
                    } else {
                        swap(notes, originals)
                    }
                })
            }
            Op::Replace { difficulty, originals, next } => {
                with_notes(charts, *difficulty, |notes| swap(notes, if forward { next } else { originals }))
            }
            Op::Set { difficulty, previous, next } => {
                with_notes(charts, *difficulty, |_| if forward { next.clone() } else { previous.clone() })
            }
            Op::Paste { difficulty, fresh } => with_notes(charts, *difficulty, |notes| {
                if forward { merge_sorted(notes, fresh) } else { without(notes, &ids(fresh)) }
            }),
            Op::Rewrite { difficulty, originals, next } => with_notes(charts, *difficulty, |notes| {
                let mut left = without(notes, &ids(originals));
                left.extend_from_slice(if forward { next } else { originals });
                sort_notes(left)
            }),
            Op::Shift { at, tails, .. } => {
                let cut = at - TIME_EPSILON;
                let mut out = charts.clone();
                for tail in tails {
                    let chart = &mut out[tail.difficulty];
                    let mut notes = chart.notes[..first_index_at_or_after(&chart.notes, cut)].to_vec();
                    notes.extend_from_slice(if forward { &tail.after } else { &tail.before });
                    chart.notes = Rc::new(notes);
                    // The timing map is stored on every chart row.
                    chart.dirty = true;
                }
                out
            }
            Op::Composite(parts) => {
                if forward {
                    parts.iter().fold(charts.clone(), |all, part| part.apply(&all))
                } else {
                    parts.iter().rev().fold(charts.clone(), |all, part| part.invert(&all))
                }
            }
        }
    }

    /// The timing map after this step (`forward`) or before it: None for a command that does not touch it.
    pub fn timing(&self, forward: bool) -> Option<TimingMap> {
        match &self.op {
            Op::Shift { before, after, .. } => Some(if forward { after.clone() } else { before.clone() }),
            Op::Composite(parts) => {
                let mut timed = parts.iter().filter_map(|part| part.timing(forward));
                // Each replaces the map, so the last one run is what is left.
                if forward { timed.next_back() } else { timed.next() }
            }
            _ => None,
        }
    }

    /// One step for two of a drag: the previous move's start, and both deltas. None when they are not one gesture.
    pub fn merge_with(&self, previous: &Command) -> Option<Command> {
        let Op::Move { difficulty, originals, delta_time, delta_lane, keys } = &self.op else { return None };
        let Op::Move { difficulty: was, originals: start, delta_time: had_time, delta_lane: had_lane, .. } =
            &previous.op
        else {
            return None;
        };
        let mine = ids(originals);
        if was != difficulty || start.len() != mine.len() || !start.iter().all(|n| mine.contains(n.id.as_str())) {
            return None;
        }
        Some(move_notes(*difficulty, start, had_time + delta_time, had_lane + delta_lane, *keys))
    }
}
