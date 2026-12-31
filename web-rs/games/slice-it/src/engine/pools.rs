//! Which leaderboard a run lands on (`pools.ts`).

use super::modifiers::active_modifier_keys;
use super::types::Modifiers;

kit::names!(
    /// The pools, in escalating order.
    ModPool { None = "none", Standard = "standard", Challenge = "challenge" }
);

pub const MOD_POOLS: [ModPool; 3] = [ModPool::None, ModPool::Standard, ModPool::Challenge];
pub const DEFAULT_MOD_POOL: ModPool = ModPool::None;

/// What changes what a player sees, or how tight the windows are.
pub const CHALLENGE_MODIFIERS: [&str; 7] =
    ["invisible", "spin", "strictTiming", "lenientTiming", "oneTrack", "switching", "bombs"];

pub fn pool_of(modifiers: Option<&Modifiers>) -> ModPool {
    let Some(modifiers) = modifiers else { return ModPool::None };
    if CHALLENGE_MODIFIERS.iter().any(|key| modifiers.flag(key)) {
        return ModPool::Challenge;
    }
    if active_modifier_keys(modifiers).is_empty() { ModPool::None } else { ModPool::Standard }
}

/// The pool of a stored row: its modifiers and its `speedMod` column.
pub fn pool_of_stored_row(modifiers: Option<&Modifiers>, speed_mod: Option<f64>) -> ModPool {
    let modifiers = modifiers.copied().unwrap_or_default();
    if CHALLENGE_MODIFIERS.iter().any(|key| modifiers.flag(key)) {
        return ModPool::Challenge;
    }
    let ran_early = modifiers.sudden_death || modifiers.is_perfectionist() || modifiers.health_gauge;
    if ran_early || speed_mod.unwrap_or(1.0) != 1.0 || modifiers.speed != 1.0 {
        return ModPool::Standard;
    }
    ModPool::None
}

pub fn difficulty_of_stored_row(modifiers: Option<&Modifiers>) -> &'static str {
    modifiers.map_or("normal", |m| m.difficulty.word())
}

/// A pool from a column or a query, `none` for anything else (`toModPool`).
pub fn to_mod_pool(value: &str) -> ModPool {
    MOD_POOLS.into_iter().find(|pool| pool.word() == value).unwrap_or(DEFAULT_MOD_POOL)
}
