//! `lib/rmhmusic/learn/audio/instruments/catalog.ts` and `types.ts`: the instruments that can sound. Pure data.

use serde::{Deserialize, Serialize};

/// The ids as the profile stores them (`as_str`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InstrumentId {
    Piano,
    Guitar,
    Violin,
    Flute,
    Cello,
    Clarinet,
    Oboe,
    GuitarNylon,
    Ukulele,
    Organ,
}

use InstrumentId::*;

impl InstrumentId {
    pub const ALL: [InstrumentId; 10] =
        [Piano, Guitar, Violin, Flute, Cello, Clarinet, Oboe, GuitarNylon, Ukulele, Organ];

    pub fn as_str(self) -> &'static str {
        match self {
            Piano => "piano",
            Guitar => "guitar",
            Violin => "violin",
            Flute => "flute",
            Cello => "cello",
            Clarinet => "clarinet",
            Oboe => "oboe",
            GuitarNylon => "guitar-nylon",
            Ukulele => "ukulele",
            Organ => "organ",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|id| id.as_str() == s)
    }

    /// The key in `c-rmhmusic` for its name.
    pub fn label_key(self) -> &'static str {
        match self {
            Piano => "sound-piano",
            Guitar => "sound-guitar",
            Violin => "sound-violin",
            Flute => "sound-flute",
            Cello => "sound-cello",
            Clarinet => "sound-clarinet",
            Oboe => "sound-oboe",
            GuitarNylon => "sound-guitar-nylon",
            Ukulele => "sound-ukulele",
            Organ => "sound-organ",
        }
    }

    pub fn meta(self) -> Meta {
        // range, voices, release (ms), strum (ms), most a zone is shifted (semitones), soft low-pass, chords
        let (range, max_voices, release_ms, strum_ms, max_shift, soft_lowpass, chords) = match self {
            Piano => ((36, 96), 12, 300.0, 0.0, 1, true, true),
            Guitar => ((40, 79), 8, 200.0, 12.0, 1, false, true),
            Violin => ((55, 96), 2, 250.0, 0.0, 2, false, false),
            Flute => ((60, 96), 1, 150.0, 0.0, 2, false, false),
            Cello => ((36, 77), 1, 250.0, 0.0, 2, false, false),
            Clarinet => ((50, 90), 1, 150.0, 0.0, 2, false, false),
            Oboe => ((58, 91), 1, 150.0, 0.0, 2, false, false),
            GuitarNylon => ((40, 84), 8, 200.0, 14.0, 1, false, true),
            Ukulele => ((60, 85), 4, 200.0, 16.0, 1, false, true),
            Organ => ((48, 86), 8, 300.0, 0.0, 2, false, true),
        };
        Meta { range, max_voices, release_ms, strum_ms, max_shift, soft_lowpass, chords }
    }

    /// Whether it plays chords, block or strummed.
    pub fn plays_chords(self) -> bool {
        self.meta().chords
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Meta {
    /// The sounding MIDI notes lessons may ask it for.
    pub range: (i32, i32),
    /// Voices at once before the oldest is taken; 1 is monophonic.
    pub max_voices: usize,
    pub release_ms: f64,
    pub strum_ms: f64,
    pub max_shift: i32,
    pub soft_lowpass: bool,
    pub chords: bool,
}

/// The Sound dialog's families in order, with the key of each heading's id.
pub const FAMILIES: [(&str, &[InstrumentId]); 4] = [
    ("keyboards", &[Piano, Organ]),
    ("plucked", &[Guitar, GuitarNylon, Ukulele]),
    ("bowed", &[Violin, Cello]),
    ("winds", &[Flute, Clarinet, Oboe]),
];

/// The sound of a learner who never chose one: a guitar learner the guitar, anyone else the piano.
pub fn default_sound(guitar_learner: bool) -> InstrumentId {
    if guitar_learner { Guitar } else { Piano }
}

/// The sound a lesson that plays chords uses.
pub fn chord_sound(chosen: Option<InstrumentId>, guitar_learner: bool) -> InstrumentId {
    let sound = chosen.unwrap_or_else(|| default_sound(guitar_learner));
    if sound.plays_chords() { sound } else { default_sound(guitar_learner) }
}

/// `notes` moved by whole octaves into the instrument's range, when they fit; unchanged when they cannot.
pub fn fit_to_range(notes: &[i32], id: InstrumentId) -> Vec<i32> {
    let (lo, hi) = id.meta().range;
    let (Some(&min), Some(&max)) = (notes.iter().min(), notes.iter().max()) else { return Vec::new() };
    if max - min > hi - lo {
        return notes.to_vec();
    }
    let mut shift = 0;
    while min + shift < lo {
        shift += 12;
    }
    while max + shift > hi {
        shift -= 12;
    }
    if min + shift < lo { notes.to_vec() } else { notes.iter().map(|n| n + shift).collect() }
}
