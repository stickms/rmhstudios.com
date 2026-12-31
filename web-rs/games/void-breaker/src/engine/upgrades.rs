//! The cards offered when a wave is cleared (`engine/upgrades.ts`). The cards are a table; what each does is here.

use super::data::UPGRADES;
use super::tables::{Rarity, UpgradeId};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub fire_rate_mult: f64,
    pub projectile_count: f64,
    pub damage_bonus: f64,
    pub pierce: f64,
    pub proj_speed_mult: f64,
    pub move_speed_mult: f64,
    pub max_hp_bonus: f64,
    pub dash_cooldown_mult: f64,
    pub detonate_radius_mult: f64,
    pub detonate_damage_bonus: f64,
    pub lifesteal_chance: f64,
    pub crit_chance: f64,
    pub crit_mult: f64,
    pub magnet_mult: f64,
    pub focus_cooldown_mult: f64,
    pub thorns_damage: f64,
    pub bounce_count: f64,
    pub chain_count: f64,
    pub explode_on_hit: bool,
    pub explode_radius: f64,
    pub homing_turn: f64,
    pub orbital_count: f64,
    pub overcharge_every: f64,
}

impl Default for Stats {
    fn default() -> Self {
        Self {
            fire_rate_mult: 1.0,
            projectile_count: 1.0,
            damage_bonus: 0.0,
            pierce: 0.0,
            proj_speed_mult: 1.0,
            move_speed_mult: 1.0,
            max_hp_bonus: 0.0,
            dash_cooldown_mult: 1.0,
            detonate_radius_mult: 1.0,
            detonate_damage_bonus: 0.0,
            lifesteal_chance: 0.0,
            crit_chance: 0.0,
            crit_mult: 2.0,
            magnet_mult: 1.0,
            focus_cooldown_mult: 1.0,
            thorns_damage: 0.0,
            bounce_count: 0.0,
            chain_count: 0.0,
            explode_on_hit: false,
            explode_radius: 0.0,
            homing_turn: 0.0,
            orbital_count: 0.0,
            overcharge_every: 0.0,
        }
    }
}

impl Stats {
    pub fn apply(&mut self, id: UpgradeId) {
        use UpgradeId::*;
        match id {
            RapidFire => self.fire_rate_mult *= 0.82,
            Multishot => self.projectile_count += 1.0,
            HighCaliber => self.damage_bonus += 1.0,
            Piercing => self.pierce += 1.0,
            Velocity => self.proj_speed_mult *= 1.25,
            Swift => self.move_speed_mult *= 1.12,
            Vitality => self.max_hp_bonus += 1.0,
            Adrenaline => self.dash_cooldown_mult *= 0.8,
            BiggerBang => {
                self.detonate_radius_mult *= 1.25;
                self.detonate_damage_bonus += 1.0;
            }
            Siphon => self.lifesteal_chance = 0.4_f64.min(self.lifesteal_chance + 0.06),
            Deadeye => self.crit_chance = 0.75_f64.min(self.crit_chance + 0.12),
            Magnetism => self.magnet_mult *= 1.4,
            FocusFlow => self.focus_cooldown_mult *= 0.8,
            Thorns => self.thorns_damage += 2.0,
            Executioner => {
                self.crit_chance = 0.75_f64.min(self.crit_chance + 0.06);
                self.crit_mult += 0.3;
            }
            Ricochet => self.bounce_count += 1.0,
            ChainLightning => self.chain_count += 2.0,
            ExplosiveRounds => {
                self.explode_on_hit = true;
                self.explode_radius = self.explode_radius.max(70.0);
            }
            HomingRounds => self.homing_turn += 4.0,
            Orbitals => self.orbital_count += 1.0,
            Overcharge => {
                self.overcharge_every =
                    if self.overcharge_every == 0.0 { 5.0 } else { 3.0_f64.max(self.overcharge_every - 1.0) };
            }
            GlassCore => {
                self.damage_bonus += 3.0;
                self.max_hp_bonus -= 1.0;
            }
            Napalm => self.explode_radius += 25.0,
            TeslaCapacitor => self.chain_count += 1.0,
            GyroRounds => self.homing_turn += 2.0,
            Bloodlust => self.lifesteal_chance = 0.4_f64.min(self.lifesteal_chance + 0.08),
            HeavyRounds => self.damage_bonus += 2.0,
            Tachyon => self.proj_speed_mult *= 1.3,
        }
    }
}

/// How often each card was taken, in the order they were first taken (a save keeps that order).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stacks(pub Vec<(UpgradeId, u32)>);

impl Stacks {
    pub fn of(&self, id: UpgradeId) -> u32 {
        self.0.iter().find(|(had, _)| *had == id).map_or(0, |(_, n)| *n)
    }

    pub fn set(&mut self, id: UpgradeId, n: u32) {
        match self.0.iter_mut().find(|(had, _)| *had == id) {
            Some(entry) => entry.1 = n,
            None => self.0.push((id, n)),
        }
    }
}

/// A card offered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    pub id: UpgradeId,
    /// Stacks the player already has.
    pub owned: u32,
}

/// Up to `count` cards that are not at their most, the rare ones likelier after a boss.
pub fn roll(stacks: &Stacks, count: usize, boss_reward: bool, rng: &mut i32) -> Vec<Choice> {
    let mut weighted: Vec<(f64, Choice)> = UPGRADES
        .iter()
        .filter(|d| stacks.of(d.id) < d.max_stacks)
        .map(|d| {
            let boost = if d.rarity == Rarity::Rare { if boss_reward { 2.2 } else { 0.8 } } else { 1.0 };
            (kit::js::mulberry32(rng) * boost, Choice { id: d.id, owned: stacks.of(d.id) })
        })
        .collect();
    // The highest first, and equals as the table has them: the keys are not negative.
    kit::js::sort_few(&mut weighted, |(key, _)| u64::MAX - key.to_bits());
    weighted.into_iter().take(count).map(|(_, choice)| choice).collect()
}
