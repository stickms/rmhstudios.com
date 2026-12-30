//! The terminal's voice: square waves stepped in pitch, like a modem choking on bad data. Nothing loops.

use kit::sound::{Filter, Sound, To, Wave};

use crate::engine::clash::Clash;
use crate::engine::data::{Action, Foe};
use crate::engine::run::Outcome;

/// A sound of `secs` that dies away, with its pitch as given.
fn sound(wave: Wave, pitch: Vec<(f64, f64, To)>, gain: f64, secs: f64) -> Sound {
    Sound { wave, at: 0.0, secs, pitch, gain: vec![(0.0, gain, To::Set), (secs, 0.001, To::Curve)], filter: None }
}

fn chirp(hz: &[f64], step: f64, wave: Wave, gain: f64) -> Sound {
    let pitch = hz.iter().enumerate().map(|(i, hz)| (i as f64 * step, *hz, To::Set)).collect();
    sound(wave, pitch, gain, hz.len() as f64 * step)
}

/// An action turns over. The player's is a little higher.
pub fn tick(yours: bool) -> Vec<Sound> {
    vec![chirp(if yours { &[1320.0, 990.0] } else { &[880.0, 660.0] }, 0.025, Wave::Square, 0.05)]
}

pub fn clash(clash: &Clash, result: Option<Outcome>) -> Vec<Sound> {
    match result {
        Some(Outcome::Win) => {
            vec![chirp(&[880.0, 660.0, 990.0, 440.0, 330.0, 220.0, 110.0], 0.04, Wave::Square, 0.07)]
        }
        Some(Outcome::Lose) => vec![sound(Wave::Saw, vec![(0.0, 200.0, To::Set), (0.4, 80.0, To::Curve)], 0.1, 0.4)],
        // The player is hit: a fall, with a thud under it.
        None if clash.player_damage > 0 => vec![
            chirp(&[600.0, 300.0, 450.0, 150.0], 0.035, Wave::Saw, 0.06),
            sound(Wave::Sine, vec![(0.0, 80.0, To::Set), (0.15, 40.0, To::Curve)], 0.25, 0.15),
        ],
        None if clash.protocol_damage > 0 => {
            vec![chirp(&[220.0, 440.0, 330.0, 660.0, 495.0], 0.03, Wave::Square, 0.07)]
        }
        None if clash.player_action == Action::Block || clash.protocol_action == Foe::Block => {
            vec![sound(Wave::Square, vec![(0.0, 400.0, To::Set)], 0.15, 0.2).through(Filter::Low, 1200.0)]
        }
        None => tick(true),
    }
}

pub fn victory() -> Vec<Sound> {
    let note = |(i, hz): (usize, f64)| Sound {
        wave: Wave::Sine,
        at: i as f64 * 0.1,
        secs: 0.25,
        pitch: vec![(0.0, hz, To::Set)],
        gain: vec![(0.0, 0.0, To::Set), (0.05, 0.12, To::Line), (0.25, 0.001, To::Curve)],
        filter: None,
    };
    [523.0, 659.0, 784.0].into_iter().enumerate().map(note).collect()
}
