//! `machines/input-choice.ts`: the input chooser, idle, switching to one input, or saying why the last choice failed.

use serde::{Deserialize, Serialize};

use crate::engine::input::events::Source;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum State {
    Idle { seq: u32 },
    Choosing { seq: u32, input: Source },
    Failed { seq: u32, input: Source },
}

impl Default for State {
    fn default() -> Self {
        Self::Idle { seq: 0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event {
    Choose { input: Source },
    Settled { token: u32, ok: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Effect {
    Switch { input: Source, token: u32 },
}

impl State {
    pub fn step(&mut self, event: Event) -> Vec<Effect> {
        match (event, &*self) {
            // One switch at a time.
            (Event::Choose { .. }, Self::Choosing { .. }) => {}
            (Event::Choose { input }, &(Self::Idle { seq } | Self::Failed { seq, .. })) => {
                *self = Self::Choosing { seq: seq + 1, input };
                return vec![Effect::Switch { input, token: seq + 1 }];
            }
            (Event::Settled { token, ok }, &Self::Choosing { seq, input }) if seq == token => {
                *self = if ok { Self::Idle { seq } } else { Self::Failed { seq, input } };
            }
            _ => {}
        }
        Vec::new()
    }
}
