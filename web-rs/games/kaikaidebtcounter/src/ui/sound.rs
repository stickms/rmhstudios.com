//! `lib/kaikai-debt/sound.ts`: the five noises, as data. Mute is honoured before anything is built.

use kit::sound::{Filter, Sound, To, Wave};

const MASTER: f64 = 0.12;

/// One enveloped sweep.
fn tone(wave: Wave, from: f64, to: f64, secs: f64, level: f64, delay: f64) -> Sound {
    let mut pitch = vec![(0.0, from, To::Set)];
    if from != to {
        pitch.push((secs, to, To::Curve));
    }
    let attack = (secs * 0.2).min(0.015);
    let gain = vec![(0.0, 0.0001, To::Set), (attack, MASTER * level, To::Curve), (secs, 0.0001, To::Curve)];
    Sound { wave, at: delay, secs: secs + 0.02, pitch, gain, filter: None }
}

/// A burst of band-passed noise.
fn noise(secs: f64, level: f64, to: f64) -> Sound {
    Sound {
        wave: Wave::Noise,
        at: 0.0,
        secs: secs + 0.02,
        pitch: Vec::new(),
        gain: vec![(0.0, MASTER * level, To::Set), (secs, 0.0001, To::Curve)],
        filter: Some((Filter::Sweep { low: false, to, q: 1.2 }, 2400.0)),
    }
}

pub fn added() -> Vec<Sound> {
    vec![
        tone(Wave::Square, 880.0, 880.0, 0.07, 0.7, 0.0),
        tone(Wave::Square, 1320.0, 1320.0, 0.1, 0.6, 0.07),
        tone(Wave::Saw, 2400.0, 180.0, 0.22, 0.5, 0.1),
        noise(0.3, 0.35, 200.0),
    ]
}

pub fn remote() -> Vec<Sound> {
    vec![tone(Wave::Triangle, 660.0, 990.0, 0.12, 0.45, 0.0), tone(Wave::Saw, 1600.0, 220.0, 0.18, 0.3, 0.06)]
}

pub fn rejected() -> Vec<Sound> {
    vec![tone(Wave::Square, 320.0, 320.0, 0.09, 0.5, 0.0), tone(Wave::Square, 190.0, 190.0, 0.18, 0.5, 0.1)]
}

pub fn extended() -> Vec<Sound> {
    vec![tone(Wave::Sine, 180.0, 720.0, 0.34, 0.42, 0.0), noise(0.4, 0.22, 120.0)]
}

pub fn answer_start() -> Vec<Sound> {
    vec![tone(Wave::Sine, 1200.0, 1600.0, 0.07, 0.3, 0.0)]
}
