//! Class resources and rests for the 5e sheet (`dnd5e/rest.ts`): a rest takes a character and returns a new one.

use serde::Serialize;

use super::dnd5e as d5;
use super::types::*;

/// What a rest gives back of one resource.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Restore {
    All,
    One,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct RechargeRule {
    pub short: Restore,
    pub long: Restore,
}

pub const KNOWN_RECHARGE_TEXTS: [&str; 4] =
    ["Long Rest", "Short Rest", "Long Rest (one use back on a Short Rest)", "Long Rest (Short Rest from level 5)"];

pub fn is_known_recharge(recharge: Option<&str>) -> bool {
    recharge.is_none_or(|r| KNOWN_RECHARGE_TEXTS.contains(&r))
}

pub fn recharge_rule(recharge: Option<&str>, class_level: i32) -> RechargeRule {
    let (short, long) = match recharge {
        Some("Short Rest") => (Restore::All, Restore::All),
        Some("Long Rest (one use back on a Short Rest)") => (Restore::One, Restore::All),
        Some("Long Rest (Short Rest from level 5)") => {
            (if class_level >= 5 { Restore::All } else { Restore::None }, Restore::All)
        }
        _ => (Restore::None, Restore::All),
    };
    RechargeRule { short, long }
}

#[derive(Clone, Debug, Serialize)]
pub struct TrackedResource {
    pub name: &'static str,
    pub max: i32,
    pub recharge: &'static str,
    pub rule: RechargeRule,
}

pub fn trackable_resources(c: &Dnd5eCharacter) -> Vec<TrackedResource> {
    let mut out: Vec<TrackedResource> = Vec::new();
    for k in &c.classes {
        for r in d5::class_of(&k.class_id).iter().flat_map(|klass| klass.resources.0) {
            let Some(recharge) = r.recharge.map(|t| t.0).filter(|t| !t.is_empty()) else { continue };
            if &*r.name == "Pact Magic Slots" {
                continue;
            }
            let max = usize::try_from((k.level - 1).min(19))
                .ok()
                .and_then(|i| r.values.0.get(i))
                .filter(|v| v.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|v| v.parse::<i32>().ok())
                .unwrap_or(0);
            if max <= 0 {
                continue;
            }
            match out.iter_mut().find(|x| x.name == &*r.name) {
                Some(had) => had.max += max,
                None => out.push(TrackedResource {
                    name: r.name.0,
                    max,
                    recharge,
                    rule: recharge_rule(Some(recharge), k.level),
                }),
            }
        }
    }
    out
}

/// Uses spent per resource, only for resources the character has, each between 0 and its maximum.
pub fn clamp_resources_used(c: &Dnd5eCharacter) -> Dict<i32> {
    let mut out = Dict::new();
    for r in trackable_resources(c) {
        let n = c.resources_used.get(r.name).copied().unwrap_or(0);
        if n > 0 {
            out.insert(r.name, r.max.min(n));
        }
    }
    out
}

pub fn uses_left(c: &Dnd5eCharacter, r: &TrackedResource) -> i32 {
    (r.max - c.resources_used.get(r.name).copied().unwrap_or(0).max(0).min(r.max)).max(0)
}

/// Set one resource's uses left (clamped to 0..max); a full resource carries no entry.
pub fn set_uses_left(c: &Dnd5eCharacter, r: &TrackedResource, left: i32) -> Dnd5eCharacter {
    let used = r.max - left.max(0).min(r.max);
    let mut next = c.clone();
    if used > 0 {
        next.resources_used.insert(r.name, used);
    } else {
        next.resources_used.remove(r.name);
    }
    next
}

