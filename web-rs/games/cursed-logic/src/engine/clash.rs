//! One clash: both actions are known, and nothing here is left to chance. And the small game some clashes ask for.
//!
//! Strike beats Prepare and a glitch; Block blunts a Strike to a chip and leaves the striker Overextended; Prepare beats
//! Block; Probe gives a round away for the truth about the next one.

use kit::names;
use serde::{Deserialize, Serialize};

use super::data::{Action, Foe, Item, Modifier, RULES, Stance, Trait};

names!(
    /// What a clash leaves on the player for one round.
    PlayerCondition { Overextended = "Overextended", Exposed = "Exposed" }
);
names!(FoeCondition { Shaken = "Shaken", LockedIn = "LockedIn" });

pub struct Input<'a> {
    pub player: Action,
    pub protocol: Foe,
    pub player_primed: bool,
    pub protocol_primed: bool,
    pub stance: Stance,
    pub reinforced: bool,
    pub overdraw: bool,
    pub modifier: Option<Modifier>,
    pub player_condition: Option<PlayerCondition>,
    pub protocol_condition: Option<FoeCondition>,
    pub upgrades: &'a [Item],
    /// What pacts add to the player's Strike.
    pub player_strike_bonus: i32,
    /// What the sector, a pact and an overclock add to the Protocol's.
    pub protocol_strike_bonus: i32,
    pub nature: Trait,
    pub trait_power: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clash {
    pub player_action: Action,
    pub protocol_action: Foe,
    /// What the player took.
    pub player_damage: i32,
    /// What the Protocol took.
    pub protocol_damage: i32,
    pub player_heal: i32,
    pub protocol_heal: i32,
    pub overdraw: bool,
    pub reinforced: bool,
    /// A Prepare held: the next Strike is stronger.
    pub player_primed: bool,
    pub protocol_primed: bool,
    /// From a stance or an upgrade, besides what each round gives.
    pub charge_gain: i32,
    pub next_player_condition: Option<PlayerCondition>,
    pub next_protocol_condition: Option<FoeCondition>,
}

/// `n` if so, or nothing.
fn when(so: bool, n: i32) -> i32 {
    if so { n } else { 0 }
}

