//! `sprint/levels.ts`: the levels and the constants every run is measured by.

use serde::{Deserialize, Serialize};

use crate::engine::theory::clef::Clef;

/// What a prompt asks for: one note, one note with a sharp or flat, a triad, or notes in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Note,
    Accidental,
    Chord,
    Bar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LevelId {
    Note,
    NoteBoth,
    Accidental,
    Triad,
    Inversion,
    Bar,
}

#[derive(Clone, Copy, Debug)]
pub struct Level {
    pub id: LevelId,
    pub kind: Kind,
    /// The staves its prompts are drawn on.
    pub clefs: &'static [Clef],
}

const TREBLE: &[Clef] = &[Clef::Treble];
const BOTH: &[Clef] = &[Clef::Treble, Clef::Bass];

/// The levels, easiest first (the freeplay list and the daily order).
pub const LEVELS: [Level; 6] = [
    Level { id: LevelId::Note, kind: Kind::Note, clefs: TREBLE },
    Level { id: LevelId::NoteBoth, kind: Kind::Note, clefs: BOTH },
    Level { id: LevelId::Accidental, kind: Kind::Accidental, clefs: BOTH },
    Level { id: LevelId::Triad, kind: Kind::Chord, clefs: BOTH },
    Level { id: LevelId::Inversion, kind: Kind::Chord, clefs: BOTH },
    Level { id: LevelId::Bar, kind: Kind::Bar, clefs: BOTH },
];

impl LevelId {
    pub fn level(self) -> &'static Level {
        &LEVELS[self as usize]
    }
}

/// Par per kind, in ms: at or under it a prompt scores 100.
pub fn base_par_ms(kind: Kind) -> f64 {
    match kind {
        Kind::Note => 1200.0,
        Kind::Accidental => 1600.0,
        Kind::Chord => 2400.0,
        Kind::Bar => 2000.0,
    }
}

/// A bar's par grows by this much for every note after the first.
pub const BAR_NOTE_MS: f64 = 700.0;
/// At this multiple of par a right answer scores 0 (linear in between).
pub const ZERO_AT_PAR: f64 = 4.0;
/// Notes in a bar.
pub const BAR_NOTES: usize = 4;

/// The par of one prompt of `kind` with `notes` notes (only a bar's depends on it).
pub fn par_ms(kind: Kind, notes: usize) -> f64 {
    let base = base_par_ms(kind);
    if kind != Kind::Bar {
        return base;
    }
    base + BAR_NOTE_MS * notes.saturating_sub(1) as f64
}

/// Whether the microphone can answer this kind (one note at a time).
pub fn mic_allowed(kind: Kind) -> bool {
    kind != Kind::Chord
}

/// The steps (above the clef's bottom line) a prompt may use.
pub const MIN_STEP: i32 = -2;
pub const MAX_STEP: i32 = 10;

/// Prompts in a freeplay run.
pub const FREEPLAY_PROMPTS: usize = 20;

/// The daily challenge: these levels in order, this many prompts each.
pub const DAILY_LEVELS: [LevelId; 6] =
    [LevelId::Note, LevelId::NoteBoth, LevelId::Accidental, LevelId::Triad, LevelId::Inversion, LevelId::Bar];
pub const DAILY_PROMPTS_PER_LEVEL: usize = 5;