fn recharged(c: &Dnd5eCharacter, short: bool) -> Dict<i32> {
    let mut used = clamp_resources_used(c);
    for r in trackable_resources(c) {
        let spent = used.get(r.name).copied();
        match (if short { r.rule.short } else { r.rule.long }, spent) {
            (Restore::All, _) => {
                used.remove(r.name);
            }
            (Restore::One, Some(spent)) => {
                if spent > 1 {
                    used.insert(r.name, spent - 1);
                } else {
                    used.remove(r.name);
                }
            }
            _ => {}
        }
    }
    used
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct HitDicePool {
    pub die: i32,
    pub count: i32,
    pub left: i32,
}

/// Hit Dice by size with how many are left; spent dice with no recorded size are taken from the smallest first.
pub fn hit_dice_left(c: &Dnd5eCharacter) -> Vec<HitDicePool> {
    let mut out: Vec<HitDicePool> =
        d5::hit_dice(c).iter().map(|p| HitDicePool { die: p.die, count: p.count, left: p.count }).collect();
    let mut spent = c.hit_dice_used.max(0).min(out.iter().map(|p| p.count).sum());
    for pool in &mut out {
        let recorded = c.hit_dice_spent.as_ref().and_then(|d| d.get(&pool.die.to_string())).copied().unwrap_or(0);
        let take = spent.min(pool.left).min(recorded.max(0));
        pool.left -= take;
        spent -= take;
    }
    for pool in out.iter_mut().rev() {
        let take = spent.min(pool.left);
        pool.left -= take;
        spent -= take;
    }
    out
}

fn spend(c: &mut Dnd5eCharacter, pools: &[HitDicePool]) {
    let mut by_size = Dict::new();
    let mut used = 0;
    for p in pools {
        let n = p.count - p.left;
        if n > 0 {
            by_size.insert(p.die.to_string(), n);
        }
        used += n;
    }
    c.hit_dice_used = used;
    c.hit_dice_spent = Some(by_size);
}

/// One Hit Die's healing from its roll total: at least 1 (2024).
pub fn hit_die_healing(total: i32) -> i32 {
    total.max(1)
}

#[derive(Clone, Debug, Default)]
pub struct ShortRestInput {
    /// Hit Dice spent, by die size: `(die, count)`.
    pub spent: Vec<(i32, i32)>,
    /// Hit points the rolls gave (already with the Constitution modifier).
    pub healing: i32,
}

/// How many dice of `spent` the character can really spend, by size.
pub fn spendable(c: &Dnd5eCharacter, spent: &[(i32, i32)]) -> Vec<(i32, i32)> {
    hit_dice_left(c)
        .iter()
        .filter_map(|p| {
            let asked = spent.iter().find(|s| s.0 == p.die).map_or(0, |s| s.1);
            let n = p.left.min(asked.max(0));
            (n > 0).then_some((p.die, n))
        })
        .collect()
}

pub fn apply_short_rest(c: &Dnd5eCharacter, input: &ShortRestInput) -> Dnd5eCharacter {
    let chosen = spendable(c, &input.spent);
    let pools: Vec<HitDicePool> = hit_dice_left(c)
        .into_iter()
        .map(|p| HitDicePool { left: p.left - chosen.iter().find(|s| s.0 == p.die).map_or(0, |s| s.1), ..p })
        .collect();
    let dice: i32 = chosen.iter().map(|s| s.1).sum();
    let max = f64::from(d5::max_hp(c));
    let heal = if dice > 0 { input.healing.max(0) } else { 0 };
    let mut next = c.clone();
    next.base.hp.current = max.min(c.base.hp.current.max(0.0) + f64::from(heal));
    spend(&mut next, &pools);
    if heal > 0 && c.base.hp.current == 0.0 {
        next.death_saves = DeathSaves::default();
    }
    next.spells.pact_slots_used = 0;
    next.resources_used = recharged(c, true);
    next
}

pub fn apply_long_rest(c: &Dnd5eCharacter) -> Dnd5eCharacter {
    let mut pools = hit_dice_left(c);
    let mut back = (pools.iter().map(|p| p.count).sum::<i32>() / 2).max(1);
    for p in &mut pools {
        let n = back.min(p.count - p.left);
        p.left += n;
        back -= n;
    }
    let mut next = c.clone();
    next.base.hp.current = f64::from(d5::max_hp(c));
    next.base.hp.temp = 0.0;
    spend(&mut next, &pools);
    next.spells.slots_used.iter_mut().for_each(|s| *s = 0);
    next.spells.pact_slots_used = 0;
    next.exhaustion = (c.exhaustion - 1).max(0);
    next.death_saves = DeathSaves::default();
    next.resources_used = recharged(c, false);
    next
}
