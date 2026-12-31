//! `songs/score.ts`: a song as numbered notes with their bar, onset and printed accidental.

use serde::{Deserialize, Serialize};

use super::notation::{Letter, SongNote};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SongKey {
    C,
    G,
    D,
    A,
    F,
    Bb,
    Eb,
    E,
    B,
    Ab,
    #[serde(rename = "F#")]
    FSharp,
    Db,
    #[serde(rename = "C#")]
    CSharp,
    Gb,
    Cb,
}

impl SongKey {
    pub fn name(self) -> &'static str {
        ["C", "G", "D", "A", "F", "Bb", "Eb", "E", "B", "Ab", "F#", "Db", "C#", "Gb", "Cb"][self as usize]
    }

    /// The signed letters, in the order the signature writes them.
    pub fn signature(self) -> Vec<(Letter, i32)> {
        use Letter::*;
        let sharps = [F, C, G, D, A, E, B];
        let flats = [B, E, A, D, G, C, F];
        // In the order of the enum.
        let fifths: i32 = [0, 1, 2, 3, -1, -2, -3, 4, 5, -4, 6, -5, 7, -6, -7][self as usize];
        let (order, alter) = if fifths < 0 { (flats, -1) } else { (sharps, 1) };
        order.into_iter().take(fifths.unsigned_abs() as usize).map(|l| (l, alter)).collect()
    }

    /// What the key signature does to a letter.
    pub fn alter_of(self, letter: Letter) -> i32 {
        self.signature().into_iter().find(|(l, _)| *l == letter).map_or(0, |(_, a)| a)
    }
}

/// How a song is read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Version {
    #[default]
    Piano,
    Guitar,
    VoiceTreble,
    VoiceTenor,
    VoiceBass,
}

impl Version {
    pub const ALL: [Version; 5] = [Self::Piano, Self::Guitar, Self::VoiceTreble, Self::VoiceTenor, Self::VoiceBass];

    pub fn name(self) -> &'static str {
        ["piano", "guitar", "voice-treble", "voice-tenor", "voice-bass"][self as usize]
    }

    /// What a written note sounds (guitar and tenor: an octave down).
    pub fn sounding(self, written: i32) -> i32 {
        if self.octave_clef() { written - 12 } else { written }
    }

    /// Whether it reads the bass staff.
    pub fn bass(self) -> bool {
        self == Self::VoiceBass
    }

    /// Whether it reads the treble clef with the small 8.
    pub fn octave_clef(self) -> bool {
        matches!(self, Self::Guitar | Self::VoiceTenor)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Song {
    pub id: String,
    pub title: String,
    pub composer: String,
    pub key: SongKey,
    /// Quarter-note beats in a full bar (6/8 is 3).
    pub beats_per_bar: f64,
    /// Quarter notes per minute.
    pub bpm: f64,
    /// Beats of an opening partial bar, or 0.
    pub pickup: f64,
    pub bars: Vec<Vec<SongNote>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Printed {
    Sharp,
    Flat,
    Natural,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ScoreNote {
    pub index: usize,
    pub bar: usize,
    pub letter: Letter,
    pub alter: i32,
    /// The written pitch (MIDI).
    pub written: i32,
    pub beats: f64,
    /// Beats from the first note of the song.
    pub onset: f64,
    pub printed: Option<Printed>,
}

/// Every note of the song in order.
pub fn notes_of(song: &Song) -> Vec<ScoreNote> {
    let signature = song.key.signature();
    let mut out: Vec<ScoreNote> = Vec::new();
    let mut onset = 0.0;
    for (b, bar) in song.bars.iter().enumerate() {
        // The alteration in force for a letter in an octave, for the rest of this bar.
        let mut held: Vec<(Letter, i32, i32)> = Vec::new();
        for n in bar {
            onset += n.rest_before.unwrap_or(0.0);
            let current = held
                .iter()
                .rev()
                .find(|h| h.0 == n.letter && h.1 == n.octave)
                .map(|h| h.2)
                .or_else(|| signature.iter().find(|s| s.0 == n.letter).map(|s| s.1))
                .unwrap_or(0);
            let printed = (n.alter != current).then_some(match n.alter {
                1 => Printed::Sharp,
                -1 => Printed::Flat,
                _ => Printed::Natural,
            });
            held.push((n.letter, n.octave, n.alter));
            out.push(ScoreNote {
                index: out.len(),
                bar: b,
                letter: n.letter,
                alter: n.alter,
                written: n.pitch,
                beats: n.beats,
                onset,
                printed,
            });
            onset += n.beats;
        }
    }
    out
}

/// The song's length in beats.
pub fn song_beats(song: &Song) -> f64 {
    song.bars.iter().flatten().fold(0.0, |beats, n| beats + (n.rest_before.unwrap_or(0.0) + n.beats))
}

/// The natural a written note sits on, MIDI.
pub fn natural_of(n: &ScoreNote) -> i32 {
    n.written - n.alter
}

/// A note's name as the staff spells it: "F♯".
pub fn spelled_name(n: &ScoreNote) -> String {
    let sign = if n.alter > 0 {
        "♯"
    } else if n.alter < 0 {
        "♭"
    } else {
        ""
    };
    [n.letter.name(), sign].concat()
}

/// Bars per phrase, for "Hear it".
pub const PHRASE_BARS: usize = 4;

/// The phrase a note is in, as a range of note indices `[from, to)`.
pub fn phrase_at(song: &Song, index: i32) -> (usize, usize) {
    let notes = notes_of(song);
    if notes.is_empty() {
        return (0, 0);
    }
    let i = (index.max(0) as usize).min(notes.len() - 1);
    let lead = usize::from(song.pickup > 0.0);
    let phrase_of = |bar: usize| bar.saturating_sub(lead) / PHRASE_BARS;
    let want = phrase_of(notes[i].bar);
    let mut from = i;
    while from > 0 && phrase_of(notes[from - 1].bar) == want {
        from -= 1;
    }
    let mut to = i + 1;
    while to < notes.len() && phrase_of(notes[to].bar) == want {
        to += 1;
    }
    (from, to)
}
