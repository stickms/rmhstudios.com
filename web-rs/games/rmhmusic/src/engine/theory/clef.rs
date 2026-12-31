//! `theory/clef.ts`: where a natural note sits on a treble or a bass staff.

use crate::engine::learn::staff::{TOP_LINE_STEP, staff_step};

kit::names!(Clef { Treble = "treble", Bass = "bass" });

impl Clef {
    pub fn parse(word: &str) -> Option<Self> {
        [Self::Treble, Self::Bass].into_iter().find(|clef| clef.word() == word)
    }
}

/// Diatonic steps above the clef's bottom line (treble E4, bass G2); negative below the staff.
pub fn clef_step(clef: Clef, midi: i32) -> i32 {
    let bottom = match clef {
        Clef::Treble => 64,
        Clef::Bass => 43,
    };
    staff_step(midi) - staff_step(bottom)
}

pub const MAX_LEDGER_STEPS: usize = 20;

/// The even steps that need a ledger line to reach `step`.
pub fn ledger_steps(step: i32) -> Vec<i32> {
    let mut lines = Vec::new();
    let mut s = -2;
    while s >= step && lines.len() < MAX_LEDGER_STEPS {
        lines.push(s);
        s -= 2;
    }
    let mut s = TOP_LINE_STEP + 2;
    while s <= step && lines.len() < MAX_LEDGER_STEPS {
        lines.push(s);
        s += 2;
    }
    lines
}

/// Letter of each pitch class, a sharp keeping the natural below it.
const LETTERS: [char; 12] = ['C', 'C', 'D', 'D', 'E', 'F', 'F', 'G', 'G', 'A', 'A', 'B'];

pub fn note_letter(midi: i32) -> char {
    LETTERS[midi.rem_euclid(12) as usize]
}
