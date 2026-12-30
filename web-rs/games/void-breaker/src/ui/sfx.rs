//! The sounds, as `engine/audio.ts` makes them: oscillators and filtered noise.

use kit::sound::{Filter, Sound, To, Wave};

/// Seconds before the same sound may be played again.
pub fn gap(name: &str) -> f64 {
    match name {
        "shoot" | "enemyShoot" => 0.05,
        "bossRing" => 0.08,
        "hit" | "kill" => 0.03,
        "shardPickup" => 0.035,
        "shardBlock" => 0.04,
        _ => 0.0,
    }
}

fn envelope(gain: f64, attack: f64, secs: f64) -> Vec<(f64, f64, To)> {
    vec![(0.0, 0.0001, To::Set), (attack, gain.max(0.0001), To::Curve), (secs, 0.0001, To::Curve)]
}

/// An oscillator from `from` Hz to `to`.
fn tone(wave: Wave, from: f64, to: f64, secs: f64, gain: f64, delay: f64) -> Sound {
    let mut pitch = vec![(0.0, from, To::Set)];
    if to != from {
        pitch.push((secs, to.max(1.0), To::Curve));
    }
    Sound { wave, at: delay, secs: secs + 0.02, pitch, gain: envelope(gain, 0.004, secs), filter: None }
}

/// A burst of noise through a band-pass, or a low-pass, that may slide.
fn noise(low: bool, from: f64, to: f64, q: f64, secs: f64, gain: f64) -> Sound {
    Sound {
        wave: Wave::Noise,
        at: 0.0,
        secs: secs + 0.02,
        pitch: Vec::new(),
        gain: envelope(gain, 0.003, secs),
        filter: Some((Filter::Sweep { low, to: to.max(1.0), q }, from)),
    }
}

