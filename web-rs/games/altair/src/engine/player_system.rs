//! `engine/player-system.ts`. `positionHistoryAccum` is `SimRuntime::position_history_accum`.

use kit::data::Text;

use super::store::PlayerStats;
use super::types::{EnemyEntity, GameWorld, PassiveState, Rec, WeaponState};

#[derive(Clone, Debug, Default)]
pub struct ClassAbilityState {
    pub ability1_timer: f64,
    pub ability2_timer: f64,
    pub shield_timer: Option<f64>,
    pub rally_cry_speed_timer: Option<f64>,
    pub mana_surge_charges: Option<f64>,
    pub miasma_trail_timer: Option<f64>,
    pub pandemic_chain_count: Option<f64>,
    pub pandemic_chain_timer: Option<f64>,
    pub savage_slam_active: bool,
    pub savage_slam_timer: Option<f64>,
    pub time_dilation_applied: bool,
    pub lifesteal_accum: Option<f64>,
    pub blood_nova_kill_heal_accum: Option<f64>,
}

pub fn create_class_ability_state() -> ClassAbilityState {
    todo!()
}
pub fn update_player(world: &mut GameWorld, class_id: Text, stats: PlayerStats, delta: f64, history_accum: &mut f64) {
    todo!()
}
pub fn compute_effective_stats(
    class_id: Text,
    level: f64,
    weapons: &[WeaponState],
    passives: &[PassiveState],
    meta_bonuses: &Rec,
) -> PlayerStats {
    todo!()
}
/// Changes `state` in place (the TypeScript returns it).
pub fn update_class_abilities(
    world: &mut GameWorld,
    class_id: Text,
    stats: PlayerStats,
    level: f64,
    delta: f64,
    state: &mut ClassAbilityState,
) {
    todo!()
}
pub fn get_knight_speed_bonus(state: &ClassAbilityState) -> f64 {
    todo!()
}
/// (damage_mul, area_mul)
pub fn consume_mana_surge_charge(state: &mut ClassAbilityState) -> Option<(f64, f64)> {
    todo!()
}
pub fn has_mana_surge_charges(state: &ClassAbilityState) -> bool {
    todo!()
}
pub fn try_transfer_hunters_mark(world: &mut GameWorld, dead: &EnemyEntity) -> bool {
    todo!()
}
/// (bonus_might, bonus_attack_speed)
pub fn get_berserker_bonuses(hp: f64, max_hp: f64) -> (f64, f64) {
    todo!()
}
pub fn try_raise_dead(world: &mut GameWorld, x: f64, y: f64, stats: PlayerStats, level: f64) {
    todo!()
}
pub fn process_sanguine_feast(state: &mut ClassAbilityState, damage_dealt: f64, hp: f64, max_hp: f64) {
    todo!()
}
pub fn report_blood_nova_kill(state: &mut ClassAbilityState) {
    todo!()
}
