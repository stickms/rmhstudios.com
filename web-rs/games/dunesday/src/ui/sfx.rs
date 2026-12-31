//! The desktop's synthesized sounds (`components/dunesday/sound.ts`).

use kit::sound::{Sound, To, Wave};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sfx {
    Bloop,
    Tick,
    Pop,
    Chime,
    Undo,
    Fanfare,
    Swoosh,
    Startup,
}

/// Kept as `off` or `on`.
pub const KEY: &str = "dunesday:sound";

/// `(freq, to, at, dur, wave, gain)`; `to` 0 is a steady note.
type Tone = (f64, f64, f64, f64, Wave, f64);

impl Sfx {
    fn tones(self) -> &'static [Tone] {
        use Wave::{Sine as S, Triangle as T};
        match self {
            Self::Bloop => &[(520.0, 880.0, 0.0, 0.09, S, 0.5)],
            Self::Tick => &[(1200.0, 900.0, 0.0, 0.04, T, 0.35)],
            Self::Pop => &[(900.0, 1800.0, 0.0, 0.06, S, 0.6), (2400.0, 3200.0, 0.02, 0.04, T, 0.25)],
            Self::Chime => &[
                (659.25, 0.0, 0.0, 0.35, S, 0.5),
                (830.61, 0.0, 0.07, 0.35, S, 0.45),
                (987.77, 0.0, 0.14, 0.5, S, 0.45),
                (1318.5, 0.0, 0.21, 0.6, T, 0.2),
            ],
            Self::Undo => &[(700.0, 0.0, 0.0, 0.12, S, 0.35), (520.0, 0.0, 0.08, 0.16, S, 0.3)],
            Self::Fanfare => &[
                (523.25, 0.0, 0.0, 0.25, S, 0.45),
                (659.25, 0.0, 0.12, 0.25, S, 0.45),
                (783.99, 0.0, 0.24, 0.25, S, 0.45),
                (1046.5, 0.0, 0.36, 0.8, S, 0.5),
                (1567.98, 0.0, 0.36, 0.8, T, 0.15),
            ],
            Self::Swoosh => &[(300.0, 1400.0, 0.0, 0.18, T, 0.25)],
            Self::Startup => &[
                (392.0, 0.0, 0.0, 1.4, S, 0.3),
                (493.88, 0.0, 0.15, 1.3, S, 0.28),
                (587.33, 0.0, 0.3, 1.2, S, 0.28),
                (783.99, 0.0, 0.45, 1.4, T, 0.18),
            ],
        }
    }

    pub fn sounds(self) -> Vec<Sound> {
        const MASTER: f64 = 0.18;
        self.tones()
            .iter()
            .map(|&(freq, to, at, dur, wave, gain)| {
                let mut pitch = vec![(0.0, freq, To::Set)];
                if to > 0.0 {
                    pitch.push((dur, to, To::Curve));
                }
                let gain = vec![
                    (0.0, 0.0001 * MASTER, To::Set),
                    (0.012, gain * MASTER, To::Curve),
                    (dur, 0.0001 * MASTER, To::Curve),
                ];
                Sound { wave, at: 0.005 + at, secs: dur + 0.02, pitch, gain, filter: None }
            })
            .collect()
    }
}
