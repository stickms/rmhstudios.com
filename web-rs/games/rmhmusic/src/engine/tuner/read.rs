//! `lib/rmhmusic/learn/tuner/read.ts`: where the note reader writes a played note.

use serde::Serialize;

use crate::engine::notes::midi_to_name;

pub const READ_MIN_STEP: i32 = -7;
pub const READ_MAX_STEP: i32 = 12;
const MIDDLE_C: f64 = 60.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Clef {
    #[default]
    Treble,
    Bass,
}

/// `theory/clef.ts`'s `clefStep`: diatonic steps above the clef's bottom line (E4, G2).
pub fn clef_step(clef: Clef, midi: f64) -> i32 {
    const LETTER: [i32; 12] = [0, 0, 1, 1, 2, 3, 3, 4, 4, 5, 5, 6];
    let m = kit::js::round(midi);
    let treble = (m.div_euclid(12) - 1) * 7 + LETTER[m.rem_euclid(12) as usize] - 30;
    if clef == Clef::Treble { treble } else { treble + 12 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Note {
    /// The natural it sits on (MIDI).
    pub written: i32,
    pub accidental: i8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Placement {
    pub clef: Clef,
    /// The treble clef with the small 8 (guitar).
    pub octave_clef: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<Note>,
    /// "high" or "low": the card cannot reach it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub off: Option<&'static str>,
}

pub fn placement(midi: f64, guitar: bool) -> Placement {
    let off = |clef, off| Placement { clef, octave_clef: guitar, note: None, off: Some(off) };
    if !midi.is_finite() {
        return off(Clef::Treble, "low");
    }
    let clef = if guitar || midi >= MIDDLE_C { Clef::Treble } else { Clef::Bass };
    let written = kit::js::round(midi) + if guitar { 12 } else { 0 };
    let sharp = matches!(written.rem_euclid(12), 1 | 3 | 6 | 8 | 10);
    let natural = written - i32::from(sharp);
    let step = clef_step(clef, f64::from(natural));
    if step > READ_MAX_STEP {
        return off(clef, "high");
    }
    if step < READ_MIN_STEP {
        return off(clef, "low");
    }
    Placement { clef, octave_clef: guitar, note: Some(Note { written: natural, accidental: sharp.into() }), off: None }
}

/// "C♯4": the sounding pitch, with sharps.
pub fn name(midi: f64) -> String {
    midi_to_name(midi, false).replace('#', "♯")
}
