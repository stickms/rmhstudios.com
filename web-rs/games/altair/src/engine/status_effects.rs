//! `engine/status-effects.ts`.
// The negated comparisons keep what the TypeScript does with NaN.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use super::types::{EnemyEntity, StatusEffect, StatusType};

fn find(effects: &[StatusEffect], kind: StatusType) -> Option<&StatusEffect> {
    effects.iter().find(|e| e.kind == kind)
}

/// Refreshes duration if already present.
pub fn apply_status_effect(
    effects: &mut Vec<StatusEffect>,
    kind: StatusType,
    duration: f64,
    magnitude: f64,
    source_id: Option<u32>,
) {
    if let Some(existing) = effects.iter_mut().find(|e| e.kind == kind) {
        existing.duration = existing.duration.max(duration);
        existing.magnitude = existing.magnitude.max(magnitude);
        if source_id.is_some() {
            existing.source_id = source_id;
        }
    } else {
        effects.push(StatusEffect { kind, duration, magnitude, source_id });
    }
}

pub fn remove_status_effect(effects: &mut Vec<StatusEffect>, kind: StatusType) {
    effects.retain(|e| e.kind != kind);
}

pub fn has_effect(effects: &[StatusEffect], kind: StatusType) -> bool {
    find(effects, kind).is_some()
}

pub fn get_effect_magnitude(effects: &[StatusEffect], kind: StatusType) -> f64 {
    find(effects, kind).map_or(0.0, |e| e.magnitude)
}

/// The cumulative slow factor (0 = no slow, 1 = fully stopped), capped at 90%.
pub fn get_slow_factor(effects: &[StatusEffect]) -> f64 {
    let mut slow = 0.0;
    for e in effects {
        if e.kind == StatusType::Slow {
            slow += e.magnitude;
        }
        if e.kind == StatusType::Curse {
            slow += e.magnitude;
        }
    }
    f64::min(slow, 0.9)
}

pub fn is_immobilized(effects: &[StatusEffect]) -> bool {
    effects.iter().any(|e| e.kind == StatusType::Stun || e.kind == StatusType::Freeze)
}

pub fn is_intangible(effects: &[StatusEffect]) -> bool {
    has_effect(effects, StatusType::Intangible)
}

pub fn is_marked(effects: &[StatusEffect]) -> bool {
    has_effect(effects, StatusType::Mark)
}

pub fn get_mark_multiplier(effects: &[StatusEffect], is_boss: bool) -> f64 {
    match find(effects, StatusType::Mark) {
        None => 1.0,
        // Bosses take a reduced mark bonus.
        Some(_) if is_boss => 1.2,
        Some(mark) => 1.0 + mark.magnitude,
    }
}

/// (speed_mul, damage_mul)
pub fn get_empower_bonuses(effects: &[StatusEffect]) -> (f64, f64) {
    match find(effects, StatusType::Empower) {
        None => (1.0, 1.0),
        Some(emp) => (1.0 + emp.magnitude, 1.0 + emp.magnitude * 0.8),
    }
}

pub fn tick_status_effects(effects: &mut Vec<StatusEffect>, delta: f64) {
    effects.retain_mut(|e| {
        e.duration -= delta;
        !(e.duration <= 0.0)
    });
}

/// Total poison damage this frame; a poison's magnitude is damage per second.
pub fn process_poison(effects: &[StatusEffect], delta: f64) -> f64 {
    let mut total = 0.0;
    for e in effects {
        if e.kind == StatusType::Poison {
            total += e.magnitude * delta;
        }
    }
    total
}

pub fn process_enemy_status_damage(enemy: &mut EnemyEntity, delta: f64) -> f64 {
    let poison = process_poison(&enemy.status_effects, delta);
    if poison > 0.0 {
        enemy.hp -= poison;
        if poison >= 1.0 {
            enemy.flash_timer = enemy.flash_timer.max(0.05);
        }
    }
    poison
}

pub fn apply_poison(effects: &mut Vec<StatusEffect>, dps: f64, duration: f64, source_id: Option<u32>) {
    apply_status_effect(effects, StatusType::Poison, duration, dps, source_id);
}
pub fn apply_slow(effects: &mut Vec<StatusEffect>, slow_percent: f64, duration: f64, source_id: Option<u32>) {
    apply_status_effect(effects, StatusType::Slow, duration, slow_percent, source_id);
}
pub fn apply_stun(effects: &mut Vec<StatusEffect>, duration: f64, source_id: Option<u32>) {
    apply_status_effect(effects, StatusType::Stun, duration, 1.0, source_id);
}
pub fn apply_freeze(effects: &mut Vec<StatusEffect>, duration: f64, source_id: Option<u32>) {
    apply_status_effect(effects, StatusType::Freeze, duration, 1.0, source_id);
}
/// Slow and damage reduction.
pub fn apply_curse(effects: &mut Vec<StatusEffect>, slow_percent: f64, duration: f64, source_id: Option<u32>) {
    apply_status_effect(effects, StatusType::Curse, duration, slow_percent, source_id);
}
pub fn apply_mark(effects: &mut Vec<StatusEffect>, bonus_damage_percent: f64, duration: f64, source_id: Option<u32>) {
    apply_status_effect(effects, StatusType::Mark, duration, bonus_damage_percent, source_id);
}
pub fn apply_empower(effects: &mut Vec<StatusEffect>, speed_bonus: f64, duration: f64, source_id: Option<u32>) {
    apply_status_effect(effects, StatusType::Empower, duration, speed_bonus, source_id);
}
pub fn apply_intangible(effects: &mut Vec<StatusEffect>, duration: f64, source_id: Option<u32>) {
    apply_status_effect(effects, StatusType::Intangible, duration, 1.0, source_id);
}
