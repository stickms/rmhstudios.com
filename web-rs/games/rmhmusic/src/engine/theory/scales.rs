//! `theory/scales.ts`: scales with correct spelling.

kit::names!(Letter { C = "C", D = "D", E = "E", F = "F", G = "G", A = "A", B = "B" });

pub const LETTERS: [Letter; 7] = [Letter::C, Letter::D, Letter::E, Letter::F, Letter::G, Letter::A, Letter::B];

impl Letter {
    pub fn natural_pc(self) -> i32 {
        match self {
            Self::C => 0,
            Self::D => 2,
            Self::E => 4,
            Self::F => 5,
            Self::G => 7,
            Self::A => 9,
            Self::B => 11,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

/// A written note without an octave: its letter and how far the accidental moves it (-2 to 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpelledNote {
    pub letter: Letter,
    pub accidental: i32,
}

kit::names!(ScaleKind { Major = "major", NaturalMinor = "natural-minor", HarmonicMinor = "harmonic-minor" });

/// Semitones above the tonic of each of the seven degrees.
pub fn scale_steps(kind: ScaleKind) -> [i32; 7] {
    match kind {
        ScaleKind::Major => [0, 2, 4, 5, 7, 9, 11],
        ScaleKind::NaturalMinor => [0, 2, 3, 5, 7, 8, 10],
        ScaleKind::HarmonicMinor => [0, 2, 3, 5, 7, 8, 11],
    }
}

pub(crate) fn mod12(n: i32) -> i32 {
    n.rem_euclid(12)
}

pub fn pitch_class(n: SpelledNote) -> i32 {
    mod12(n.letter.natural_pc() + n.accidental)
}

/// Plain-text name: "C", "F#", "Bb", "F##".
pub fn note_id(n: SpelledNote) -> String {
    let mark = if n.accidental > 0 { "#" } else { "b" };
    format!("{}{}", n.letter.word(), mark.repeat(n.accidental.unsigned_abs() as usize))
}

/// The name as it is printed.
pub fn note_glyphs(n: SpelledNote) -> String {
    let a = n.accidental;
    let mut s = n.letter.word().to_string();
    let mut left = a.abs();
    while left >= 2 {
        s.push(if a > 0 { '\u{1D12A}' } else { '\u{1D12B}' });
        left -= 2;
    }
    if left == 1 {
        s.push(if a > 0 { '\u{266F}' } else { '\u{266D}' });
    }
    s
}

/// "F#", "Bb", "C" to a spelled note; None when it is not a note name.
pub fn parse_note(id: &str) -> Option<SpelledNote> {
    let first = id.chars().next()?;
    let letter = LETTERS.into_iter().find(|l| l.word().starts_with(first))?;
    let accidental = match &id[1..] {
        "" => 0,
        "#" => 1,
        "##" => 2,
        "b" => -1,
        "bb" => -2,
        _ => return None,
    };
    Some(SpelledNote { letter, accidental })
}

/// The note at `semitones` above `from`, spelled on the letter `letter_steps` after its own.
fn spell_above(from: SpelledNote, letter_steps: usize, semitones: i32) -> SpelledNote {
    let letter = LETTERS[(from.letter.index() + letter_steps) % 7];
    let target = pitch_class(from) + semitones;
    let accidental = mod12(target - letter.natural_pc() + 6) - 6;
    SpelledNote { letter, accidental }
}

/// The seven notes of a scale, tonic first, each on its own letter.
pub fn scale_notes(tonic: SpelledNote, kind: ScaleKind) -> Vec<SpelledNote> {
    scale_steps(kind).iter().enumerate().map(|(degree, &s)| spell_above(tonic, degree, s)).collect()
}

/// One octave up: the seven notes and the tonic again.
pub fn scale_run(tonic: SpelledNote, kind: ScaleKind) -> Vec<SpelledNote> {
    let mut run = scale_notes(tonic, kind);
    run.push(tonic);
    run
}

pub fn scale_midis(kind: ScaleKind, start_midi: i32) -> Vec<i32> {
    scale_steps(kind).iter().chain([&12]).map(|s| start_midi + s).collect()
}

pub fn relative_minor(major_tonic: SpelledNote) -> SpelledNote {
    scale_notes(major_tonic, ScaleKind::Major)[5]
}

pub fn relative_major(minor_tonic: SpelledNote) -> SpelledNote {
    scale_notes(minor_tonic, ScaleKind::NaturalMinor)[2]
}

/// The 15 major keys, by the circle of fifths.
pub fn major_tonics() -> Vec<SpelledNote> {
    ["C", "G", "D", "A", "E", "B", "F#", "C#", "F", "Bb", "Eb", "Ab", "Db", "Gb", "Cb"]
        .iter()
        .filter_map(|id| parse_note(id))
        .collect()
}

/// The 15 minor keys, by the circle of fifths.
pub fn minor_tonics() -> Vec<SpelledNote> {
    ["A", "E", "B", "F#", "C#", "G#", "D#", "A#", "D", "G", "C", "F", "Bb", "Eb", "Ab"]
        .iter()
        .filter_map(|id| parse_note(id))
        .collect()
}

pub fn same_note(a: SpelledNote, b: SpelledNote) -> bool {
    a == b
}
