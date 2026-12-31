//! The opponent. It picks its action before the player does, from odds its nature shapes, and shows a tell: that action,
//! or a bluff. A glitch can still replace the action after the tell.
//!
//! The sums are floating point and are done in the TypeScript engine's order: another order draws another action.

use super::data::{Action, FOES, Foe, Odds, Protocol, Trait, protocol};
use super::rng::Rng;
use super::run::Duel;

fn counter(action: Action) -> Foe {
    match action {
        Action::Strike => Foe::Block,
        Action::Block => Foe::Prepare,
        Action::Prepare | Action::Probe => Foe::Strike,
    }
}

/// What a Mimic does to copy the player.
fn mirror(action: Action) -> Foe {
    match action {
        Action::Strike => Foe::Strike,
        Action::Block => Foe::Block,
        Action::Prepare => Foe::Prepare,
        Action::Probe => Foe::Idle,
    }
}

impl Odds {
    fn of(&mut self, foe: Foe) -> &mut f64 {
        match foe {
            Foe::Strike => &mut self.strike,
            Foe::Block => &mut self.block,
            Foe::Prepare => &mut self.prepare,
            Foe::Idle => &mut self.idle,
        }
    }

    fn normal(mut self) -> Self {
        let mut total = 0.0;
        for foe in FOES {
            total += self.of(foe).max(0.0);
        }
        for foe in FOES {
            let weight = self.of(foe);
            *weight = weight.max(0.0) / if total == 0.0 { 1.0 } else { total };
        }
        self
    }

    /// `foe` with a chance of `p`, and otherwise these odds.
    fn or(mut self, foe: Foe, p: f64) -> Self {
        for one in FOES {
            let odds = self.of(one);
            *odds = *odds * (1.0 - p) + if one == foe { p } else { 0.0 };
        }
        self
    }

    fn draw(mut self, rng: &mut Rng) -> Foe {
        let mut left = rng.draw();
        for foe in FOES {
            left -= *self.of(foe);
            if left < 0.0 {
                return foe;
            }
        }
        Foe::Idle
    }
}

/// The odds of each action this round, before a glitch.
fn odds(duel: &Duel) -> Odds {
    let of = protocol(duel.protocol_id);
    let last = duel.history.first().copied();
    let second_phase = of.nature == Trait::Corrupt && duel.protocol_health * 2 <= duel.protocol_max;

    let mut weights = of.weights;
    if let Some(last) = last.filter(|_| of.adapt > 0.0) {
        *weights.of(counter(last)) += if second_phase { of.adapt * 2.0 } else { of.adapt };
    }
    if duel.protocol_health * 3 <= duel.protocol_max {
        weights.strike += 10.0;
    }
    if second_phase {
        weights.strike += 15.0;
    }

    let mut odds = weights.normal();
    if duel.protocol_primed {
        odds = odds.or(Foe::Strike, of.primed_strike);
    }
    if let Some(last) = last {
        if of.nature == Trait::Mirror {
            odds = odds.or(mirror(last), of.trait_power);
        }
        if of.nature == Trait::Predict || of.nature == Trait::Corrupt && !second_phase {
            odds = odds.or(counter(habit(&duel.history[..duel.history.len().min(3)], last)), of.trait_power);
        }
    }
    odds
}

/// The commonest of a few, and of equals the first.
fn habit(list: &[Action], first: Action) -> Action {
    let count = |action| list.iter().filter(|had| **had == action).count();
    list.iter().fold(first, |best, &action| if count(action) > count(best) { action } else { best })
}

pub fn choose(duel: &Duel, rng: &mut Rng) -> Foe {
    odds(duel).draw(rng)
}

/// The truth, as often as this Protocol is honest, or one of the other three.
pub fn tell(of: &Protocol, intended: Foe, rng: &mut Rng) -> Foe {
    if rng.draw() < of.honesty {
        return intended;
    }
    let others: Vec<_> = FOES.into_iter().filter(|foe| *foe != intended).collect();
    rng.pick(&others)
}

pub fn glitch(of: &Protocol, intended: Foe, rng: &mut Rng, times: f64) -> Foe {
    if rng.draw() < of.glitch * times { rng.pick(&FOES) } else { intended }
}
