//! What stays between runs (`engine/metaProgression.ts`), the run's modifiers (`modifiers.ts`) and what both give a
//! run at its start.

use super::data::{NODES, character, modifier, node, weapon};
use super::jsmath::pow;
use super::tables::{CharacterId, ModifierId, NodeId, WeaponId};

/// The save under `vb-meta`, and on the account. Names it does not know are kept.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Meta {
    pub cores: f64,
    /// By node name, in the save's order.
    pub levels: Vec<(String, f64)>,
    pub unlocked: Vec<String>,
    pub unlocked_weapons: Vec<String>,
}

impl Meta {
    pub fn level(&self, id: NodeId) -> u32 {
        self.levels.iter().find(|(had, _)| had == id.word()).map_or(0, |(_, n)| *n as u32)
    }

    pub fn can_buy(&self, id: NodeId) -> bool {
        let level = self.level(id);
        level < node(id).max_level && self.cores >= cost(id, level)
    }

    pub fn buy(&mut self, id: NodeId) -> bool {
        if !self.can_buy(id) {
            return false;
        }
        let level = self.level(id);
        self.cores -= cost(id, level);
        let next = f64::from(level + 1);
        match self.levels.iter_mut().find(|(had, _)| had == id.word()) {
            Some(entry) => entry.1 = next,
            None => self.levels.push((id.word().to_owned(), next)),
        }
        true
    }

    pub fn has_character(&self, id: CharacterId) -> bool {
        character(id).unlock_cost == 0.0 || self.unlocked.iter().any(|had| had == id.word())
    }

    pub fn unlock_character(&mut self, id: CharacterId) -> bool {
        if self.has_character(id) || self.cores < character(id).unlock_cost {
            return false;
        }
        self.cores -= character(id).unlock_cost;
        self.unlocked.push(id.word().to_owned());
        true
    }

    pub fn has_weapon(&self, id: WeaponId) -> bool {
        weapon(id).unlock_cost == 0.0 || self.unlocked_weapons.iter().any(|had| had == id.word())
    }

    pub fn unlock_weapon(&mut self, id: WeaponId) -> bool {
        if self.has_weapon(id) || self.cores < weapon(id).unlock_cost {
            return false;
        }
        self.cores -= weapon(id).unlock_cost;
        self.unlocked_weapons.push(id.word().to_owned());
        true
    }

    pub fn total_levels(&self) -> f64 {
        NODES.iter().map(|def| f64::from(self.level(def.id))).sum()
    }

    /// Cores this save has spent, from what it owns.
    pub fn spent(&self) -> f64 {
        let mut spent = 0.0;
        for def in &NODES {
            for level in 0..self.level(def.id) {
                spent += cost(def.id, level);
            }
        }
        // `getCharacter` and `getWeapon` answer the first for a name they do not have, which costs nothing.
        for name in &self.unlocked {
            spent += super::data::CHARACTERS.iter().find(|c| c.id.word() == name).map_or(0.0, |c| c.unlock_cost);
        }
        for name in &self.unlocked_weapons {
            spent += super::data::WEAPONS.iter().find(|w| w.id.word() == name).map_or(0.0, |w| w.unlock_cost);
        }
        spent
    }

    /// Every core this save has banked. It only rises.
    pub fn earned(&self) -> f64 {
        self.cores.floor().max(0.0) + self.spent()
    }

    pub fn bonuses(&self) -> Bonuses {
        Bonuses {
            bonus_max_hp: f64::from(self.level(NodeId::Vitality)),
            damage_bonus: f64::from(self.level(NodeId::Arsenal)),
            move_speed_mult: pow(1.06, f64::from(self.level(NodeId::Swift))),
            start_shards: self.level(NodeId::Reserves) * 3,
            fire_rate_mult: pow(0.92, f64::from(self.level(NodeId::Quickdraw))),
        }
    }
}

pub fn cost(id: NodeId, level: u32) -> f64 {
    let def = node(id);
    match def.costs.get(level as usize) {
        Some(cost) => *cost,
        None => (def.base_cost * pow(def.cost_mult, f64::from(level))).floor(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bonuses {
    pub bonus_max_hp: f64,
    pub damage_bonus: f64,
    pub move_speed_mult: f64,
    pub start_shards: u32,
    pub fire_rate_mult: f64,
}

/// What a finished run earns, before the modifiers' share.
pub fn award(score: f64, bosses: f64, wave: i32) -> f64 {
    (score / 800.0).floor() + bosses * 3.0 + f64::from(wave / 2)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Modifiers {
    pub enemy_speed_mult: f64,
    pub spawn_budget_mult: f64,
    pub max_hp_delta: f64,
    pub boss_attack_mult: f64,
    pub damage_bonus: f64,
}

impl Default for Modifiers {
    fn default() -> Self {
        Self {
            enemy_speed_mult: 1.0,
            spawn_budget_mult: 1.0,
            max_hp_delta: 0.0,
            boss_attack_mult: 1.0,
            damage_bonus: 0.0,
        }
    }
}

/// The run's effects and what they multiply the cores by.
pub fn combine(ids: &[ModifierId]) -> (Modifiers, f64) {
    let mut all = Modifiers::default();
    let mut bonus = 0.0;
    for &id in ids {
        let def = modifier(id);
        bonus += def.core_bonus;
        all.enemy_speed_mult *= def.effects.enemy_speed_mult.unwrap_or(1.0);
        all.spawn_budget_mult *= def.effects.spawn_budget_mult.unwrap_or(1.0);
        all.max_hp_delta += def.effects.max_hp_delta.unwrap_or(0.0);
        all.boss_attack_mult *= def.effects.boss_attack_mult.unwrap_or(1.0);
        all.damage_bonus += def.effects.damage_bonus.unwrap_or(0.0);
    }
    (all, 1.0 + bonus)
}
