//! `engine/status-effects.ts`.

use super::types::{EnemyEntity, StatusEffect, StatusType};

pub fn apply_status_effect(
    effects: &mut Vec<StatusEffect>,
    kind: StatusType,
    duration: f64,
    magnitude: f64,
    source_id: Option<u32>,
) {
    todo!()
}
pub fn remove_status_effect(effects: &mut Vec<StatusEffect>, kind: StatusType) {
    todo!()
}
pub fn has_effect(effects: &[StatusEffect], kind: StatusType) -> bool {
    todo!()
}
pub fn get_effect_magnitude(effects: &[StatusEffect], kind: StatusType) -> f64 {
    todo!()
}
pub fn get_slow_factor(effects: &[StatusEffect]) -> f64 {
    todo!()
}
pub fn is_immobilized(effects: &[StatusEffect]) -> bool {
    todo!()
}
pub fn is_intangible(effects: &[StatusEffect]) -> bool {
    todo!()
}
pub fn is_marked(effects: &[StatusEffect]) -> bool {
    todo!()
}
pub fn get_mark_multiplier(effects: &[StatusEffect], is_boss: bool) -> f64 {
    todo!()
}
/// (speed_mul, damage_mul)
pub fn get_empower_bonuses(effects: &[StatusEffect]) -> (f64, f64) {
    todo!()
}
pub fn tick_status_effects(effects: &mut Vec<StatusEffect>, delta: f64) {
    todo!()
}
pub fn process_poison(effects: &[StatusEffect], delta: f64) -> f64 {
    todo!()
}
pub fn process_enemy_status_damage(enemy: &mut EnemyEntity, delta: f64) -> f64 {
    todo!()
}
pub fn apply_poison(effects: &mut Vec<StatusEffect>, dps: f64, duration: f64, source_id: Option<u32>) {
    todo!()
}
pub fn apply_slow(effects: &mut Vec<StatusEffect>, slow_percent: f64, duration: f64, source_id: Option<u32>) {
    todo!()
}
pub fn apply_stun(effects: &mut Vec<StatusEffect>, duration: f64, source_id: Option<u32>) {
    todo!()
}
pub fn apply_freeze(effects: &mut Vec<StatusEffect>, duration: f64, source_id: Option<u32>) {
    todo!()
}
pub fn apply_curse(effects: &mut Vec<StatusEffect>, slow_percent: f64, duration: f64, source_id: Option<u32>) {
    todo!()
}
pub fn apply_mark(effects: &mut Vec<StatusEffect>, bonus_damage_percent: f64, duration: f64, source_id: Option<u32>) {
    todo!()
}
pub fn apply_empower(effects: &mut Vec<StatusEffect>, speed_bonus: f64, duration: f64, source_id: Option<u32>) {
    todo!()
}
pub fn apply_intangible(effects: &mut Vec<StatusEffect>, duration: f64, source_id: Option<u32>) {
    todo!()
}
