//! The training duel: a first fight against TRAINER.tmp, whose rounds are written down. Each step waits for one press,
//! in a real duel.

use super::data::{Action, ProtocolId, RULES, Stance, Step};
use super::rng::Rng;
use super::run::{Mode, Play, Run};

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Tutorial {
    pub step: usize,
    /// The last press was not the one waited for.
    pub nudge: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Did {
    Continue,
    Stance(Stance),
    Action(Action),
}

impl Step {
    pub fn waits_for(&self) -> Did {
        match (self.stance, self.action) {
            (Some(stance), _) => Did::Stance(stance),
            (_, Some(action)) => Did::Action(action),
            _ => Did::Continue,
        }
    }
}

impl Tutorial {
    /// None when it is over.
    pub fn step(self) -> Option<&'static Step> {
        RULES.tutorial_steps.get(self.step)
    }
    pub fn allows(self, did: Did) -> bool {
        self.step().is_some_and(|step| step.waits_for() == did)
    }
    pub fn after(self, did: Did) -> Self {
        if self.allows(did) { Self { step: self.step + 1, nudge: false } } else { Self { nudge: true, ..self } }
    }
}

pub fn play() -> Play {
    let mut rng = Rng::new(1);
    let mut run = Run::new(1, &[], &mut rng);
    run.mode = Mode::Tutorial;
    run.used_protocols.clear();
    run.start_duel(&mut rng, Some(ProtocolId::Trainer));
    Play { run, rng, pending: None }
}