pub fn resolve(i: &Input) -> Clash {
    let (d, s) = (&RULES.damage, &RULES.stance_numbers);
    let stance = i.stance;
    let has = |item| i.upgrades.contains(&item);
    let overcharge = when(i.modifier == Some(Modifier::Overcharge), 1);
    let blocks_work = i.modifier != Some(Modifier::NoBlock);

    let strike = d.strike
        + when(i.player_primed, d.primed_bonus)
        + when(i.reinforced, d.reinforce_strike)
        + when(stance == Stance::Commit, s.commit_strike)
        + when(stance == Stance::Reckless, s.reckless_strike)
        - when(stance == Stance::Resist, s.resist_reduce)
        + when(has(Item::StrikePlus1), 1)
        + i.player_strike_bonus
        + overcharge;
    let player_strike = when(i.player == Action::Strike, strike);
    let strike = d.protocol_strike + when(i.protocol_primed, d.primed_bonus) + i.protocol_strike_bonus + overcharge;
    let protocol_strike = when(i.protocol == Foe::Strike, strike);

    let (mut to_protocol, mut to_player) = (0, 0);
    let (mut protocol_heal, mut player_heal, mut charge_gain) = (0, 0, 0);
    let (mut next_player_condition, mut next_protocol_condition) = (None, None);

    if player_strike > 0 {
        if i.protocol == Foe::Block && blocks_work {
            to_protocol += if stance == Stance::Pressure { s.pressure_chip } else { d.chip };
            to_protocol += when(i.protocol_condition == Some(FoeCondition::Shaken), d.condition);
            to_player += when(i.nature == Trait::Bulwark, i.trait_power);
            if stance != Stance::Pressure {
                next_player_condition = Some(PlayerCondition::Overextended);
            }
        } else {
            to_protocol += player_strike;
            if i.protocol == Foe::Prepare {
                to_protocol += d.interrupt_bonus;
                next_protocol_condition = Some(FoeCondition::LockedIn);
            }
            to_protocol += when(i.protocol_condition == Some(FoeCondition::LockedIn), d.condition);
        }
    }

    let mut struck_clean = false;
    if protocol_strike > 0 {
        if i.player == Action::Block && blocks_work {
            to_player += when(!i.reinforced && stance != Stance::Guard, d.chip);
            to_protocol += when(stance == Stance::Counter, s.counter_reflect)
                + when(has(Item::BlockReflect), 1)
                + when(i.reinforced, d.reinforce_reflect);
            next_protocol_condition = Some(FoeCondition::Shaken);
        } else {
            struck_clean = true;
            let mut hit = protocol_strike;
            if i.player == Action::Prepare {
                if stance == Stance::Read {
                    hit -= s.read_reduce;
                } else {
                    hit += d.interrupt_bonus;
                    next_player_condition = Some(PlayerCondition::Exposed);
                }
            }
            hit += when(i.player_condition == Some(PlayerCondition::Exposed), d.condition);
            hit += when(stance == Stance::Reckless, s.reckless_penalty);
            hit = hit.max(0);
            to_player += hit;
            protocol_heal += when(i.nature == Trait::Siphon && hit > 0, i.trait_power);
        }
    }

    if i.player_condition == Some(PlayerCondition::Overextended) && to_player > 0 {
        to_player += d.condition;
    }
    if stance == Stance::Resist && to_player > 0 {
        to_player = (to_player - s.resist_reduce).max(0);
    }
    if stance == Stance::Bastion && to_player > 0 {
        to_protocol += s.bastion_thorns;
    }
    to_player += when(i.overdraw, d.overdraw);

    let player_primed = i.player == Action::Prepare && (!struck_clean || stance == Stance::Read);
    let protocol_primed = i.protocol == Foe::Prepare && player_strike == 0;

    player_heal += when(player_primed && stance == Stance::Recover, s.recover_heal);
    player_heal += when(player_primed && has(Item::PrepareHeal), 1);
    let surge = to_protocol >= s.surge_threshold && stance == Stance::Surge && !i.player_primed;
    player_heal += when(surge, s.surge_heal);
    charge_gain += when(to_protocol > 0 && stance == Stance::Harvest, s.harvest_charge);
    charge_gain += when(to_protocol > 0 && has(Item::ChargeOnHit), 1);
    charge_gain += when(i.player == Action::Probe && stance == Stance::Scan, s.scan_charge);
    charge_gain += when(player_primed && stance == Stance::Read, s.read_charge);

    Clash {
        player_action: i.player,
        protocol_action: i.protocol,
        player_damage: to_player,
        protocol_damage: to_protocol,
        player_heal,
        protocol_heal,
        overdraw: i.overdraw,
        reinforced: i.reinforced,
        player_primed,
        protocol_primed,
        charge_gain,
        next_player_condition,
        next_protocol_condition,
    }
}

names!(
    /// What the small game asks of the hand.
    MinigameKind { Press = "timed_press", Hold = "hold_zone", Choice = "rapid_choice" }
);

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Minigame {
    pub kind: MinigameKind,
    /// Chaos: it plays foul.
    pub chaos_distort: bool,
}

impl Clash {
    /// The small game this clash is settled by, if it does damage and is one of four meetings.
    pub fn minigame(&self, modifier: Option<Modifier>) -> Option<Minigame> {
        if self.player_damage <= 0 && self.protocol_damage <= 0 {
            return None;
        }
        let kind = match (self.player_action, self.protocol_action) {
            (Action::Prepare, Foe::Strike) => MinigameKind::Choice,
            (Action::Strike | Action::Block, Foe::Strike) => MinigameKind::Press,
            (Action::Strike, Foe::Block) => MinigameKind::Hold,
            _ => return None,
        };
        Some(Minigame { kind, chaos_distort: modifier == Some(Modifier::Chaos) })
    }

    /// One point of damage for the player or against them. True if they are not left Exposed.
    pub fn settle(&mut self, game: Minigame, won: bool) -> bool {
        let less = |damage: &mut i32| *damage = (*damage - 1).max(0);
        if game.chaos_distort {
            match (won, self.player_damage > 0, self.protocol_damage > 0) {
                (true, true, _) => less(&mut self.player_damage),
                (true, false, _) => self.protocol_damage += 1,
                (false, _, true) => less(&mut self.protocol_damage),
                (false, _, false) => self.player_damage += 1,
            }
            return false;
        }
        match game.kind {
            MinigameKind::Press if !won => self.player_damage += 1,
            MinigameKind::Press if self.player_action == Action::Strike => self.protocol_damage += 1,
            MinigameKind::Press => less(&mut self.player_damage),
            MinigameKind::Hold if won => self.protocol_damage += 1,
            MinigameKind::Hold => less(&mut self.protocol_damage),
            MinigameKind::Choice if won => {
                less(&mut self.player_damage);
                return true;
            }
            MinigameKind::Choice => {}
        }
        false
    }
}
