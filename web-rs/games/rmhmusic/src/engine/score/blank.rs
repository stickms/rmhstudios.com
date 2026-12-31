//! `lib/rmhmusic/score/blank.ts`: the score a new song starts from.

use super::schema::{Clef, Display, Measure, Meta, ScoreDoc};
use crate::engine::songs::library::Instrument;

/// Open-string MIDI pitches, lowest first.
fn tuning(instrument: Instrument) -> &'static [i32] {
    match instrument {
        Instrument::Bass => &[28, 33, 38, 43],
        Instrument::Ukulele => &[67, 60, 64, 69],
        _ => &[40, 45, 50, 55, 59, 64],
    }
}

pub fn blank_score(instrument: Instrument) -> ScoreDoc {
    let stringed = matches!(instrument, Instrument::Guitar | Instrument::Bass | Instrument::Ukulele);
    ScoreDoc {
        v: 1,
        meta: Meta {
            fifths: 0,
            beats: 4,
            beat_type: 4,
            bpm: 90,
            pickup: 0.0,
            tuning: tuning(instrument).to_vec(),
            capo: 0,
            clef: if instrument == Instrument::Bass { Clef::Bass } else { Clef::Treble },
            display: if stringed { Display::Both } else { Display::Staff },
        },
        measures: vec![Measure::default()],
    }
}
