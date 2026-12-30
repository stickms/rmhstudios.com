//! A first fight that is played by the hand: each step waits for "next" or for one act, and until it comes nothing else
//! is allowed. The run is a real one, so what is learned is what the game does.

use kit::data::Text;
use serde::{Deserialize, Serialize};

pub use super::data::Expects;
use super::data::{Step, TEXTS, Wave};
use super::state::{Fight, Inst, Mode, Run};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Did {
    Next,
    Play { on_phrase: bool },
    Vent,
    End,
    Skip,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tutorial {
    pub at: usize,
}

pub fn steps() -> &'static [Step] {
    TEXTS.tutorial.0
}

impl Tutorial {
    pub fn step(self) -> Option<&'static Step> {
        steps().get(self.at)
    }

    pub fn done(self) -> bool {
        self.at >= steps().len()
    }

    pub fn allows(self, did: Did) -> bool {
        match (self.step().map(|step| step.expects), did) {
            (None, _) | (_, Did::Skip) => true,
            (Some(Expects::Next), Did::Next) => true,
            (Some(Expects::PlayPhrase), Did::Play { on_phrase }) => on_phrase,
            (Some(Expects::Vent), Did::Vent) => true,
            (Some(Expects::End), Did::End) => true,
            _ => false,
        }
    }

    pub fn after(self, did: Did) -> Self {
        if self.done() || !self.allows(did) {
            self
        } else if did == Did::Skip {
            Self { at: steps().len() }
        } else {
            Self { at: self.at + 1 }
        }
    }
}

/// The fight: a hand that fits its phrase, a wildcard to build Heat with, and a drone.
pub fn run() -> Run {
    let mut run = Run::new(20_261_123, 0, Mode::Steady);
    run.tutorial = true;
    run.relics.clear();
    run.deck.clear();
    let deck =
        ["hammer_strike", "sine_guard", "saw_rip", "jumper", "sine_guard", "hammer_strike", "noise_spark", "saw_rip"];
    for id in deck {
        run.gain(Text(id));
    }
    run.start_combat(&[Text("calibration_drone")], Fight::Combat);
    if let Some(c) = &mut run.combat {
        let mut all: Vec<Inst> = c.hand.drain(..).chain(c.draw.drain(..)).collect();
        for id in ["hammer_strike", "sine_guard", "saw_rip", "jumper", "noise_spark"] {
            if let Some(at) = all.iter().position(|inst| inst.id.0 == id) {
                c.hand.push(all.remove(at));
            }
        }
        c.draw = all;
        c.phrase = vec![Wave::Pulse, Wave::Sine, Wave::Saw];
        c.phrase_at = 0;
        c.heat = 0;
    }
    run
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_can_be_played_to_its_end() {
        let mut run = run();
        let mut lesson = Tutorial::default();
        let mut acts = 0;
        while !lesson.done() {
            let Some(step) = lesson.step() else { break };
            let did = match step.expects {
                Expects::Next => Did::Next,
                Expects::Vent => {
                    assert!(run.vent());
                    Did::Vent
                }
                Expects::End => {
                    run.end_turn();
                    Did::End
                }
                Expects::PlayPhrase => {
                    let c = run.combat.as_ref().unwrap();
                    let fits = |inst: &Inst| run.on_phrase(&super::super::combat::effective(inst));
                    let at = c.hand.iter().position(fits).unwrap();
                    assert!(run.play(at, super::super::state::Timing::Good, None));
                    Did::Play { on_phrase: true }
                }
            };
            assert!(!lesson.allows(Did::Play { on_phrase: false }), "{}", step.id);
            lesson = lesson.after(did);
            acts += 1;
        }
        assert_eq!(acts, steps().len());
        assert!(run.hp > 0);
        assert!(Tutorial::default().after(Did::Skip).done());
    }
}
