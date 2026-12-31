//! `solo/loadout.ts`.

use super::data;
use super::dmath::jround;
use super::solo_log::{SoloLoadout, meta_stat_keys};
use super::types::Rec;

pub const FIRST_CLEAR_BONUS: f64 = 200.0;

/// `heat` is 0 when absent.
pub fn final_coins_for(run_coins: f64, greed_level: f64, double_time: bool, heat: f64) -> f64 {
    (run_coins * (1.0 + greed_level * 0.1) * (if double_time { 1.5 } else { 1.0 }) * data::heat_modifiers(heat).payout)
        .floor()
}

/// `upgrades`: (id, level) of the save.
pub fn loadout_from_upgrades(upgrades: &[(String, f64)]) -> SoloLoadout {
    let level = |id: &str| {
        let max = data::META_UPGRADES.0.iter().find(|u| &*u.id == id).map_or(0.0, |u| u.max_level);
        match upgrades.iter().rev().find(|(had, _)| had == id) {
            Some((_, v)) if v.fract() == 0.0 && *v > 0.0 => v.min(max),
            _ => 0.0,
        }
    };

    let mut stats = Rec::default();
    for def in &data::META_UPGRADES {
        let at = level(&def.id);
        if at == 0.0 {
            continue;
        }
        for (stat, per_level) in def.effect_per_level.0 {
            if let Some(key) = meta_stat_keys().iter().copied().find(|key| *key == &**stat) {
                stats.set(key, jround((stats.num(key) + per_level * at) * 1e6) / 1e6);
            }
        }
    }

    SoloLoadout {
        rerolls: level("meta_reroll"),
        banishes: level("meta_banish"),
        revival: level("meta_revival"),
        extra_choice: level("meta_extra_choice") > 0.0,
        catalyst_affinity: level("meta_catalyst_affinity"),
        greed: level("meta_greed"),
        stats: (!stats.0.is_empty()).then_some(stats),
        heat: None,
    }
}
