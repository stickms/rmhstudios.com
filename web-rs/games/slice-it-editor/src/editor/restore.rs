//! Bringing a version back (`restore.ts`): an edit like any other, saved by the ordinary write.

use std::collections::BTreeMap;
use std::rc::Rc;

use super::commands::{Command, restore_notes, sort_notes};
use super::generate::{DifficultyPlan, diff_notes};
use super::types::{Difficulty, EditorNote, Slice, to_editor_notes, to_slice};

/// The stored list as editor notes. A note still in the chart keeps its `auto`; another is the author's.
pub fn notes_from_version(current: &[EditorNote], stored: &[Slice]) -> Vec<EditorNote> {
    let auto: BTreeMap<&str, bool> = current.iter().map(|n| (n.id.as_str(), n.auto)).collect();
    let mut notes = to_editor_notes(stored, false);
    for note in &mut notes {
        note.auto = auto.get(note.id.as_str()).copied().unwrap_or(false);
    }
    sort_notes(notes)
}

/// The same on the wire, in order.
pub fn same_notes(a: &[EditorNote], b: &[EditorNote]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| to_slice(a) == to_slice(b))
}

/// None when the version already is the chart.
pub fn restore_version_command(
    difficulty: Difficulty,
    current: &[EditorNote],
    stored: &[Slice],
    label: &str,
) -> Option<Command> {
    let next = notes_from_version(current, stored);
    if same_notes(&sort_notes(current.to_vec()), &next) {
        return None;
    }
    Some(restore_notes(difficulty, current.to_vec(), next, label))
}

/// What Preview draws.
pub fn version_preview_plan(difficulty: Difficulty, current: &[EditorNote], stored: &[Slice]) -> DifficultyPlan {
    let next = notes_from_version(current, stored);
    let (added, removed) = diff_notes(current, &next);
    let kept_authored = next.iter().filter(|n| !n.auto).count();
    DifficultyPlan { difficulty, next: Rc::new(next), added, removed, kept_authored }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VersionGroup<T> {
    /// `YYYY-MM-DD` in the member's zone.
    pub day: String,
    pub items: Vec<T>,
}

/// A newest-first list by day, order kept. `day_of` is the page's: a row's date in the member's zone (UTC for an
/// unknown one), which needs the browser's `Intl`.
pub fn group_versions_by_day<T: Clone>(rows: &[T], day_of: impl Fn(&T) -> String) -> Vec<VersionGroup<T>> {
    let mut groups: Vec<VersionGroup<T>> = Vec::new();
    for row in rows {
        let day = day_of(row);
        match groups.last_mut() {
            Some(last) if last.day == day => last.items.push(row.clone()),
            _ => groups.push(VersionGroup { day, items: vec![row.clone()] }),
        }
    }
    groups
}
