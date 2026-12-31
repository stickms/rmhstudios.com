//! `sfx.ts` as data: what each sound is, at the player's volume.

use kit::sound::{Filter, Sound, To, Wave};

fn tone(hz: f64, secs: f64, wave: Wave, when: f64, slide: Option<f64>, gain: f64, volume: f64) -> Sound {
    let mut pitch = vec![(0.0, hz, To::Set)];
    if let Some(to) = slide {
        pitch.push((secs, to.max(1.0), To::Curve));
    }
    let peak = 0.34 * gain * volume;
    Sound {
        wave,
        at: when,
        secs: secs + 0.02,
        pitch,
        gain: vec![(0.0, 0.0001 * volume, To::Set), (0.006, peak, To::Curve), (secs, 0.0001 * volume, To::Curve)],
        filter: None,
    }
}

fn noise(secs: f64, gain: f64, high: f64, volume: f64) -> Sound {
    Sound {
        wave: Wave::Noise,
        at: 0.0,
        secs,
        pitch: Vec::new(),
        gain: vec![(0.0, 0.25 * gain * volume, To::Set), (secs, 0.0, To::Line)],
        filter: Some((Filter::High, high)),
    }
}

pub fn of(name: &str, volume: f64) -> Vec<Sound> {
    use Wave::{Saw, Sine, Square, Triangle};
    if volume <= 0.0 {
        return Vec::new();
    }
    let t = |hz, secs, wave, when, slide, gain| tone(hz, secs, wave, when, slide, gain, volume);
    let run = |notes: &[f64], step: f64, wave, secs, gain| {
        notes.iter().enumerate().map(|(i, &hz)| t(hz, secs, wave, i as f64 * step, None, gain)).collect()
    };
    match name {
        "jump" => vec![t(320.0, 0.13, Square, 0.0, Some(540.0), 1.0)],
        "doublejump" => vec![t(520.0, 0.1, Sine, 0.0, Some(760.0), 1.0), t(780.0, 0.1, Sine, 0.05, Some(1040.0), 0.8)],
        "dash" => vec![noise(0.18, 1.0, 800.0, volume), t(620.0, 0.16, Saw, 0.0, Some(180.0), 0.6)],
        "land" => vec![t(170.0, 0.08, Triangle, 0.0, Some(90.0), 0.7)],
        "chip" => vec![t(880.0, 0.07, Sine, 0.0, Some(1180.0), 1.0), t(1320.0, 0.06, Sine, 0.04, None, 0.6)],
        "key" => run(&[523.0, 659.0, 784.0, 1047.0], 0.07, Triangle, 0.16, 1.0),
        "ability" => run(&[392.0, 523.0, 659.0, 784.0, 1047.0], 0.08, Square, 0.22, 0.9),
        "lever" => vec![t(200.0, 0.05, Square, 0.0, Some(150.0), 0.7)],
        "door" => vec![t(300.0, 0.22, Triangle, 0.0, Some(110.0), 0.7)],
        "save" => vec![t(659.0, 0.18, Sine, 0.0, None, 0.8), t(988.0, 0.22, Sine, 0.09, None, 0.7)],
        "bust" => vec![t(300.0, 0.4, Saw, 0.0, Some(55.0), 0.8), noise(0.18, 0.5, 300.0, volume)],
        "ui" => vec![t(460.0, 0.04, Square, 0.0, None, 0.5)],
        "win" => run(&[523.0, 659.0, 784.0, 1047.0, 1319.0], 0.09, Square, 0.24, 1.0),
        "lose" => vec![t(330.0, 0.5, Saw, 0.0, Some(70.0), 0.7)],
        "deal" => vec![t(700.0, 0.03, Square, 0.0, None, 0.4)],
        _ => Vec::new(),
    }
}
