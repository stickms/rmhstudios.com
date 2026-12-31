//! `engine/audio/sfx.ts`: each event with its loudness, the time it keeps quiet after, and the spread of its pitch.
//! The React page plays recordings; here each is made on the spot (`kit::sound`).

use kit::sound::{Filter, Sound, To, Wave};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sfx {
    UiClick,
    Toggle,
    Pick,
    Reroll,
    Hit,
    Heal,
    Xp,
    Coin,
    Kill,
    LevelUp,
    BossSpawn,
    BossKill,
    WeaponDisabled,
    Pause,
    Resume,
    Revive,
    Victory,
    Defeat,
}

const COUNT: usize = 18;

/// Gain, milliseconds of quiet after, pitch spread.
fn def(event: Sfx) -> (f64, f64, (f64, f64)) {
    const EXACT: (f64, f64) = (1.0, 1.0);
    match event {
        Sfx::UiClick => (0.16, 35.0, (0.99, 1.01)),
        Sfx::Toggle => (0.14, 70.0, (0.99, 1.01)),
        Sfx::Pick => (0.34, 90.0, EXACT),
        Sfx::Reroll => (0.24, 140.0, EXACT),
        Sfx::Hit => (0.4, 80.0, EXACT),
        Sfx::Heal => (0.26, 100.0, EXACT),
        Sfx::Xp => (0.11, 70.0, (0.96, 1.06)),
        Sfx::Coin => (0.14, 80.0, (0.96, 1.05)),
        Sfx::Kill => (0.12, 110.0, (0.98, 1.05)),
        Sfx::LevelUp => (0.38, 200.0, EXACT),
        Sfx::BossSpawn => (0.72, 400.0, EXACT),
        Sfx::BossKill => (0.68, 400.0, EXACT),
        Sfx::WeaponDisabled => (0.56, 180.0, EXACT),
        Sfx::Pause | Sfx::Resume => (0.16, 120.0, EXACT),
        Sfx::Revive => (0.42, 200.0, EXACT),
        Sfx::Victory => (0.68, 800.0, EXACT),
        Sfx::Defeat => (0.66, 800.0, EXACT),
    }
}

/// Notes in a row, `step` seconds apart.
fn run(wave: Wave, notes: &[f64], step: f64, long: f64, gain: f64) -> Vec<Sound> {
    notes.iter().enumerate().map(|(i, &hz)| Sound::note(wave, hz, gain, long).after(i as f64 * step)).collect()
}

fn voice(event: Sfx, v: f64, rate: f64) -> Vec<Sound> {
    let note = |wave, hz: f64, secs| Sound::note(wave, hz * rate, v, secs);
    let noise = |filter, hz, secs| Sound {
        wave: Wave::Noise,
        at: 0.0,
        secs,
        pitch: Vec::new(),
        gain: vec![(0.0, v, To::Set), (secs, 0.0001, To::Curve)],
        filter: Some((filter, hz)),
    };
    match event {
        Sfx::UiClick => vec![note(Wave::Square, 1400.0, 0.04)],
        Sfx::Toggle => vec![note(Wave::Square, 1000.0, 0.04)],
        Sfx::Pick => run(Wave::Triangle, &[660.0, 880.0, 1320.0], 0.06, 0.12, v),
        Sfx::Reroll => vec![noise(Filter::Band, 2500.0, 0.06), noise(Filter::Band, 1800.0, 0.06).after(0.09)],
        Sfx::Hit => vec![note(Wave::Saw, 220.0, 0.12).to(70.0), noise(Filter::Low, 900.0, 0.1)],
        Sfx::Heal => run(Wave::Sine, &[520.0, 780.0], 0.08, 0.18, v),
        Sfx::Xp => vec![note(Wave::Sine, 1180.0, 0.07).to(1560.0 * rate)],
        Sfx::Coin => vec![note(Wave::Square, 1568.0, 0.05), note(Wave::Square, 2093.0, 0.1).after(0.05)],
        Sfx::Kill => vec![note(Wave::Triangle, 180.0, 0.08).to(60.0)],
        Sfx::LevelUp => run(Wave::Square, &[523.0, 659.0, 784.0, 1047.0], 0.08, 0.18, v * 0.6),
        Sfx::BossSpawn => run(Wave::Saw, &[196.0, 147.0, 196.0, 147.0], 0.22, 0.2, v * 0.5),
        Sfx::BossKill => run(Wave::Saw, &[262.0, 330.0, 392.0, 523.0, 659.0], 0.1, 0.4, v * 0.4),
        Sfx::WeaponDisabled => vec![note(Wave::Square, 130.0, 0.3).to(65.0)],
        Sfx::Pause => vec![note(Wave::Square, 700.0, 0.08).to(500.0)],
        Sfx::Resume => vec![note(Wave::Square, 500.0, 0.08).to(700.0)],
        Sfx::Revive => run(Wave::Sine, &[392.0, 523.0, 784.0], 0.12, 0.35, v),
        Sfx::Victory => run(Wave::Triangle, &[523.0, 659.0, 784.0, 1047.0, 784.0, 1047.0], 0.14, 0.35, v),
        Sfx::Defeat => run(Wave::Saw, &[392.0, 330.0, 262.0, 196.0], 0.2, 0.4, v * 0.6),
    }
}

#[derive(Default)]
pub struct Player {
    last: [f64; COUNT],
}

impl Player {
    /// `volume` is master times effects. None while the event keeps quiet or nothing would be heard.
    pub fn play(&mut self, event: Sfx, gain_mul: f64, volume: f64, now: f64, random: f64) -> Option<Vec<Sound>> {
        let (gain, quiet, (low, high)) = def(event);
        let volume = (volume * gain * gain_mul).clamp(0.0, 1.0);
        if volume <= 0.0 {
            return None;
        }
        let last = &mut self.last[event as usize];
        if *last > 0.0 && now - *last < quiet {
            return None;
        }
        *last = now.max(f64::MIN_POSITIVE);
        // The recordings are quiet ones: a bare wave of the same gain is about a quarter as loud to the ear.
        Some(voice(event, volume * 0.35, low + random * (high - low)))
    }
}
