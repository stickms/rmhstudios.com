//! The procedural sounds (`audio.ts`), said as data for the kit. The rolling noise, which lasts, is `web.rs`'s.

use kit::sound::{Filter, Sound, To, Wave};

use crate::engine::game::Event;

/// The master gain.
pub const VOLUME: f64 = 0.7;

/// Said at a press, so that the browser lets the context run.
pub fn silence() -> Sound {
    Sound::note(Wave::Sine, 440.0, 0.0001, 0.001)
}

fn blip(at: f64, from: f64, to: f64, secs: f64, wave: Wave, gain: f64) -> Sound {
    Sound {
        wave,
        at,
        secs: secs + 0.02,
        pitch: vec![(0.0, from, To::Set), (secs, to.max(1.0), To::Curve)],
        gain: vec![(0.0, 0.0001, To::Set), (0.008, gain * VOLUME, To::Curve), (secs, 0.0001, To::Curve)],
        filter: None,
    }
}

fn thud(gain: f64) -> Sound {
    blip(0.0, 140.0, 40.0, 0.24, Wave::Sine, gain)
}

fn noise(secs: f64, cutoff: f64, gain: f64) -> Sound {
    Sound {
        wave: Wave::Noise,
        at: 0.0,
        secs,
        pitch: Vec::new(),
        gain: vec![(0.0, gain * VOLUME, To::Set), (secs, 0.0, To::Line)],
        filter: Some((Filter::Low, cutoff)),
    }
}

fn chord(freqs: &[f64], secs: f64, gain: f64) -> Vec<Sound> {
    let each = gain / freqs.len() as f64 + 0.02;
    freqs.iter().enumerate().map(|(i, f)| blip(i as f64 * 0.045, *f, *f, secs, Wave::Triangle, each)).collect()
}

/// Seconds that must pass before the same cue again.
fn gap(event: &Event) -> Option<(usize, f64)> {
    match event {
        Event::Charm => Some((0, 0.045)),
        Event::Switch => Some((1, 0.08)),
        Event::Land { .. } => Some((2, 0.06)),
        Event::Trick { .. } => Some((3, 0.05)),
        _ => None,
    }
}

/// When each throttled cue was last played, in seconds.
#[derive(Default)]
pub struct Last([Option<f64>; 4]);

pub fn play(events: &[Event], now: f64, last: &mut Last) -> Vec<Sound> {
    let mut out = Vec::new();
    for event in events {
        if let Some((at, wait)) = gap(event)
            && let Some(had) = last.0.get_mut(at)
        {
            if had.is_some_and(|had| now - had < wait) {
                continue;
            }
            *had = Some(now);
        }
        match *event {
            Event::Jump => out.push(blip(0.0, 220.0, 520.0, 0.16, Wave::Triangle, 0.22)),
            Event::Land { clean: true } => out.push(thud(0.18)),
            Event::Land { clean: false } => out.push(noise(0.3, 900.0, 0.28)),
            Event::Trick { points, .. } => {
                out.push(blip(0.0, 480.0, 900.0 + points.min(600.0), 0.12, Wave::Square, 0.16));
            }
            Event::Bail => out.push(noise(0.45, 500.0, 0.34)),
            Event::DriftStart => out.push(blip(0.0, 320.0, 260.0, 0.1, Wave::Saw, 0.1)),
            Event::DriftRelease { charge } => {
                let gain = 0.26 * (0.4 + charge);
                out.push(blip(0.0, 260.0, 260.0 + 700.0 * charge, 0.35, Wave::Saw, gain));
            }
            Event::GrindStart => out.push(noise(0.25, 2600.0, 0.16)),
            Event::GrindEnd { .. } => out.push(blip(0.0, 700.0, 400.0, 0.14, Wave::Triangle, 0.12)),
            Event::Charm => out.push(blip(0.0, 1180.0, 1600.0, 0.09, Wave::Sine, 0.13)),
            Event::Boostpad => out.push(blip(0.0, 300.0, 1100.0, 0.3, Wave::Saw, 0.24)),
            Event::Checkpoint => out.extend(chord(&[523.0, 659.0, 784.0], 0.4, 0.15)),
            Event::Switch => out.push(blip(0.0, 640.0, 520.0, 0.05, Wave::Square, 0.06)),
            Event::Crash { .. } => {
                out.push(noise(0.5, 320.0, 0.4));
                out.push(thud(0.3));
            }
            Event::Combo { multiplier, .. } => {
                out.extend(chord(&[660.0, 880.0], 0.25, 0.1 + 0.14f64.min(multiplier * 0.01)));
            }
            Event::Finish => out.extend(chord(&[523.0, 659.0, 784.0, 1047.0], 0.9, 0.2)),
            Event::Wrecked => out.push(blip(0.0, 400.0, 70.0, 0.9, Wave::Saw, 0.3)),
        }
    }
    out
}
