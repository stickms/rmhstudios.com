//! `engine/level-up-system.ts`. Its draws come from `world.rng`, lent beside the lists.

use kit::data::Text;

use super::rng::Rng;
use super::store::UpgradeChoice;
use super::types::{CatalystState, PassiveState, WeaponState};

#[derive(Clone, Copy, Debug)]
pub struct Evolution {
    pub weapon_id: Text,
    pub evolved_id: Text,
    pub consumed_catalyst_id: Text,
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
    todo!()
}
pub fn check_evolution(weapons: &[WeaponState], catalysts: &[CatalystState]) -> Option<Evolution> {
    todo!()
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
    todo!()
}
