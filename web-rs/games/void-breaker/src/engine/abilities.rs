//! The abilities that open as the waves go (`engine/abilityProgression.ts`).

use super::data::{ABILITIES, ability};
use super::tables::{AbilityDef, AbilityId};

#[derive(Clone, Debug, Default)]
pub struct Abilities {
    /// In the order they were opened.
    pub unlocked: Vec<AbilityId>,
    pub void_pulse_cooldown: f64,
    pub phase_shift_cooldown: f64,
    pub phase_shift_active: bool,
    pub phase_shift_timer: f64,
    pub reflect_shield_cooldown: f64,
    pub reflect_shield_active: bool,
    pub reflect_shield_timer: f64,
    pub ally_synergy_cooldown: f64,
    pub ally_synergy_active: bool,
    pub ally_synergy_timer: f64,
    checked_waves: Vec<i32>,
    /// To be told of.
    pub pending: Vec<&'static AbilityDef>,
}

impl Abilities {
    pub fn new() -> Self {
        Self { unlocked: vec![AbilityId::Dash, AbilityId::Focus], ..Self::default() }
    }

    /// At a wave's start: what has just opened.
    pub fn check_unlocks(&mut self, wave: i32) -> Vec<&'static AbilityDef> {
        if self.checked_waves.contains(&wave) {
            return Vec::new();
        }
        self.checked_waves.push(wave);
        let mut newly = Vec::new();
        for def in &ABILITIES {
            if def.wave == wave && !self.unlocked.contains(&def.id) {
                self.unlocked.push(def.id);
                newly.push(def);
            }
        }
        self.pending.extend(&newly);
        newly
    }

    pub fn is_unlocked(&self, id: AbilityId) -> bool {
        self.unlocked.contains(&id)
    }

    pub fn try_void_pulse(&mut self) -> bool {
        if !self.is_unlocked(AbilityId::VoidPulse) || self.void_pulse_cooldown > 0.0 {
            return false;
        }
        self.void_pulse_cooldown = ability(AbilityId::VoidPulse).cooldown;
        true
    }

    pub fn try_phase_shift(&mut self) -> bool {
        if !self.is_unlocked(AbilityId::PhaseShift) || self.phase_shift_cooldown > 0.0 || self.phase_shift_active {
            return false;
        }
        self.phase_shift_active = true;
        self.phase_shift_timer = ability(AbilityId::PhaseShift).duration;
        true
    }

    pub fn try_reflect_shield(&mut self) -> bool {
        if !self.is_unlocked(AbilityId::ReflectShield)
            || self.reflect_shield_cooldown > 0.0
            || self.reflect_shield_active
        {
            return false;
        }
        self.reflect_shield_active = true;
        self.reflect_shield_timer = ability(AbilityId::ReflectShield).duration;
        true
    }

    pub fn try_ally_synergy(&mut self) -> bool {
        if !self.is_unlocked(AbilityId::AllySynergy) || self.ally_synergy_cooldown > 0.0 || self.ally_synergy_active {
            return false;
        }
        self.ally_synergy_active = true;
        self.ally_synergy_timer = ability(AbilityId::AllySynergy).duration;
        true
    }

    pub fn update(&mut self, dt: f64) {
        if self.void_pulse_cooldown > 0.0 {
            self.void_pulse_cooldown -= dt;
        }
        timed(
            dt,
            AbilityId::PhaseShift,
            &mut self.phase_shift_cooldown,
            &mut self.phase_shift_active,
            &mut self.phase_shift_timer,
        );
        timed(
            dt,
            AbilityId::ReflectShield,
            &mut self.reflect_shield_cooldown,
            &mut self.reflect_shield_active,
            &mut self.reflect_shield_timer,
        );
        timed(
            dt,
            AbilityId::AllySynergy,
            &mut self.ally_synergy_cooldown,
            &mut self.ally_synergy_active,
            &mut self.ally_synergy_timer,
        );
    }
}

fn timed(dt: f64, id: AbilityId, cooldown: &mut f64, active: &mut bool, timer: &mut f64) {
    if *cooldown > 0.0 {
        *cooldown -= dt;
    }
    if *active {
        *timer -= dt;
        if *timer <= 0.0 {
            *active = false;
            *cooldown = ability(id).cooldown;
        }
    }
}
