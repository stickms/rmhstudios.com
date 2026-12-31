//! `gen/ledger.ts`: what happened, carried forward.

use super::world::*;
use crate::engine::json::number;

const RECENT_KEEP: usize = 4;

/// An entry from a chapter's own shape.
pub fn fallback_entry(world: &World, chapter: &GenChapter) -> LedgerEntry {
    let mut present: Vec<&String> = Vec::new();
    for id in chapter.scenes.iter().flat_map(|s| &s.characters_present) {
        if !present.contains(&id) {
            present.push(id);
        }
    }
    let names: Vec<&str> = present
        .iter()
        .filter_map(|id| world.character(id))
        .map(|c| c.name.as_str())
        .filter(|name| !name.is_empty())
        .collect();
    let n = number(chapter.index + 1.0);
    let featured = names.join(", ");
    let featured = if featured.is_empty() { "the cast" } else { &featured };
    LedgerEntry {
        index: chapter.index,
        summary: ["Chapter ", &n, " \"", &chapter.title, "\": ", &chapter.emotional_goal, ". Featured ", featured, "."]
            .concat(),
        relationship_shifts: names.iter().map(|name| ["Time spent with ", name, "."].concat()).collect(),
        facts: vec![["Chapter ", &n, " reached \"", &chapter.emotional_goal, "\"."].concat()],
        ..Default::default()
    }
}

/// What came before, in one line, and the newest entries as they are.
pub fn compact(entries: &[LedgerEntry], keep: usize) -> (String, &[LedgerEntry]) {
    if entries.len() <= keep {
        return (String::new(), entries);
    }
    let (older, recent) = entries.split_at(entries.len() - keep);
    let digest =
        older.iter().map(|e| ["Ch", &number(e.index + 1.0), ": ", &e.summary].concat()).collect::<Vec<_>>().join(" ");
    (digest, recent)
}

/// The ledger as a block of a prompt. Empty with no history.
pub fn render(entries: &[LedgerEntry]) -> String {
    if entries.is_empty() {
        return String::new();
    }
    let (digest, recent) = compact(entries, RECENT_KEEP);
    let recent = recent
        .iter()
        .map(|e| {
            let mut parts = vec![["Ch", &number(e.index + 1.0), ": ", &e.summary].concat()];
            for (head, list) in [
                ("Revealed: ", &e.revealed),
                ("Open threads: ", &e.threads_opened),
                ("Closed: ", &e.threads_closed),
                ("Relationships: ", &e.relationship_shifts),
                ("Facts: ", &e.facts),
            ] {
                if !list.is_empty() {
                    parts.push([head, &list.join("; "), "."].concat());
                }
            }
            parts.join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let earlier = if digest.is_empty() { String::new() } else { ["Earlier: ", &digest, "\n"].concat() };
    ["STORY SO FAR (honor this continuity — do not contradict it):\n", &earlier, &recent].concat()
}