/// A sound by the engine's name for it, with its pitch and loudness.
pub fn of(name: &str, p: f64, gm: f64) -> Vec<Sound> {
    use Wave::{Saw, Sine, Square, Triangle};
    match name {
        "shoot" => vec![
            tone(Square, 720.0 * p, 280.0, 0.09, 0.10 * gm, 0.0),
            tone(Triangle, 1500.0 * p, 700.0, 0.05, 0.04 * gm, 0.0),
        ],
        "enemyShoot" => vec![tone(Saw, 300.0 * p, 150.0, 0.12, 0.06 * gm, 0.0)],
        "bossRing" => {
            vec![tone(Saw, 200.0, 90.0, 0.22, 0.10 * gm, 0.0), noise(false, 600.0, 200.0, 0.7, 0.18, 0.05)]
        }
        "hit" => vec![
            noise(false, 1800.0 * p, 1800.0 * p, 0.8, 0.05, 0.10 * gm),
            tone(Square, 420.0 * p, 240.0, 0.04, 0.05 * gm, 0.0),
        ],
        "kill" => vec![
            noise(true, 900.0, 120.0, 0.6, 0.18, 0.16 * gm),
            tone(Triangle, 360.0 * p, 90.0, 0.18, 0.10 * gm, 0.0),
        ],
        "eliteKill" => vec![noise(true, 1100.0, 110.0, 0.6, 0.28, 0.22), tone(Saw, 300.0, 70.0, 0.3, 0.14, 0.0)],
        "bossHit" => {
            vec![noise(false, 1400.0, 1400.0, 0.9, 0.07, 0.10), tone(Square, 200.0, 150.0, 0.06, 0.06, 0.0)]
        }
        "bossKill" => vec![
            noise(true, 1600.0, 60.0, 0.4, 0.9, 0.3),
            tone(Saw, 420.0, 50.0, 0.9, 0.2, 0.0),
            tone(Sine, 90.0, 36.0, 1.1, 0.28, 0.0),
            tone(Triangle, 700.0, 1400.0, 0.5, 0.08, 0.05),
        ],
        "bossSpawn" => vec![
            tone(Saw, 70.0, 42.0, 1.2, 0.3, 0.0),
            tone(Sine, 140.0, 90.0, 1.2, 0.18, 0.0),
            noise(true, 220.0, 90.0, 0.5, 1.0, 0.07),
        ],
        "bossPhase" => vec![
            tone(Square, 880.0, 880.0, 0.12, 0.10, 0.0),
            tone(Square, 880.0, 880.0, 0.12, 0.10, 0.18),
            tone(Saw, 120.0, 60.0, 0.6, 0.2, 0.0),
        ],
        "shardPickup" => vec![tone(Triangle, 740.0 * p, 1180.0 * p, 0.07, 0.07 * gm, 0.0)],
        "shardBlock" => {
            vec![tone(Sine, 1300.0, 1900.0, 0.05, 0.06, 0.0), noise(false, 3000.0, 3000.0, 1.2, 0.04, 0.04)]
        }
        "detonate" => vec![
            noise(true, 1400.0, 60.0, 0.4, 0.6, 0.34 * gm),
            tone(Saw, 160.0, 36.0, 0.55, 0.26 * gm, 0.0),
            tone(Sine, 80.0, 30.0, 0.7, 0.3 * gm, 0.0),
        ],
        "dash" => vec![noise(false, 400.0, 2600.0, 0.8, 0.22, 0.13), tone(Triangle, 520.0, 1100.0, 0.16, 0.05, 0.0)],
        "focus" => vec![tone(Sine, 600.0, 180.0, 0.5, 0.14, 0.0), tone(Triangle, 900.0, 300.0, 0.5, 0.06, 0.0)],
        "voidPulse" => vec![tone(Sine, 240.0, 1200.0, 0.3, 0.16, 0.0), noise(false, 300.0, 2400.0, 0.6, 0.3, 0.1)],
        "phaseShift" => {
            vec![tone(Sine, 1400.0, 500.0, 0.4, 0.1, 0.0), tone(Triangle, 700.0, 250.0, 0.4, 0.07, 0.0)]
        }
        "reflect" => {
            vec![tone(Square, 1000.0, 1600.0, 0.12, 0.1, 0.0), noise(false, 2600.0, 2600.0, 1.0, 0.1, 0.06)]
        }
        "playerHurt" => vec![noise(true, 900.0, 140.0, 0.5, 0.3, 0.2), tone(Saw, 220.0, 70.0, 0.28, 0.16, 0.0)],
        "heal" => vec![tone(Sine, 520.0, 780.0, 0.18, 0.12, 0.0), tone(Sine, 780.0, 1040.0, 0.2, 0.08, 0.08)],
        "heartbeat" => vec![tone(Sine, 70.0, 40.0, 0.16, 0.22, 0.0), tone(Sine, 70.0, 40.0, 0.16, 0.16, 0.22)],
        "waveClear" => vec![
            tone(Triangle, 523.0, 523.0, 0.18, 0.12, 0.0),
            tone(Triangle, 659.0, 659.0, 0.18, 0.12, 0.1),
            tone(Triangle, 784.0, 784.0, 0.26, 0.12, 0.2),
        ],
        "unlock" => vec![tone(Sine, 660.0, 990.0, 0.18, 0.1, 0.0), tone(Triangle, 990.0, 1320.0, 0.22, 0.08, 0.1)],
        "gameOver" => vec![tone(Saw, 440.0, 110.0, 1.4, 0.2, 0.0), tone(Sine, 220.0, 55.0, 1.6, 0.22, 0.0)],
        "uiClick" => vec![tone(Square, 900.0, 1300.0, 0.04, 0.06, 0.0)],
        "slowmo" => vec![
            tone(Sine, 600.0, 90.0, 0.7, 0.18, 0.0),
            tone(Sine, 140.0, 55.0, 0.9, 0.16, 0.0),
            noise(true, 1800.0, 200.0, 0.5, 0.8, 0.10),
        ],
        "surge" => vec![
            tone(Saw, 220.0, 880.0, 0.5, 0.14, 0.0),
            tone(Triangle, 330.0, 1320.0, 0.5, 0.08, 0.04),
            noise(false, 400.0, 3000.0, 0.7, 0.4, 0.06),
        ],
        _ => Vec::new(),
    }
}
