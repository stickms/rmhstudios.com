//! `lib/rmhmusic/learn/machines/device-lifecycle.ts`, and `input/switch.ts`: something that takes time to start (a
//! permission question) and can be stopped at any moment. Every answer carries its run, so a stale one is ignored.
//! The TypeScript's callers waited on promises; here the device reports the phase, so there is nobody to answer.

use super::events::Source;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Idle,
    Starting(u32),
    /// A stop arrived while `run` was starting; `restart`: a start is queued behind it.
    Cancelling {
        run: u32,
        restart: Option<u32>,
    },
    Active,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Acquire the device, and answer with this run.
    Launch(u32),
    /// Release what it holds or is about to be handed.
    StopDevice,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Lifecycle {
    pub state: State,
    seq: u32,
}

impl Lifecycle {
    pub fn start(&mut self) -> Option<Effect> {
        match self.state {
            State::Idle => {
                self.seq += 1;
                self.state = State::Starting(self.seq);
                Some(Effect::Launch(self.seq))
            }
            State::Cancelling { run, restart: None } => {
                self.seq += 1;
                self.state = State::Cancelling { run, restart: Some(self.seq) };
                None
            }
            State::Starting(_) | State::Cancelling { .. } | State::Active => None,
        }
    }

    pub fn stop(&mut self) -> Option<Effect> {
        match self.state {
            State::Idle => None,
            State::Starting(run) | State::Cancelling { run, .. } => {
                self.state = State::Cancelling { run, restart: None };
                Some(Effect::StopDevice)
            }
            State::Active => {
                self.state = State::Idle;
                Some(Effect::StopDevice)
            }
        }
    }

    /// Whether `run` is the start still wanted (asked after each wait).
    pub fn wanted(&self, run: u32) -> bool {
        self.state == State::Starting(run)
    }

    /// Run `run` acquired the device (`ok`) or failed. What to do, in order.
    pub fn answered(&mut self, run: u32, ok: bool) -> Vec<Effect> {
        match self.state {
            State::Starting(now) if now == run => {
                self.state = if ok { State::Active } else { State::Idle };
                Vec::new()
            }
            State::Cancelling { run: now, restart } if now == run => {
                let mut effects: Vec<Effect> = ok.then_some(Effect::StopDevice).into_iter().collect();
                self.state = match restart {
                    Some(next) => {
                        effects.push(Effect::Launch(next));
                        State::Starting(next)
                    }
                    None => State::Idle,
                };
                effects
            }
            _ => Vec::new(),
        }
    }

    /// The device went away while running.
    pub fn lost(&mut self) -> bool {
        let was = self.state == State::Active;
        if was {
            self.state = State::Idle;
        }
        was
    }
}

/// `switchInput`: the inputs to stop once `next` runs. Never the page's own keys, which only sound while pressed.
pub fn others(next: Source) -> impl Iterator<Item = Source> {
    [Source::Keys, Source::Mic, Source::Midi].into_iter().filter(move |s| *s != next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stop_while_starting_wins_and_a_start_queues_behind_it() {
        let mut l = Lifecycle::default();
        assert_eq!(l.start(), Some(Effect::Launch(1)));
        assert_eq!(l.start(), None);
        assert_eq!(l.stop(), Some(Effect::StopDevice));
        assert!(!l.wanted(1));
        assert_eq!(l.start(), None);
        assert_eq!(l.answered(1, true), [Effect::StopDevice, Effect::Launch(2)]);
        assert!(l.wanted(2));
        assert_eq!(l.answered(1, true), []);
        assert_eq!(l.answered(2, true), []);
        assert_eq!(l.state, State::Active);
        assert_eq!(l.stop(), Some(Effect::StopDevice));
        assert_eq!(l.state, State::Idle);
        assert_eq!(l.stop(), None);
    }

    #[test]
    fn failures_and_losses() {
        let mut l = Lifecycle::default();
        l.start();
        l.answered(1, false);
        assert_eq!(l.state, State::Idle);
        l.start();
        l.stop();
        assert_eq!(l.answered(2, false), []);
        assert_eq!(l.state, State::Idle);
        assert!(!l.lost());
        l.start();
        l.answered(3, true);
        assert!(l.lost());
    }

    #[test]
    fn switching_stops_the_others() {
        assert_eq!(others(Source::Mic).collect::<Vec<_>>(), [Source::Keys, Source::Midi]);
        assert_eq!(others(Source::Screen).count(), 3);
    }
}
