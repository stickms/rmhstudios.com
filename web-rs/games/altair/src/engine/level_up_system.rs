//! `engine/level-up-system.ts`. Its draws come from `world.rng`, lent beside the lists.

use kit::data::Text;

use super::data;
use super::rng::Rng;
use super::store::UpgradeChoice;
use super::types::{CatalystState, PassiveState, WeaponState};

const MAX_WEAPONS: usize = 6;
/// Shared between passives and catalysts.
const MAX_PASSIVE_SLOTS: usize = 6;
const MAX_WEAPON_LEVEL: f64 = 8.0;
const MAX_PASSIVE_LEVEL: f64 = 5.0;
const MAX_CATALYST_LEVEL: f64 = 3.0;
const GOLD_AMOUNT: f64 = 25.0;

#[derive(Clone, Copy, Debug)]
pub struct Evolution {
    pub weapon_id: Text,
    pub evolved_id: Text,
    pub consumed_catalyst_id: Text,
}

/// `getChoiceKey`.
fn choice_key(choice: &UpgradeChoice) -> (u8, &'static str) {
    match choice {
        UpgradeChoice::NewWeapon { weapon_id } | UpgradeChoice::UpgradeWeapon { weapon_id, .. } => (0, weapon_id.0),
        UpgradeChoice::NewPassive { passive_id } | UpgradeChoice::UpgradePassive { passive_id, .. } => {
            (1, passive_id.0)
        }
        UpgradeChoice::NewCatalyst { catalyst_id } | UpgradeChoice::UpgradeCatalyst { catalyst_id, .. } => {
            (2, catalyst_id.0)
        }
        UpgradeChoice::Gold { .. } => (3, ""),
    }
}

/// `weightChoices`: one draw for each, in the pool's order, then heaviest first.
fn weight_choices(
    rng: &mut Rng,
    pool: Vec<UpgradeChoice>,
    weapons: &[WeaponState],
    catalyst_affinity_pct: f64,
) -> Vec<UpgradeChoice> {
    let held = |id: Text| weapons.iter().any(|w| w.weapon_id == id);
    let affinity = 1.0 + catalyst_affinity_pct / 100.0;
    let mut weighted: Vec<(f64, UpgradeChoice)> = Vec::with_capacity(pool.len());
    for choice in pool {
        let mut weight = match &choice {
            UpgradeChoice::UpgradeWeapon { weapon_id, .. } => {
                let near = weapons.iter().find(|w| w.weapon_id == *weapon_id).is_some_and(|w| w.level == 7.0);
                if near { 5.0 } else { 3.0 }
            }
            UpgradeChoice::UpgradePassive { .. } => 3.0,
            UpgradeChoice::UpgradeCatalyst { catalyst_id, .. } => {
                if data::catalyst(catalyst_id).is_some_and(|c| held(c.evolves_weapon_id)) { 4.0 } else { 3.0 }
            }
            UpgradeChoice::NewCatalyst { catalyst_id } => {
                if data::catalyst(catalyst_id).is_some_and(|c| held(c.evolves_weapon_id)) {
                    4.0 * affinity
                } else {
                    1.5 * affinity
                }
            }
            UpgradeChoice::NewPassive { .. } => 1.5,
            UpgradeChoice::NewWeapon { .. } => 2.0,
            UpgradeChoice::Gold { .. } => 0.5,
        };
        weight *= 0.5 + rng.rand();
        // A stable insert, heaviest first: equals keep their order.
        let mut at = weighted.len();
        while at > 0 && weighted[at - 1].0 < weight {
            at -= 1;
        }
        weighted.insert(at, (weight, choice));
    }
    weighted.into_iter().map(|(_, choice)| choice).collect()
}

