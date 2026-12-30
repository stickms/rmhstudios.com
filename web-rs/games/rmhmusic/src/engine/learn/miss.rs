//! `learn/miss.ts`: what a wrong answer was, measured against the right one.

use super::staff::{is_sharp, staff_step};
use crate::engine::theory::clef::note_letter;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MissAnswer {
    Letter { letter: char, accidental: i32 },
    Midi { midi: i32 },
    PitchClass { pc: i32 },
}

/// The note with pitch class `pc` nearest `target` (a tie goes to the lower note).
fn nearest_with_pc(target: i32, pc: i32) -> i32 {
    let base = target - target.rem_euclid(12) + pc.rem_euclid(12);
    let mut best = base;
    for m in [base - 12, base + 12] {
        if (m - target).abs() < (best - target).abs() {
            best = m;
        }
    }
    best
}

/// The pitch an answer stands for.
pub fn played_midi(target: i32, answer: MissAnswer) -> Option<i32> {
    match answer {
        MissAnswer::Midi { midi } => Some(midi),
        MissAnswer::PitchClass { pc } => Some(nearest_with_pc(target, pc)),
        MissAnswer::Letter { letter, accidental } => {
            let pc = match letter {
                'C' => 0,
                'D' => 2,
                'E' => 4,
                'F' => 5,
                'G' => 7,
                'A' => 9,
                'B' => 11,
                _ => return None,
            };
            Some(nearest_with_pc(target, pc + accidental))
        }
    }
}

kit::names!(MissDirection { Above = "above", Below = "below", Level = "level" });

#[derive(Clone, Debug, PartialEq)]
pub struct Miss {
    pub midi: i32,
    pub written: i32,
    pub accidental: i32,
    pub name: String,
    pub steps: i32,
    pub direction: MissDirection,
    pub same_letter: bool,
    pub letter_only: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MissOptions {
    /// The natural the right note is written on.
    pub written: Option<i32>,
    /// How to spell a black key: -1 as a flat, else as a sharp.
    pub spell: Option<i32>,
}

/// "E4", "F♯4", "B♭3".
pub fn spelled_note_name(written: i32, accidental: i32) -> String {
    let octave = written.div_euclid(12) - 1;
    let mark = if accidental > 0 {
        "\u{266F}"
    } else if accidental < 0 {
        "\u{266D}"
    } else {
        ""
    };
    format!("{}{mark}{octave}", note_letter(written))
}

pub fn describe_miss(target: i32, answer: MissAnswer, options: MissOptions) -> Option<Miss> {
    let midi = played_midi(target, answer)?;
    let mut accidental = 0;
    let mut written = midi;
    if let MissAnswer::Letter { accidental: a, .. } = answer {
        accidental = a.signum();
        written = midi - accidental;
    } else if is_sharp(midi) {
        accidental = if options.spell == Some(-1) { -1 } else { 1 };
        written = midi - accidental;
    }
    let diff = staff_step(written) - staff_step(options.written.unwrap_or(target));
    Some(Miss {
        midi,
        written,
        accidental,
        name: spelled_note_name(written, accidental),
        steps: diff.abs(),
        direction: match diff.signum() {
            1 => MissDirection::Above,
            -1 => MissDirection::Below,
            _ => MissDirection::Level,
        },
        same_letter: midi.rem_euclid(12) == target.rem_euclid(12) && midi != target,
        letter_only: !matches!(answer, MissAnswer::Midi { .. }),
    })
}
