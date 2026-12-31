//! `lib/rmhmusic/learn/voice/range.ts`: a singer's range.

use crate::engine::learn::schemas::VoiceRange;
use crate::engine::learn::staff_card_layout::CARD_MIN_STEP;
use crate::engine::theory::clef::{Clef, clef_step};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceRangeSpec {
    pub id: VoiceRange,
    /// Lowest and highest sounding MIDI notes lessons ask for.
    pub low: i32,
    pub high: i32,
    pub clef: Clef,
    /// The treble clef with the small 8 below it (tenor).
    pub octave_clef: bool,
    /// Added to a sounding pitch to get the written one.
    pub written_shift: i32,
}

/// `VOICE_RANGE[range]`.
pub fn voice_range(range: VoiceRange) -> VoiceRangeSpec {
    let spec = |low, high, clef, octave_clef, written_shift| VoiceRangeSpec {
        id: range,
        low,
        high,
        clef,
        octave_clef,
        written_shift,
    };
    match range {
        VoiceRange::Soprano => spec(60, 79, Clef::Treble, false, 0),
        VoiceRange::Alto => spec(55, 74, Clef::Treble, false, 0),
        VoiceRange::Tenor => spec(48, 67, Clef::Treble, true, 12),
        VoiceRange::Bass => spec(43, 60, Clef::Bass, false, 0),
    }
}

pub const DEFAULT_VOICE_RANGE: VoiceRange = VoiceRange::Alto;

pub fn is_voice_range(value: &str) -> bool {
    VoiceRange::parse(value).is_some()
}

/// A stored range, or the default for none or anything unknown.
pub fn resolve_voice_range(value: Option<&str>) -> VoiceRange {
    value.and_then(VoiceRange::parse).unwrap_or(DEFAULT_VOICE_RANGE)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceReading {
    pub clef: Clef,
    pub octave_clef: bool,
    pub written_shift: i32,
}

pub fn voice_reading(range: VoiceRange) -> VoiceReading {
    let r = voice_range(range);
    VoiceReading { clef: r.clef, octave_clef: r.octave_clef, written_shift: r.written_shift }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceStaff {
    pub clef: Clef,
    pub midi: i32,
    pub octave_clef: bool,
}

/// Where a sung (sounding) note is written for this range.
pub fn voice_staff(midi: i32, range: VoiceRange) -> VoiceStaff {
    let r = voice_range(range);
    VoiceStaff { clef: r.clef, midi: midi + r.written_shift, octave_clef: r.octave_clef }
}

/// The range as written on its staff, low and high.
pub fn written_range(range: VoiceRange) -> (i32, i32) {
    let r = voice_range(range);
    (r.low + r.written_shift, r.high + r.written_shift)
}

/// The natural notes (sounding) of a range, lowest first.
pub fn range_naturals(range: VoiceRange) -> Vec<i32> {
    let r = voice_range(range);
    (r.low..=r.high).filter(|m| [0, 2, 4, 5, 7, 9, 11].contains(&m.rem_euclid(12))).collect()
}

/// `midi` moved by whole octaves into the range.
pub fn fold_into_range(midi: i32, range: VoiceRange) -> i32 {
    let r = voice_range(range);
    let mut m = midi;
    while m < r.low {
        m += 12;
    }
    while m > r.high {
        m -= 12;
    }
    m
}

pub fn fits_range(notes: &[i32], range: VoiceRange) -> bool {
    let r = voice_range(range);
    notes.iter().all(|&n| n >= r.low && n <= r.high)
}

kit::names!(StaffCardRange { Deck = "deck", Low = "low" });

/// The staff card a range's notes are drawn on.
pub fn staff_card_range(range: VoiceRange) -> StaffCardRange {
    let clef = voice_range(range).clef;
    if clef_step(clef, written_range(range).0) < CARD_MIN_STEP { StaffCardRange::Low } else { StaffCardRange::Deck }
}
