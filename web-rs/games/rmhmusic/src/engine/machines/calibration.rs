//! `machines/calibration.ts` and `calibration.ts`: the timing check.

use serde::{Deserialize, Serialize};

use crate::engine::learn::calibration::median_offset;

const LIMIT_MS: f64 = 500.0;

/// What a resting view shows: the intro, or the last run's result.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum State {
    Intro { seq: u32 },
    Done { seq: u32, ms: f64, beat: i32 },
    Retry { seq: u32, beat: i32 },
    Preparing { seq: u32, token: u32, shown: Box<State> },
    Running { seq: u32, token: u32, clicks: Vec<f64>, responses: Vec<f64>, beat: i32 },
    NoAudio { seq: u32 },
}

impl Default for State {
    fn default() -> Self {
        Self::Intro { seq: 0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event {
    Start,
    Prepared { token: u32, ok: bool },
    Scheduled { token: u32, clicks: Vec<f64> },
    Beat { token: u32, i: i32 },
    Tap { time: f64 },
    Finished { token: u32 },
    Skip,
    Dispose,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Effect {
    Prepare { token: u32 },
    Schedule { token: u32 },
    CancelAudio,
    Save { ms: f64 },
    Close,
}

impl State {
    fn seq(&self) -> u32 {
        match self {
            Self::Intro { seq }
            | Self::Done { seq, .. }
            | Self::Retry { seq, .. }
            | Self::Preparing { seq, .. }
            | Self::Running { seq, .. }
            | Self::NoAudio { seq } => *seq,
        }
    }

    /// The state a screen shows: a run being prepared still shows what was there before.
    pub fn shown(&self) -> &State {
        match self {
            Self::Preparing { shown, .. } => shown,
            other => other,
        }
    }

    pub fn step(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Start => {
                if !matches!(self, Self::Intro { .. } | Self::Done { .. } | Self::Retry { .. }) {
                    return Vec::new();
                }
                let token = self.seq() + 1;
                let shown = Box::new(self.clone());
                *self = Self::Preparing { seq: token, token, shown };
                return vec![Effect::Prepare { token }];
            }
            Event::Prepared { token, ok } => {
                let Self::Preparing { seq, token: mine, .. } = *self else { return Vec::new() };
                if mine != token {
                    return Vec::new();
                }
                if ok {
                    return vec![Effect::Schedule { token }];
                }
                *self = Self::NoAudio { seq };
            }
            Event::Scheduled { token, clicks } => {
                let Self::Preparing { seq, token: mine, .. } = *self else { return Vec::new() };
                if mine == token {
                    *self = Self::Running { seq, token, clicks, responses: Vec::new(), beat: -1 };
                }
            }
            Event::Beat { token, i } => {
                if let Self::Running { token: mine, beat, .. } = self
                    && *mine == token
                {
                    *beat = i;
                }
            }
            Event::Tap { time } => {
                if let Self::Running { responses, .. } = self {
                    responses.push(time);
                }
            }
            Event::Finished { token } => {
                let Self::Running { seq, token: mine, clicks, responses, beat } = self else { return Vec::new() };
                if *mine != token {
                    return Vec::new();
                }
                let (seq, beat) = (*seq, *beat);
                match median_offset(clicks, responses) {
                    None => *self = Self::Retry { seq, beat },
                    Some(ms) => {
                        *self = Self::Done { seq, ms: ms.clamp(-LIMIT_MS, LIMIT_MS), beat };
                        return vec![Effect::Save { ms }];
                    }
                }
            }
            Event::Skip | Event::Dispose => {
                let mut effects = vec![Effect::CancelAudio];
                if event == Event::Skip {
                    effects.push(Effect::Close);
                }
                *self = Self::Intro { seq: self.seq() };
                return effects;
            }
        }
        Vec::new()
    }
}
