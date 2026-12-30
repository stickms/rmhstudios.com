//! `theory/key-signatures.ts`.

use super::clef::Clef;
use super::scales::{
    Letter, ScaleKind, SpelledNote, major_tonics, minor_tonics, note_glyphs, note_id, relative_major, relative_minor,
    scale_notes,
};

kit::names!(KeyMode { Major = "major", Minor = "minor" });
kit::names!(Accidental { Sharp = "sharp", Flat = "flat" });

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub tonic: SpelledNote,
    pub mode: KeyMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeySignature {
    /// None when the key has none (C major, A minor).
    pub accidental: Option<Accidental>,
    /// 0 to 7.
    pub count: usize,
}

pub const ORDER_OF_SHARPS: [Letter; 7] = [Letter::F, Letter::C, Letter::G, Letter::D, Letter::A, Letter::E, Letter::B];
pub const ORDER_OF_FLATS: [Letter; 7] = [Letter::B, Letter::E, Letter::A, Letter::D, Letter::G, Letter::C, Letter::F];

pub fn major_keys() -> Vec<Key> {
    major_tonics().into_iter().map(|tonic| Key { tonic, mode: KeyMode::Major }).collect()
}

pub fn minor_keys() -> Vec<Key> {
    minor_tonics().into_iter().map(|tonic| Key { tonic, mode: KeyMode::Minor }).collect()
}

/// A key's id: "Bb-major", "F#-minor".
pub fn key_id(key: Key) -> String {
    format!("{}-{}", note_id(key.tonic), key.mode.word())
}

pub fn key_tonic_glyphs(key: Key) -> String {
    note_glyphs(key.tonic)
}

pub fn key_signature(key: Key) -> KeySignature {
    let kind = if key.mode == KeyMode::Major { ScaleKind::Major } else { ScaleKind::NaturalMinor };
    let notes = scale_notes(key.tonic, kind);
    let sharps = notes.iter().filter(|n| n.accidental > 0).count();
    let flats = notes.iter().filter(|n| n.accidental < 0).count();
    if sharps > 0 {
        return KeySignature { accidental: Some(Accidental::Sharp), count: sharps };
    }
    if flats > 0 {
        return KeySignature { accidental: Some(Accidental::Flat), count: flats };
    }
    KeySignature { accidental: None, count: 0 }
}

/// The letters a signature marks, in the order they are written.
pub fn signature_letters(sig: KeySignature) -> Vec<Letter> {
    match sig.accidental {
        None => Vec::new(),
        Some(Accidental::Sharp) => ORDER_OF_SHARPS[..sig.count.min(7)].to_vec(),
        Some(Accidental::Flat) => ORDER_OF_FLATS[..sig.count.min(7)].to_vec(),
    }
}

/// The note (a MIDI number) each of a signature's accidentals sits on, in the order written.
pub fn signature_positions(sig: KeySignature, clef: Clef) -> Vec<i32> {
    let Some(accidental) = sig.accidental else { return Vec::new() };
    let all: [i32; 7] = match (clef, accidental) {
        (Clef::Treble, Accidental::Sharp) => [77, 72, 79, 74, 69, 76, 71],
        (Clef::Treble, Accidental::Flat) => [71, 76, 69, 74, 67, 72, 65],
        (Clef::Bass, Accidental::Sharp) => [53, 48, 55, 50, 45, 52, 47],
        (Clef::Bass, Accidental::Flat) => [47, 52, 45, 50, 43, 48, 41],
    };
    all[..sig.count.min(7)].to_vec()
}

/// The key with the same signature and the other mode.
pub fn relative_key(key: Key) -> Key {
    match key.mode {
        KeyMode::Major => Key { tonic: relative_minor(key.tonic), mode: KeyMode::Minor },
        KeyMode::Minor => Key { tonic: relative_major(key.tonic), mode: KeyMode::Major },
    }
}

pub fn keys_with_signature(sig: KeySignature, mode: KeyMode) -> Vec<Key> {
    let keys = if mode == KeyMode::Major { major_keys() } else { minor_keys() };
    keys.into_iter().filter(|&k| key_signature(k) == sig).collect()
}

pub fn same_key(a: Key, b: Key) -> bool {
    a == b
}
