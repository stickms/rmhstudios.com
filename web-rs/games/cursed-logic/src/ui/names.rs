//! What the engine's ids are called, and what they do. The English is the game's own catalog (`data/words.json`), and
//! the numbers in it are the rules'.

use std::borrow::Cow;
use std::fmt::Display;

use kit::{T, use_t};

use super::NS;
use crate::engine::clash::{FoeCondition, PlayerCondition};
use crate::engine::data::{Action, Foe, Item, Modifier, Pact, ProtocolId, RULES, Stance, WORDS, bonus};

type Words = Cow<'static, str>;

pub fn t() -> T {
    use_t(NS)
}

fn say(key: &str, vars: &[(&str, &dyn Display)]) -> Words {
    t().with(key, WORDS.get(key).map_or("", |text| text.0), vars)
}

pub fn protocol(id: ProtocolId) -> Words {
    say(&["proto-", id.word()].concat(), &[])
}
pub fn bio(id: ProtocolId) -> Words {
    say(&["bio-", id.word()].concat(), &[])
}

pub fn stance(of: Stance) -> Words {
    say(&["stance-", &of.word().to_lowercase()].concat(), &[])
}
pub fn stance_rule(of: Stance) -> Words {
    let s = &RULES.stance_numbers;
    let vars: &[(&str, &dyn Display)] = match of {
        Stance::Commit => &[("n", &s.commit_strike)],
        Stance::Guard => &[],
        Stance::Read => &[("n", &s.read_reduce), ("c", &s.read_charge)],
        Stance::Pressure => &[("n", &s.pressure_chip)],
        Stance::Counter => &[("n", &s.counter_reflect)],
        Stance::Recover => &[("n", &s.recover_heal)],
        Stance::Scan => &[("c", &s.scan_charge)],
        Stance::Harvest => &[("n", &s.harvest_charge)],
        Stance::Resist => &[("n", &s.resist_reduce)],
        Stance::Reckless => &[("n", &s.reckless_strike), ("p", &s.reckless_penalty)],
        Stance::Surge => &[("n", &s.surge_threshold), ("h", &s.surge_heal)],
        Stance::Bastion => &[("n", &s.bastion_thorns)],
    };
    say(&["rule-", &of.word().to_lowercase()].concat(), vars)
}

pub fn action(of: Action) -> Words {
    say(&["action-", &of.word().to_lowercase()].concat(), &[])
}
pub fn foe(of: Foe) -> Words {
    say(&["action-", &of.word().to_lowercase()].concat(), &[])
}
pub fn action_rule(of: Action) -> Words {
    let d = &RULES.damage;
    let vars: &[(&str, &dyn Display)] = match of {
        Action::Strike => &[("n", &d.strike), ("c", &d.chip)],
        Action::Block => &[("c", &d.chip)],
        Action::Prepare => &[("n", &d.primed_bonus)],
        Action::Probe => &[],
    };
    say(&["action-", &of.word().to_lowercase(), "-rule"].concat(), vars)
}

fn modifier_key(of: Modifier) -> &'static str {
    match of {
        Modifier::Overcharge => "mod-overcharge",
        Modifier::NoBlock => "mod-noblock",
        Modifier::Chaos => "mod-chaos",
        Modifier::ChargeDrain => "mod-drain",
        Modifier::Reveal => "mod-reveal",
        Modifier::Static => "mod-static",
    }
}
pub fn modifier(of: Modifier) -> Words {
    say(modifier_key(of), &[])
}
pub fn modifier_rule(of: Modifier) -> Words {
    say(&[modifier_key(of), "-rule"].concat(), &[])
}

pub fn player_condition(of: PlayerCondition) -> Words {
    say(&["cond-", &of.word().to_lowercase()].concat(), &[])
}
pub fn foe_condition(of: FoeCondition) -> Words {
    say(&["cond-", &of.word().to_lowercase()].concat(), &[])
}

fn item_key(of: Item) -> &'static str {
    match of {
        Item::Patch => "item-patch",
        Item::Hull => "item-hull",
        Item::Capacitor => "item-capacitor",
        Item::Decoder => "item-decoder",
        Item::StrikePlus1 => "item-strike",
        Item::BlockReflect => "item-reflect",
        Item::ProbeReveals2 => "item-probe",
        Item::PrepareHeal => "item-prepare",
        Item::ChargeOnHit => "item-charge",
    }
}
pub fn item(of: Item) -> Words {
    say(item_key(of), &[])
}
pub fn item_rule(of: Item) -> Words {
    let n = &RULES.shop_numbers;
    let vars: &[(&str, &dyn Display)] = match of {
        Item::Patch => &[("n", &n.patch_heal)],
        Item::Hull => &[("n", &n.hull_max)],
        Item::Capacitor => &[("n", &n.capacitor_charge)],
        _ => &[],
    };
    say(&[item_key(of), "-rule"].concat(), vars)
}

fn pact_key(of: Pact) -> &'static str {
    match of {
        Pact::Chaos => "pact-chaos",
        Pact::Glass => "pact-glass",
        Pact::Double => "pact-double",
        Pact::Blackout => "pact-blackout",
    }
}
pub fn pact(of: Pact) -> Words {
    say(pact_key(of), &[])
}
pub fn pact_rule(of: Pact) -> Words {
    say(&[pact_key(of), "-rule"].concat(), &[("n", &kit::js::round(bonus(of) * 100.0))])
}

pub fn lesson(step: &str) -> Words {
    say(&["tut-", step].concat(), &[])
}

/// A pact multiplier: two decimals.
pub fn times(multiplier: f64) -> String {
    let hundredths = kit::js::round(multiplier * 100.0);
    [&(hundredths / 100).to_string(), ".", &(100 + hundredths % 100).to_string()[1..]].concat()
}
