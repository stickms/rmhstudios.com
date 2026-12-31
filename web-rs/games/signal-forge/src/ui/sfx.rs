//! A few blips: the metronome's tick, a strike at its waveform's pitch, the Burst's swell and the Glitch's hiss.

use kit::sound::{Sound, Wave as Voice};

use crate::engine::data::Wave;
use crate::engine::state::Timing;

pub fn tick(accent: bool) -> Vec<Sound> {
    vec![Sound::note(Voice::Square, if accent { 1320.0 } else { 990.0 }, 0.035, 0.04)]
}

/// `timing` is None off the phrase.
pub fn play(wave: Wave, timing: Option<Timing>) -> Vec<Sound> {
    let (voice, hz) = match wave {
        Wave::Pulse => (Voice::Square, 330.0),
        Wave::Sine => (Voice::Sine, 392.0),
        Wave::Saw => (Voice::Saw, 440.0),
        Wave::Noise => (Voice::Triangle, 262.0),
        Wave::Any => (Voice::Triangle, 494.0),
    };
    vec![match timing {
        None => Sound::note(Voice::Triangle, hz, 0.03, 0.08),
        Some(Timing::Perfect) => Sound::note(voice, hz * 2.0, 0.06, 0.14),
        Some(_) => Sound::note(voice, hz, 0.06, 0.14),
    }]
}

pub fn burst() -> Vec<Sound> {
    vec![Sound::note(Voice::Saw, 110.0, 0.08, 0.35).to(440.0), Sound::note(Voice::Square, 220.0, 0.04, 0.3).to(660.0)]
}

pub fn glitch() -> Vec<Sound> {
    vec![Sound::note(Voice::Square, 90.0, 0.05, 0.12).to(60.0)]
}

pub fn vent() -> Vec<Sound> {
    vec![Sound::note(Voice::Triangle, 600.0, 0.05, 0.25).to(180.0)]
}
