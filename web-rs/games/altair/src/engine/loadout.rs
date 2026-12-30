//! `solo/loadout.ts`.

use super::data;
use super::solo_log::SoloLoadout;

pub const FIRST_CLEAR_BONUS: f64 = 200.0;

/// `heat` is 0 when absent.
pub fn final_coins_for(run_coins: f64, greed_level: f64, double_time: bool, heat: f64) -> f64 {
    (run_coins * (1.0 + greed_level * 0.1) * (if double_time { 1.5 } else { 1.0 }) * data::heat_modifiers(heat).payout)
        .floor()
}
/// `upgrades`: (id, level) of the save.
pub fn loadout_from_upgrades(upgrades: &[(String, f64)]) -> SoloLoadout {
    todo!()
}
