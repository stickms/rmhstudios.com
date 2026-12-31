//! `machines/tap-beat.ts`: Start, a count-in of four clicks, sixteen beats tapped along with, the score, the save.
//! Taps count only in `Tapping`, which opens on the last count-in click.

use serde::{Deserialize, Serialize};

use crate::engine::scoring::stars::stars_for;
use crate::engine::scoring::timing::{effective_latency_ms, tap_score};

use super::CompleteOutcome;

/// Clicks before the first scored beat.
pub const COUNT_IN: i32 = 4;
/// Beats the learner taps along with.
pub const BEATS: i32 = 16;
pub const BPM: f64 = 80.0;
/// How long after the last scored beat the run waits for a late tap (ms).
pub const TAIL_MS: f64 = 250.0;
/// The longest it waits: less than one beat, so the run stops before the next click could sound.
pub const MAX_TAIL_MS: f64 = 600.0;

/// The wait after the last scored beat for a late tap.
pub fn tail_ms(profile_latency_ms: f64) -> f64 {
    MAX_TAIL_MS.min(TAIL_MS + effective_latency_ms(profile_latency_ms).max(0.0))
}

fn all_beats(beats: &[f64]) -> bool {
    beats.len() == BEATS as usize && beats.iter().all(|b| b.is_finite())
}

/// What ends a run whose last beat has passed: `Finished`, or `Lost` when the beats are not all there.
pub fn finish_event(token: u32, beats: &[f64], skipped: u32) -> Event {
    if skipped > 0 || !all_beats(beats) {
        Event::Lost { token }
    } else {
        Event::Finished { token, beats: beats.to_vec() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Result {
    pub score: f64,
    pub hits: usize,
    pub early: usize,
    pub late: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum State {
    #[default]
    Ready,
    Preparing {
        token: u32,
    },
    /// Sound could not start, or stopped mid-run. Start tries again.
    NoAudio {
        token: u32,
        lost: bool,
    },
    CountingIn {
        token: u32,
        beat: i32,
    },
    Tapping {
        token: u32,
        /// The last scored beat heard, from 0; -1 until the first.
        beat: i32,
        taps: Vec<f64>,
    },
    Saving {
        token: u32,
        attempt: u32,
        result: Result,
    },
    Saved {
        token: u32,
        result: Result,
        stars: u8,
    },
    Failed {
        token: u32,
        attempt: u32,
        result: Result,
    },
    SignedOut {
        token: u32,
        result: Result,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event {
    Start,
    Prepared { token: u32, ok: bool },
    Beat { token: u32, beat: i32 },
    Tap { time: f64 },
    Finished { token: u32, beats: Vec<f64> },
    Lost { token: u32 },
    Answered { attempt: u32, outcome: CompleteOutcome },
    Retry,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Effect {
    Prepare { token: u32 },
    StopAudio,
    Complete { attempt: u32, score: f64, stars: u8 },
}

fn complete(r: Result, attempt: u32) -> Effect {
    Effect::Complete { attempt, score: r.score, stars: stars_for(r.score) }
}

impl State {
    fn token(&self) -> u32 {
        match *self {
            Self::Ready => 0,
            Self::Preparing { token }
            | Self::NoAudio { token, .. }
            | Self::CountingIn { token, .. }
            | Self::Tapping { token, .. }
            | Self::Saving { token, .. }
            | Self::Saved { token, .. }
            | Self::Failed { token, .. }
            | Self::SignedOut { token, .. } => token,
        }
    }

    /// `latency_ms` is the profile's saved `latencyMs`.
    pub fn step(&mut self, event: Event, latency_ms: f64) -> Vec<Effect> {
        match event {
            Event::Start => {
                if matches!(self, Self::Ready | Self::NoAudio { .. }) {
                    let token = self.token() + 1;
                    *self = Self::Preparing { token };
                    return vec![Effect::Prepare { token }];
                }
            }
            Event::Prepared { token, ok } => {
                if matches!(self, Self::Preparing { token: mine } if *mine == token) {
                    if ok {
                        *self = Self::CountingIn { token, beat: -1 };
                    } else {
                        *self = Self::NoAudio { token, lost: false };
                        return vec![Effect::StopAudio];
                    }
                }
            }
            Event::Beat { token, beat: heard } => match self {
                Self::CountingIn { token: mine, beat } if *mine == token => {
                    if heard >= COUNT_IN - 1 {
                        *self = Self::Tapping { token, beat: (heard - COUNT_IN).max(-1), taps: Vec::new() };
                    } else if heard > *beat {
                        *beat = heard;
                    }
                }
                Self::Tapping { token: mine, beat, .. } if *mine == token => {
                    *beat = (*beat).max((heard - COUNT_IN).min(BEATS - 1));
                }
                _ => {}
            },
            Event::Tap { time } => {
                if let Self::Tapping { taps, .. } = self
                    && time.is_finite()
                {
                    taps.push(time);
                }
            }
            Event::Finished { token, beats } => {
                let Self::Tapping { token: mine, taps, .. } = self else { return Vec::new() };
                if *mine != token {
                    return Vec::new();
                }
                if !all_beats(&beats) {
                    return self.step(Event::Lost { token }, latency_ms);
                }
                let scored = tap_score(&beats, taps, effective_latency_ms(latency_ms));
                let result = Result { score: scored.score, hits: scored.hits, early: scored.early, late: scored.late };
                *self = Self::Saving { token, attempt: 1, result };
                return vec![Effect::StopAudio, complete(result, 1)];
            }
            Event::Lost { token } => {
                if matches!(self, Self::Preparing { .. } | Self::CountingIn { .. } | Self::Tapping { .. })
                    && self.token() == token
                {
                    *self = Self::NoAudio { token, lost: true };
                    return vec![Effect::StopAudio];
                }
            }
            Event::Answered { attempt, outcome } => {
                let Self::Saving { token, attempt: mine, result } = *self else { return Vec::new() };
                if mine != attempt {
                    return Vec::new();
                }
                *self = match outcome {
                    CompleteOutcome::Saved => Self::Saved { token, result, stars: stars_for(result.score) },
                    CompleteOutcome::Unauthorized => Self::SignedOut { token, result },
                    CompleteOutcome::Failed | CompleteOutcome::Invalid => Self::Failed { token, attempt, result },
                };
            }
            Event::Retry => {
                let Self::Failed { token, attempt, result } = *self else { return Vec::new() };
                *self = Self::Saving { token, attempt: attempt + 1, result };
                return vec![complete(result, attempt + 1)];
            }
        }
        Vec::new()
    }
}
