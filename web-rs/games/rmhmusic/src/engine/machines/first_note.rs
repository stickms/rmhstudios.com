//! `machines/first-note.ts`: "play any note". The first note wins, then the completion is saved.

use serde::{Deserialize, Serialize};

use super::CompleteOutcome;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum State {
    #[default]
    Listening,
    Saving {
        midi: i32,
        attempt: u32,
    },
    Saved {
        midi: i32,
    },
    Failed {
        midi: i32,
        attempt: u32,
    },
    SignedOut {
        midi: i32,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event {
    Note { midi: i32 },
    Answered { attempt: u32, outcome: CompleteOutcome },
    Retry,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Effect {
    ReleaseMic,
    Complete { attempt: u32 },
}

impl State {
    pub fn step(&mut self, event: Event) -> Vec<Effect> {
        match (event, &*self) {
            (Event::Note { midi }, Self::Listening) => {
                *self = Self::Saving { midi, attempt: 1 };
                return vec![Effect::ReleaseMic, Effect::Complete { attempt: 1 }];
            }
            (Event::Answered { attempt, outcome }, &Self::Saving { midi, attempt: mine }) if attempt == mine => {
                *self = match outcome {
                    CompleteOutcome::Saved => Self::Saved { midi },
                    CompleteOutcome::Unauthorized => Self::SignedOut { midi },
                    CompleteOutcome::Failed | CompleteOutcome::Invalid => Self::Failed { midi, attempt },
                };
            }
            (Event::Retry, &Self::Failed { midi, attempt }) => {
                *self = Self::Saving { midi, attempt: attempt + 1 };
                return vec![Effect::Complete { attempt: attempt + 1 }];
            }
            _ => {}
        }
        Vec::new()
    }
}
