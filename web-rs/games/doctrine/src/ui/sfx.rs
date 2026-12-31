//! `useDoctrineSound.ts`.

use kit::sound::{Sound, To, Wave};

/// The bat, only during Sahur.
pub fn tung() -> Vec<Sound> {
    vec![Sound {
        wave: Wave::Square,
        at: 0.0,
        secs: 0.2,
        pitch: vec![(0.0, 120.0, To::Set), (0.15, 60.0, To::Curve)],
        gain: vec![(0.0, 0.3, To::Set), (0.2, 0.01, To::Curve)],
        filter: None,
    }]
}

/// C, E and G.
pub fn success() -> Vec<Sound> {
    vec![Sound {
        wave: Wave::Sine,
        at: 0.0,
        secs: 0.4,
        pitch: vec![(0.0, 523.0, To::Set), (0.1, 659.0, To::Set), (0.2, 784.0, To::Set)],
        gain: vec![(0.0, 0.2, To::Set), (0.4, 0.01, To::Curve)],
        filter: None,
    }]
}
