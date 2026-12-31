//! What a party sees of a character (`party-summary.ts`): numbers and names of the rules, never the sheet's free text.

use serde::{Deserialize, Serialize};

use super::conditions::conditions_of;
use super::dnd5e as d5;
use super::factory::cut;
use super::pf2e as p2;
use super::types::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClassLine {
    pub name: String,
    pub level: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartyHp {
    pub current: f64,
    pub max: i32,
    pub temp: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartySummary {
    pub system: GameSystem,
    pub name: String,
    pub level: i32,
    pub ancestry: Option<String>,
    pub classes: Vec<ClassLine>,
    pub ac: i32,
    pub hp: PartyHp,
    /// Entries of the system's own condition list only.
    pub conditions: Vec<String>,
    /// 5e: passive Perception. PF2e: the Perception modifier.
    pub perception: i32,
    pub speed: i32,
    pub initiative: i32,
}

fn whole(n: f64) -> f64 {
    if n.is_finite() { n.trunc().max(0.0) } else { 0.0 }
}

pub fn party_summary(c: &Character) -> PartySummary {
    let listed = conditions_of(c.system());
    let conditions =
        listed.iter().filter(|x| c.conditions.iter().any(|had| had == *x)).map(|x| (*x).to_owned()).collect();
    let name = cut(&c.name, 120);
    let hp = |max| PartyHp { current: whole(c.hp.current), max, temp: whole(c.hp.temp) };
    match c {
        Character::Dnd5e(c) => {
            let perception = d5::skill_lines(c).iter().find(|s| s.id == "perception").map_or(0, |s| s.bonus);
            PartySummary {
                system: GameSystem::Dnd5e,
                name,
                level: d5::total_level(c),
                ancestry: d5::species_of(&c.species_id).map(|s| s.name.to_string()),
                classes: c
                    .classes
                    .iter()
                    .filter_map(|k| {
                        let name = d5::class_of(&k.class_id)?.name.to_string();
                        Some(ClassLine { name, level: k.level })
                    })
                    .collect(),
                ac: d5::armor_class(c).value,
                hp: hp(d5::max_hp(c)),
                conditions,
                perception: 10 + perception,
                speed: d5::speed(c),
                initiative: d5::initiative(c),
            }
        }
        Character::Pf2e(c) => {
            let per = p2::perception(c).bonus;
            PartySummary {
                system: GameSystem::Pf2e,
                name,
                level: c.level,
                ancestry: p2::ancestry_of(c).map(|a| a.name.to_string()),
                classes: p2::class_of(c)
                    .map(|k| ClassLine { name: k.name.to_string(), level: c.level })
                    .into_iter()
                    .collect(),
                ac: p2::armor_class(c).value,
                hp: hp(p2::max_hp(c)),
                conditions,
                perception: per,
                speed: p2::speed(c),
                initiative: per,
            }
        }
    }
}
