//! The sounds (`engine/sounds.ts`), as data. `volume` is the player's setting.

use kit::sound::{Filter, Sound, To, Wave};

use crate::engine::run::Say;

fn tone(volume: f64, wave: Wave, hz: f64, secs: f64, loud: f64, after: f64) -> Sound {
    Sound {
        wave,
        at: after,
        secs,
        pitch: vec![(0.0, hz, To::Set)],
        gain: vec![(0.0, loud * volume, To::Set), (secs, 0.001, To::Curve)],
        filter: None,
    }
}

/// `(hertz, seconds, loudness, seconds after)`
fn tones(volume: f64, wave: Wave, list: &[(f64, f64, f64, f64)]) -> Vec<Sound> {
    list.iter().map(|&(hz, secs, loud, after)| tone(volume, wave, hz, secs, loud, after)).collect()
}

pub fn click(volume: f64) -> Vec<Sound> {
    tones(volume, Wave::Sine, &[(700.0, 0.04, 0.15, 0.0)])
}

pub fn ambient(volume: f64) -> Vec<Sound> {
    // The React noise is a twentieth of full.
    vec![Sound {
        wave: Wave::Noise,
        at: 0.0,
        secs: 4.0,
        pitch: Vec::new(),
        gain: vec![(0.0, 0.03 * volume * 0.05, To::Set), (4.0, 0.000_05, To::Curve)],
        filter: Some((Filter::Low, 800.0)),
    }]
}

/// What a word of the engine sounds like. None for what is not heard.
pub fn of(say: Say, volume: f64) -> Vec<Sound> {
    use Wave::{Saw, Sine, Square};
    if volume <= 0.0 {
        return Vec::new();
    }
    match say {
        Say::Start => tones(
            volume,
            Sine,
            &[(400.0, 0.15, 0.25, 0.0), (500.0, 0.15, 0.25, 0.1), (600.0, 0.15, 0.25, 0.2), (800.0, 0.15, 0.25, 0.3)],
        ),
        Say::Spawn => tones(volume, Sine, &[(500.0, 0.05, 0.1, 0.0)]),
        Say::Priority => {
            tones(volume, Sine, &[(1000.0, 0.08, 0.3, 0.0), (1200.0, 0.08, 0.3, 0.08), (1000.0, 0.08, 0.3, 0.16)])
        }
        Say::Expire => tones(volume, Saw, &[(300.0, 0.1, 0.15, 0.0), (250.0, 0.2, 0.1, 0.0)]),
        Say::GameOver => tones(
            volume,
            Sine,
            &[(400.0, 0.3, 0.3, 0.0), (350.0, 0.3, 0.25, 0.2), (300.0, 0.3, 0.2, 0.4), (200.0, 0.3, 0.15, 0.6)],
        ),
        Say::Solve => tones(volume, Sine, &[(880.0, 0.12, 0.4, 0.0), (1100.0, 0.15, 0.3, 0.06)]),
        Say::Combo(level) => {
            let base = 600.0 + f64::from(level) * 80.0;
            tones(volume, Sine, &[(base, 0.1, 0.35, 0.0), (base * 1.25, 0.1, 0.3, 0.05), (base * 1.5, 0.15, 0.25, 0.1)])
        }
        Say::Wrong => tones(volume, Square, &[(200.0, 0.15, 0.25, 0.0), (150.0, 0.2, 0.2, 0.08)]),
        Say::MusicPlay | Say::MusicStop | Say::Score(_) | Say::Finished(_) => Vec::new(),
    }
}
