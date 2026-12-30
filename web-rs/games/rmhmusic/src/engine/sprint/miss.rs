//! `sprint/miss.ts`: what a wrong answer looked like against the written prompt.

use serde::Serialize;

use super::generate::{Note, Prompt};
use super::levels::Kind;
use crate::engine::learn::staff::staff_step;
use crate::engine::learn::staff_card_layout::{BAR_X, CARD_NOTE_X};
use crate::engine::learn::schemas::Instrument;

const NAMES: [&str; 12] = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];

fn pc(m: i32) -> i32 {
    m.rem_euclid(12)
}

fn name_of(m: i32) -> &'static str {
    NAMES[pc(m) as usize]
}

/// How far the page sits above the sound.
pub fn written_shift(prompt: &Prompt, instrument: Instrument) -> i32 {
    if (instrument == Instrument::Guitar && prompt.clef == crate::engine::theory::clef::Clef::Treble)
        || prompt.octave_clef
    {
        12
    } else {
        0
    }
}

/// A sounding pitch as the page writes it: a white key on its line, a black key as a sharp.
pub fn written_note_of(sounding: i32, shift: i32) -> Note {
    let w = sounding + shift;
    if matches!(pc(w), 0 | 2 | 4 | 5 | 7 | 9 | 11) {
        Note { written: w, accidental: 0 }
    } else {
        Note { written: w - 1, accidental: 1 }
    }
}

/// The pitch of class `class` nearest `near` (a tie goes to the lower one).
fn nearest_with_pc(near: i32, class: i32) -> i32 {
    let base = near - pc(near) + class;
    let mut best = base;
    for m in [base - 12, base + 12] {
        if (m - near).abs() < (best - near).abs() {
            best = m;
        }
    }
    best
}

fn octave_of(midi: i32) -> i32 {
    midi.div_euclid(12) - 1
}

/// A pitch's name, with its octave when the octave is meant.
pub fn pitch_name(midi: i32, with_octave: bool) -> String {
    let mut out = name_of(midi).to_owned();
    if with_octave {
        out.push_str(&octave_of(midi).to_string());
    }
    out
}

/// A written note's name as the sheet spells it, octave from its sounding pitch.
pub fn written_name(n: Note, sounding: i32, with_octave: bool) -> String {
    let mut out = name_of(n.written).to_owned();
    out.push_str(match n.accidental.signum() {
        1 => "♯",
        -1 => "♭",
        _ => "",
    });
    if with_octave {
        out.push_str(&octave_of(sounding).to_string());
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Direction {
    Above,
    Below,
    Level,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Facts {
    Note {
        played: String,
        wanted: String,
        steps: i32,
        direction: Direction,
        octaves: bool,
        exact: bool,
    },
    Chord {
        played: Vec<String>,
        wanted: Vec<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Miss {
    /// The played notes as the page writes them, to draw in red pencil.
    pub heads: Vec<Note>,
    /// How far left of the sheet's own notes to draw them (SVG units).
    pub dx: f64,
    pub facts: Facts,
}

const DX_PLAIN: f64 = -16.0;
const DX_WIDE: f64 = -34.0;
const DX_BAR: f64 = -15.0;

/// The view of a wrong answer, or `None` when there is nothing to draw.
pub fn miss(prompt: &Prompt, targets: &[i32], played: &[i32], instrument: Instrument, exact: bool) -> Option<Miss> {
    if played.is_empty() || prompt.notes.is_empty() {
        return None;
    }
    let shift = written_shift(prompt, instrument);
    if prompt.kind == Kind::Chord {
        let heads = played.iter().map(|&m| written_note_of(m, shift)).collect();
        let facts = Facts::Chord {
            played: played.iter().map(|&m| pitch_name(m, false)).collect(),
            wanted: prompt
                .notes
                .iter()
                .enumerate()
                .map(|(i, &n)| written_name(n, targets.get(i).copied().unwrap_or(n.written), false))
                .collect(),
        };
        return Some(Miss { heads, dx: DX_WIDE, facts });
    }
    let k = if prompt.kind == Kind::Bar { (prompt.notes.len() - 1).min(played.len() - 1) } else { 0 };
    let want = *prompt.notes.get(k)?;
    let sounding = *targets.get(k)?;
    let got = *played.last()?;
    let drawn = if exact { got } else { nearest_with_pc(sounding, pc(got)) };
    let head = written_note_of(drawn, shift);
    let diff = staff_step(head.written) - staff_step(want.written);
    let steps = diff.abs();
    let dx = if prompt.kind == Kind::Bar {
        BAR_X.get(k).map_or(CARD_NOTE_X, |&x| x) - CARD_NOTE_X + DX_BAR
    } else if prompt.kind == Kind::Accidental || want.accidental != 0 || head.accidental != 0 {
        DX_WIDE
    } else {
        DX_PLAIN
    };
    let facts = Facts::Note {
        played: pitch_name(drawn, exact),
        wanted: written_name(want, sounding, exact),
        steps,
        direction: match diff.signum() {
            1 => Direction::Above,
            -1 => Direction::Below,
            _ => Direction::Level,
        },
        octaves: steps > 0 && steps % 7 == 0 && head.accidental == want.accidental,
        exact,
    };
    Some(Miss { heads: vec![head], dx, facts })
}