pub fn generate_upgrade_choices(
    rng: &mut Rng,
    weapons: &[WeaponState],
    passives: &[PassiveState],
    catalysts: &[CatalystState],
    banished_ids: &[Text],
    extra_choice: bool,
    catalyst_affinity_pct: f64,
) -> Vec<UpgradeChoice> {
    let banished = |id: Text| banished_ids.contains(&id);
    let mut pool: Vec<UpgradeChoice> = Vec::new();
    let total_passive_slots = passives.len() + catalysts.len();

    for w in weapons {
        if banished(w.weapon_id) {
            continue;
        }
        if w.level < MAX_WEAPON_LEVEL && !w.evolved {
            pool.push(UpgradeChoice::UpgradeWeapon { weapon_id: w.weapon_id, new_level: w.level + 1.0 });
        }
    }
    if weapons.len() < MAX_WEAPONS {
        for def in &data::WEAPONS.weapons {
            if banished(def.id) || weapons.iter().any(|w| w.weapon_id == def.id) {
                continue;
            }
            pool.push(UpgradeChoice::NewWeapon { weapon_id: def.id });
        }
    }

    // Passive and catalyst upgrades wait until every held weapon is fully levelled.
    let weapons_maxed = weapons.iter().all(|w| w.evolved || w.level >= MAX_WEAPON_LEVEL);

    for p in passives {
        if !weapons_maxed {
            break;
        }
        if banished(p.passive_id) {
            continue;
        }
        if p.level < MAX_PASSIVE_LEVEL {
            pool.push(UpgradeChoice::UpgradePassive { passive_id: p.passive_id, new_level: p.level + 1.0 });
        }
    }
    if total_passive_slots < MAX_PASSIVE_SLOTS {
        for def in &data::PASSIVES {
            if banished(def.id) || passives.iter().any(|p| p.passive_id == def.id) {
                continue;
            }
            pool.push(UpgradeChoice::NewPassive { passive_id: def.id });
        }
    }
    for c in catalysts {
        if !weapons_maxed {
            break;
        }
        if banished(c.catalyst_id) {
            continue;
        }
        if c.level < MAX_CATALYST_LEVEL {
            pool.push(UpgradeChoice::UpgradeCatalyst { catalyst_id: c.catalyst_id, new_level: c.level + 1.0 });
        }
    }
    if total_passive_slots < MAX_PASSIVE_SLOTS {
        for def in &data::CATALYSTS {
            if banished(def.id) || catalysts.iter().any(|c| c.catalyst_id == def.id) {
                continue;
            }
            pool.push(UpgradeChoice::NewCatalyst { catalyst_id: def.id });
        }
    }

    pool.push(UpgradeChoice::Gold { amount: GOLD_AMOUNT });

    for i in (1..pool.len()).rev() {
        let j = (rng.rand() * (i + 1) as f64).floor() as usize;
        pool.swap(i, j);
    }

    let weighted = weight_choices(rng, pool, weapons, catalyst_affinity_pct);

    let count = if extra_choice { 4 } else { 3 };
    let mut choices: Vec<UpgradeChoice> = Vec::new();
    for choice in weighted {
        if choices.len() >= count {
            break;
        }
        if choices.iter().any(|had| choice_key(had) == choice_key(&choice)) {
            continue;
        }
        choices.push(choice);
    }
    if choices.len() < count && !choices.iter().any(|c| matches!(c, UpgradeChoice::Gold { .. })) {
        choices.push(UpgradeChoice::Gold { amount: GOLD_AMOUNT });
    }
    choices
}

/// The first held weapon at level 8 whose catalyst is at level 3.
pub fn check_evolution(weapons: &[WeaponState], catalysts: &[CatalystState]) -> Option<Evolution> {
    for w in weapons {
        if w.level >= MAX_WEAPON_LEVEL
            && !w.evolved
            && let Some(def) = data::weapon(&w.weapon_id)
            && let (Some(catalyst), Some(evolved)) = (def.evolution_catalyst_id, def.evolved_weapon_id)
            // A `Map` of the list: the last of a name wins.
            && catalysts.iter().rev().find(|c| c.catalyst_id == catalyst).is_some_and(|c| c.level >= MAX_CATALYST_LEVEL)
        {
            return Some(Evolution { weapon_id: w.weapon_id, evolved_id: evolved, consumed_catalyst_id: catalyst });
        }
    }
    None
}

pub fn generate_reroll_choices(
    rng: &mut Rng,
    weapons: &[WeaponState],
    passives: &[PassiveState],
    catalysts: &[CatalystState],
    banished_ids: &[Text],
    extra_choice: bool,
    catalyst_affinity_pct: f64,
) -> Vec<UpgradeChoice> {
    generate_upgrade_choices(rng, weapons, passives, catalysts, banished_ids, extra_choice, catalyst_affinity_pct)
}
