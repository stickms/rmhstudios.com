//! `theory/chords.ts`: the four triads the chord lessons name.

use super::scales::{LETTERS, SpelledNote, mod12, parse_note, pitch_class};

kit::names!(ChordQuality { Major = "major", Minor = "minor", Diminished = "diminished", Augmented = "augmented" });

pub const CHORD_QUALITIES: [ChordQuality; 4] =
    [ChordQuality::Major, ChordQuality::Minor, ChordQuality::Diminished, ChordQuality::Augmented];

impl ChordQuality {
    /// `CHORDS[quality]`: semitones above the root.
    pub fn semitones(self) -> [i32; 3] {
        match self {
            Self::Major => [0, 4, 7],
            Self::Minor => [0, 3, 7],
            Self::Diminished => [0, 3, 6],
            Self::Augmented => [0, 4, 8],
        }
    }

    pub fn parse(word: &str) -> Option<Self> {
        CHORD_QUALITIES.into_iter().find(|q| q.word() == word)
    }
}

pub fn chord_notes(root: i32, quality: ChordQuality) -> Vec<i32> {
    quality.semitones().iter().map(|s| root + s).collect()
}

/// The distinct pitch classes of the notes, ascending.
pub fn pitch_classes(midis: &[i32]) -> Vec<i32> {
    let mut set: Vec<i32> = midis.iter().map(|&m| mod12(m)).collect();
    set.sort_unstable();
    set.dedup();
    set
}

/// The triad these notes make, in any order, octave or inversion.
pub fn chord_quality(midis: &[i32]) -> Option<ChordQuality> {
    let pcs = pitch_classes(midis);
    if pcs.len() != 3 {
        return None;
    }
    for &root in &pcs {
        let mut stack: Vec<i32> = pcs.iter().map(|p| (p - root + 12) % 12).collect();
        stack.sort_unstable();
        for quality in CHORD_QUALITIES {
            if quality.semitones()[..] == stack[..] {
                return Some(quality);
            }
        }
    }
    None
}

pub fn matches_chord(played: &[i32], root: i32, quality: ChordQuality) -> bool {
    pitch_classes(&chord_notes(root, quality)) == pitch_classes(played)
}

pub const MIN_CHORD_PITCH_CLASSES: usize = 3;

pub fn is_chord_attempt(midis: &[i32]) -> bool {
    pitch_classes(midis).len() >= MIN_CHORD_PITCH_CLASSES
}

/// The three written notes of a triad, root first, each a third above the last by letter.
pub fn spell_triad(root: SpelledNote, quality: ChordQuality) -> Vec<SpelledNote> {
    let root_pc = pitch_class(root);
    quality
        .semitones()
        .iter()
        .enumerate()
        .map(|(i, &semitones)| {
            let letter = LETTERS[(root.letter.index() + 2 * i) % 7];
            let accidental = mod12(root_pc + semitones - letter.natural_pc() + 6) - 6;
            SpelledNote { letter, accidental }
        })
        .collect()
}

pub fn has_double_accidental(notes: &[SpelledNote]) -> bool {
    notes.iter().any(|n| n.accidental.abs() > 1)
}

/// The inversion the notes are played in (0 root position, 1 first, 2 second), by which note is lowest.
pub fn inversion_of(midis: &[i32], root_pc: Option<i32>) -> Option<usize> {
    let quality = chord_quality(midis)?;
    let root = match root_pc {
        None => {
            if quality == ChordQuality::Augmented {
                return None;
            }
            pitch_classes(midis).into_iter().find(|&p| matches_chord(midis, p, quality))?
        }
        Some(pc) => {
            let root = mod12(pc);
            if !matches_chord(midis, root, quality) {
                return None;
            }
            root
        }
    };
    let bass = mod12(*midis.iter().min()?);
    let above = mod12(bass - root);
    quality.semitones().iter().position(|&s| s == above)
}

fn roots(ids: &[&str]) -> Vec<SpelledNote> {
    ids.iter().filter_map(|id| parse_note(id)).collect()
}

pub fn major_roots() -> Vec<SpelledNote> {
    roots(&["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"])
}

pub fn minor_roots() -> Vec<SpelledNote> {
    roots(&["C", "C#", "D", "Eb", "E", "F", "F#", "G", "G#", "A", "Bb", "B"])
}

pub fn natural_roots() -> Vec<SpelledNote> {
    roots(&["C", "D", "E", "F", "G", "A", "B"])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Triad {
    pub root: SpelledNote,
    pub quality: ChordQuality,
}

pub fn roots_for(quality: ChordQuality) -> Vec<SpelledNote> {
    match quality {
        ChordQuality::Major => major_roots(),
        ChordQuality::Minor => minor_roots(),
        _ => natural_roots(),
    }
}

/// Every triad of these qualities, in the qualities' order.
pub fn triads_of(qualities: &[ChordQuality]) -> Vec<Triad> {
    qualities
        .iter()
        .flat_map(|&quality| roots_for(quality).into_iter().map(move |root| Triad { root, quality }))
        .collect()
}
