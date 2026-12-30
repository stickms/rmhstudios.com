//! How much of a character is still unfinished, for the warning badges (`pending.ts`).

use serde::Serialize;

use super::dnd5e as d5;
use super::pf2e as p2;
use super::types::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Pending {
    pub build: i32,
    pub spells: i32,
}

fn builds(issues: Vec<String>) -> i32 {
    issues
        .iter()
        .filter(|i| *i != "The character has no name." && !i.contains("spells prepared, the limit is"))
        .count() as i32
}

pub fn pending(c: &Character) -> Pending {
    match c {
        Character::Dnd5e(c) => {
            let build = builds(d5::validate(c));
            let mut spells = 0;
            for k in d5::casters(c) {
                let mine: Vec<&Dnd5eSpell> = c
                    .spells
                    .prepared
                    .iter()
                    .filter_map(|id| d5::spell_by_id(id))
                    .filter(|s| s.classes.contains(&k.casting.list))
                    .collect();
                let cantrips = mine.iter().filter(|s| s.level == 0).count() as i32;
                let leveled = mine.iter().filter(|s| s.level > 0).count() as i32;
                spells += (k.cantrips - cantrips).max(0) + (k.prepared - leveled).max(0);
            }
            Pending { build, spells }
        }
        Character::Pf2e(c) => {
            let build = builds(p2::validate(c));
            let mut spells = 0;
            if let Some(sc) = p2::spellcasting(c) {
                let known: Vec<&Pf2eSpell> = c.spells.known.iter().filter_map(|id| p2::spell_by_id(id)).collect();
                let of = |rank: i32| known.iter().filter(|s| s.rank == rank).count() as i32;
                spells += (sc.cantrips - of(0)).max(0);
                if sc.kind == "spontaneous" {
                    for (i, n) in sc.slots.iter().enumerate() {
                        spells += (n - of(i as i32 + 1)).max(0);
                    }
                }
            }
            Pending { build, spells }
        }
    }
}
