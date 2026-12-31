//! Cues in the voice of ward equipment (`ui/sfx.ts`).

use kit::sound::{Filter, Sound, To, Wave};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sfx {
    Place,
    Upgrade,
    Sell,
    Error,
    Wave,
    Boss,
    Clear,
    Leak,
    Kill,
    Fire,
    Victory,
    Over,
}

/// The React page's volume when sound is on.
const LEVEL: f64 = 0.6;

fn tone(hz: f64, start: f64, secs: f64, gain: f64, wave: Wave, slide: Option<f64>) -> Sound {
    let mut pitch = vec![(0.0, hz, To::Set)];
    if let Some(to) = slide {
        pitch.push((secs, to, To::Curve));
    }
    Sound {
        wave,
        at: start,
        secs: secs + 0.02,
        pitch,
        gain: vec![(0.0, 0.0001, To::Set), (0.008, gain * LEVEL, To::Curve), (secs, 0.0001, To::Curve)],
        filter: None,
    }
}

/// A burst of noise through a band that slides down to 0.4 of where it starts.
fn noise(start: f64, secs: f64, gain: f64, hz: f64) -> Sound {
    Sound {
        wave: Wave::Noise,
        at: start,
        secs: secs + 0.02,
        pitch: Vec::new(),
        gain: vec![(0.0, gain * LEVEL, To::Set), (secs, 0.0001, To::Curve)],
        filter: Some((Filter::Sweep { low: false, to: hz * 0.4, q: 1.0 }, hz)),
    }
}

pub fn of(name: Sfx) -> Vec<Sound> {
    use Wave::{Saw, Sine, Square, Triangle};
    match name {
        Sfx::Place => vec![tone(660.0, 0.0, 0.07, 0.18, Square, None), tone(990.0, 0.07, 0.09, 0.14, Square, None)],
        Sfx::Upgrade => vec![
            tone(520.0, 0.0, 0.08, 0.16, Triangle, None),
            tone(780.0, 0.08, 0.08, 0.16, Triangle, None),
            tone(1040.0, 0.16, 0.12, 0.14, Triangle, None),
        ],
        Sfx::Sell => vec![tone(700.0, 0.0, 0.1, 0.14, Triangle, Some(350.0))],
        Sfx::Error => vec![tone(140.0, 0.0, 0.16, 0.2, Saw, None)],
        // The monitor's double beep.
        Sfx::Wave => vec![tone(880.0, 0.0, 0.09, 0.2, Sine, None), tone(880.0, 0.16, 0.09, 0.2, Sine, None)],
        // Lub-dub, twice.
        Sfx::Boss => [0.0, 0.7]
            .into_iter()
            .flat_map(|o| {
                [tone(62.0, o, 0.16, 0.5, Sine, Some(40.0)), tone(54.0, o + 0.2, 0.18, 0.4, Sine, Some(36.0))]
            })
            .collect(),
        Sfx::Clear => vec![tone(784.0, 0.0, 0.1, 0.14, Sine, None), tone(1175.0, 0.1, 0.18, 0.12, Sine, None)],
        Sfx::Leak => vec![tone(90.0, 0.0, 0.25, 0.4, Sine, Some(45.0)), noise(0.0, 0.12, 0.15, 400.0)],
        Sfx::Kill => vec![noise(0.0, 0.07, 0.09, 1600.0)],
        Sfx::Fire => vec![tone(1800.0, 0.0, 0.04, 0.05, Square, Some(900.0))],
        Sfx::Victory => [523.0, 659.0, 784.0, 1047.0]
            .into_iter()
            .enumerate()
            .map(|(i, f)| tone(f, i as f64 * 0.12, 0.3, 0.12, Triangle, None))
            .collect(),
        // The flatline.
        Sfx::Over => vec![tone(880.0, 0.0, 1.4, 0.16, Sine, None)],
    }
}
