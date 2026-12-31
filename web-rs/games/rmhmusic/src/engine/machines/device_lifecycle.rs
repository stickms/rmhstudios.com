//! `machines/device-lifecycle.ts`: something that takes time to start and can be stopped at any moment (the
//! microphone, MIDI).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Idle,
    Starting,
    Active,
    Stopping,
}

/// An error is its message.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum State {
    Idle {
        seq: u32,
        error: Option<String>,
    },
    Starting {
        seq: u32,
        run: u32,
        error: Option<String>,
    },
    /// A stop arrived while `run` was starting; `restart` is a run queued behind it.
    Cancelling {
        seq: u32,
        run: u32,
        restart: Option<u32>,
        error: Option<String>,
    },
    Active {
        seq: u32,
        run: u32,
    },
}

impl Default for State {
    fn default() -> Self {
        Self::Idle { seq: 0, error: None }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event {
    Start,
    Stop,
    Started { run: u32 },
    Failed { run: u32, error: String },
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Effect {
    Launch { run: u32 },
    Join { run: u32 },
    AnswerNow,
    StopDevice,
    Unsubscribe,
    Answer { run: u32, error: Option<String> },
}

impl State {
    pub fn phase(&self) -> Phase {
        match self {
            Self::Idle { .. } => Phase::Idle,
            Self::Starting { .. } => Phase::Starting,
            Self::Cancelling { restart: None, .. } => Phase::Stopping,
            Self::Cancelling { .. } => Phase::Starting,
            Self::Active { .. } => Phase::Active,
        }
    }

    /// The error the last real start failed with, until a start succeeds.
    pub fn last_error(&self) -> Option<&str> {
        match self {
            Self::Active { .. } => None,
            Self::Idle { error, .. } | Self::Starting { error, .. } | Self::Cancelling { error, .. } => {
                error.as_deref()
            }
        }
    }

    /// True while `run` is the start the reader still wants.
    pub fn is_wanted(&self, wanted: u32) -> bool {
        matches!(self, Self::Starting { run, .. } if *run == wanted)
    }

    pub fn step(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Start => match self {
                Self::Idle { seq, error } => {
                    let (run, error) = (*seq + 1, error.take());
                    *self = Self::Starting { seq: run, run, error };
                    vec![Effect::Launch { run }, Effect::Join { run }]
                }
                Self::Starting { run, .. } => vec![Effect::Join { run: *run }],
                Self::Cancelling { seq, restart, .. } => {
                    let run = match *restart {
                        Some(run) => run,
                        None => {
                            *seq += 1;
                            *restart = Some(*seq);
                            *seq
                        }
                    };
                    vec![Effect::Join { run }]
                }
                Self::Active { .. } => vec![Effect::AnswerNow],
            },
            Event::Stop => match self {
                Self::Idle { .. } => Vec::new(),
                Self::Starting { seq, run, error } => {
                    let (seq, run, error) = (*seq, *run, error.take());
                    *self = Self::Cancelling { seq, run, restart: None, error };
                    vec![Effect::StopDevice]
                }
                Self::Cancelling { restart, .. } => match restart.take() {
                    None => vec![Effect::StopDevice],
                    Some(run) => vec![Effect::StopDevice, Effect::Answer { run, error: None }],
                },
                Self::Active { seq, .. } => {
                    let seq = *seq;
                    *self = Self::Idle { seq, error: None };
                    // Stop before unsubscribing: stopping releases held notes, and those must still be heard.
                    vec![Effect::StopDevice, Effect::Unsubscribe]
                }
            },
            Event::Started { run } => self.settle(run, None),
            Event::Failed { run, error } => self.settle(run, Some(error)),
        }
    }

    fn settle(&mut self, settled: u32, failed: Option<String>) -> Vec<Effect> {
        match self {
            Self::Starting { seq, run, .. } if *run == settled => {
                let (seq, run) = (*seq, *run);
                match failed {
                    None => {
                        *self = Self::Active { seq, run };
                        vec![Effect::Answer { run, error: None }]
                    }
                    Some(error) => {
                        *self = Self::Idle { seq, error: Some(error.clone()) };
                        vec![Effect::Unsubscribe, Effect::Answer { run, error: Some(error) }]
                    }
                }
            }
            Self::Cancelling { seq, run, restart, error } if *run == settled => {
                let (seq, run, restart, error) = (*seq, *run, *restart, error.take());
                // The device acquired (or failed to) what nobody wants any more.
                let mut effects = if failed.is_none() {
                    vec![Effect::StopDevice, Effect::Unsubscribe]
                } else {
                    vec![Effect::Unsubscribe]
                };
                effects.push(Effect::Answer { run, error: None });
                match restart {
                    None => *self = Self::Idle { seq, error },
                    Some(next) => {
                        *self = Self::Starting { seq, run: next, error };
                        effects.push(Effect::Launch { run: next });
                    }
                }
                effects
            }
            _ => Vec::new(),
        }
    }
}
