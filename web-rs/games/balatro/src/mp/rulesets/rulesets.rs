//! `rulesets/rulesets.ts`.

use super::{RULES, RulesetDef};
use crate::mp::types::OptionalPack;
use kit::data::Text;

pub fn get_ruleset(key: &str) -> Option<&'static RulesetDef> {
    RULES.rulesets.0.iter().find(|r| r.key.0 == key)
}

pub fn ruleset_keys() -> impl Iterator<Item = &'static str> {
    RULES.rulesets.0.iter().map(|r| r.key.0)
}

/// The private lobby's ruleset cycle.
pub fn private_rulesets() -> &'static [Text] {
    RULES.private_rulesets.0
}

pub fn extra_rulesets() -> impl Iterator<Item = &'static str> {
    RULES.rulesets.0.iter().filter(|r| r.extra).map(|r| r.key.0)
}

/// The optional packs a ruleset needs; none for an unknown key.
pub fn required_packs(ruleset_key: &str) -> Vec<OptionalPack> {
    let packs = get_ruleset(ruleset_key).map(|r| r.packs.0).unwrap_or_default();
    packs.iter().filter(|p| p.0 == "release").map(|_| OptionalPack::Release).collect()
}

pub fn casual_vote_rulesets() -> &'static [Text] {
    RULES.casual_vote_rulesets.0
}

pub fn practice_rulesets() -> &'static [Text] {
    RULES.practice_rulesets.0
}

pub fn trap_vote_rulesets() -> &'static [Text] {
    RULES.trap_vote_rulesets.0
}
