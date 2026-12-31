//! Easy ⊆ Normal ⊆ Hard ⊆ Expert (`nesting.ts`).

use std::collections::BTreeSet;

use serde::Serialize;

use super::commands::{Command, bundle, delete_notes, move_notes, place_note};
use super::types::{Charts, DIFFICULTIES, Difficulty, EditorNote, NestingMode};
use super::uuid::new_note_id;
use crate::engine::beatmap::math::round;

pub const TIER_ORDER: [Difficulty; 4] = DIFFICULTIES;

/// Where a tier is in [`TIER_ORDER`].
pub(super) fn tier_index(difficulty: Difficulty) -> usize {
    difficulty as usize
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NestingViolation {
    pub difficulty: Difficulty,
    pub note_id: String,
    pub time: f64,
    pub missing_from: Difficulty,
}

/// The same time, to 1 ms, and the same lane: the same note in any tier.
pub type NoteKey = (i64, i32);

pub fn note_key(note: &EditorNote) -> NoteKey {
    (round(note.time * 1000.0) as i64, note.lane)
}

fn keys_of(notes: &[EditorNote]) -> BTreeSet<NoteKey> {
    notes.iter().map(note_key).collect()
}

pub fn check_nesting(charts: &Charts) -> Vec<NestingViolation> {
    let mut violations = Vec::new();
    for pair in TIER_ORDER.windows(2) {
        let higher = keys_of(&charts[pair[1]].notes);
        for note in charts[pair[0]].notes.iter().filter(|n| !higher.contains(&note_key(n))) {
            violations.push(NestingViolation {
                difficulty: pair[0],
                note_id: note.id.clone(),
                time: note.time,
                missing_from: pair[1],
            });
        }
    }
    violations
}

/// How many on each tier, in [`TIER_ORDER`].
pub fn violations_by_tier(violations: &[NestingViolation]) -> [usize; 4] {
    let mut counts = [0; 4];
    for violation in violations {
        counts[tier_index(violation.difficulty)] += 1;
    }
    counts
}

/// The placement, up through the tiers above that lack it.
pub fn cascade_place(charts: &Charts, difficulty: Difficulty, note: &EditorNote) -> Vec<Command> {
    let key = note_key(note);
    let mut commands = Vec::new();
    for &tier in &TIER_ORDER[tier_index(difficulty)..] {
        if tier != difficulty && charts[tier].notes.iter().any(|n| note_key(n) == key) {
            continue;
        }
        // A fresh id for each tier: the lists are independent.
        let copy = if tier == difficulty { note.clone() } else { EditorNote { id: new_note_id(), ..note.clone() } };
        commands.push(place_note(tier, copy));
    }
    commands
}

fn twins(charts: &Charts, tier: Difficulty, keys: &BTreeSet<NoteKey>) -> Vec<EditorNote> {
    charts[tier].notes.iter().filter(|n| keys.contains(&note_key(n))).cloned().collect()
}

/// The deletion, down through the tiers below.
pub fn cascade_delete(charts: &Charts, difficulty: Difficulty, notes: &[EditorNote]) -> Vec<Command> {
    let keys = keys_of(notes);
    let mut commands = Vec::new();
    for &tier in &TIER_ORDER[..=tier_index(difficulty)] {
        let doomed = if tier == difficulty { notes.to_vec() } else { twins(charts, tier, &keys) };
        if !doomed.is_empty() {
            commands.push(delete_notes(tier, &doomed));
        }
    }
    commands
}

/// The move, on every tier that has the note.
pub fn cascade_move(
    charts: &Charts,
    difficulty: Difficulty,
    notes: &[EditorNote],
    delta_time: f64,
    delta_lane: i32,
    keys: i32,
) -> Vec<Command> {
    let wanted = keys_of(notes);
    let mut commands = Vec::new();
    for tier in TIER_ORDER {
        let targets = if tier == difficulty { notes.to_vec() } else { twins(charts, tier, &wanted) };
        if !targets.is_empty() {
            commands.push(move_notes(tier, &targets, delta_time, delta_lane, keys));
        }
    }
    commands
}

pub fn nested_place(mode: NestingMode, charts: &Charts, difficulty: Difficulty, note: EditorNote) -> Option<Command> {
    if mode != NestingMode::Cascade {
        return Some(place_note(difficulty, note));
    }
    bundle("Place note (nested)", cascade_place(charts, difficulty, &note))
}

pub fn nested_delete(
    mode: NestingMode,
    charts: &Charts,
    difficulty: Difficulty,
    notes: &[EditorNote],
) -> Option<Command> {
    if notes.is_empty() {
        return None;
    }
    if mode != NestingMode::Cascade {
        return Some(delete_notes(difficulty, notes));
    }
    bundle("Delete notes (nested)", cascade_delete(charts, difficulty, notes))
}

pub fn nested_move(
    mode: NestingMode,
    charts: &Charts,
    difficulty: Difficulty,
    notes: &[EditorNote],
    delta_time: f64,
    delta_lane: i32,
    keys: i32,
) -> Option<Command> {
    if notes.is_empty() {
        return None;
    }
    if mode != NestingMode::Cascade {
        return Some(move_notes(difficulty, notes, delta_time, delta_lane, keys));
    }
    bundle("Move notes (nested)", cascade_move(charts, difficulty, notes, delta_time, delta_lane, keys))
}

/// Promotes every note a higher tier lacks into it. Never removes one.
pub fn repair_nesting(charts: &Charts) -> Option<Command> {
    let mut commands = Vec::new();
    let mut working = charts.clone();
    for pair in TIER_ORDER.windows(2) {
        let lower = working[pair[0]].notes.clone();
        let mut higher = keys_of(&working[pair[1]].notes);
        for note in lower.iter() {
            if higher.contains(&note_key(note)) {
                continue;
            }
            let command = place_note(pair[1], EditorNote { id: new_note_id(), ..note.clone() });
            working = command.apply(&working);
            commands.push(command);
            higher.insert(note_key(note));
        }
    }
    bundle("Repair nesting", commands)
}
