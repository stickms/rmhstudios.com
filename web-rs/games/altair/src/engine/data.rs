//! The tables (`data/*.json`, from `engine/data/*.ts` by `pnpm games:tables`), and the sums the data files do
//! (`data/scaling.ts`, `data/heat.ts`, `data/waves.ts` `getSpawnBudget`).

use kit::data::{List, Map, Text};

pub use super::tables::*;

pub static BOSSES: List<BossDef> = kit::table!("bosses");
pub static CATALYSTS: List<CatalystDef> = kit::table!("catalysts");
pub static CLASSES: List<ClassDef> = kit::table!("classes");
pub static CODEX: List<CodexEntry> = kit::table!("codex");
pub static ENEMIES: List<EnemyDef> = kit::table!("enemies");
pub static META_UPGRADES: List<MetaUpgradeDef> = kit::table!("metaUpgrades");
pub static PASSIVES: List<PassiveDef> = kit::table!("passives");
pub static WAVES: Waves = kit::table!("waves");
pub static WEAPONS: Weapons = kit::table!("weapons");
pub static SPRITES: Sprites = kit::table!("sprites");

pub fn enemy(id: &str) -> Option<&'static EnemyDef> {
    ENEMIES.0.iter().find(|d| d.id.0 == id)
}
pub fn boss(id: &str) -> Option<&'static BossDef> {
    BOSSES.0.iter().find(|d| d.id.0 == id)
}
pub fn class(id: &str) -> Option<&'static ClassDef> {
    CLASSES.0.iter().find(|d| d.id.0 == id)
}
pub fn catalyst(id: &str) -> Option<&'static CatalystDef> {
    CATALYSTS.0.iter().find(|d| d.id.0 == id)
}
pub fn passive(id: &str) -> Option<&'static PassiveDef> {
    PASSIVES.0.iter().find(|d| d.id.0 == id)
}
pub fn weapon(id: &str) -> Option<&'static WeaponDef> {
    WEAPONS.weapons.0.iter().find(|d| d.id.0 == id)
}
pub fn evolved_weapon(id: &str) -> Option<&'static EvolvedWeaponDef> {
    WEAPONS.evolved.0.iter().find(|d| d.id.0 == id)
}

/// The tables' own `Text` for an id that came from outside (a save, a log, a snapshot). None if no table has it.
pub fn intern(id: &str) -> Option<Text> {
    enemy(id)
        .map(|d| d.id)
        .or_else(|| boss(id).map(|d| d.id))
        .or_else(|| class(id).map(|d| d.id))
        .or_else(|| weapon(id).map(|d| d.id))
        .or_else(|| evolved_weapon(id).map(|d| d.id))
        .or_else(|| passive(id).map(|d| d.id))
        .or_else(|| catalyst(id).map(|d| d.id))
}

pub fn get_hp_scale(time_minutes: f64) -> f64 {
    let t = time_minutes;
    1.0 + t * 0.15 + t * t * 0.014 + t * t * t * 0.0004
}
pub fn get_damage_scale(time_minutes: f64) -> f64 {
    let t = time_minutes;
    1.0 + t * 0.08 + t * t * 0.001
}
pub fn get_speed_scale(time_minutes: f64) -> f64 {
    let t = time_minutes;
    1.0 + t * 0.02 + t * t * 0.0005
}
pub fn get_xp_scale(_time_minutes: f64) -> f64 {
    1.0
}
/// `data/waves.ts` `getSpawnBudget`, the one the wave director imports.
pub fn get_spawn_budget(time_minutes: f64) -> f64 {
    let t = time_minutes;
    3.0 + t * 2.0 + t * t * 0.25 + t * t * t * 0.005
}
/// `data/scaling.ts` `getSpawnBudget`.
pub fn get_scaling_spawn_budget(time_minutes: f64) -> f64 {
    get_spawn_budget(time_minutes)
}

#[derive(Clone, Copy, Debug)]
pub struct HeatModifiers {
    pub hp: f64,
    pub damage: f64,
    pub speed: f64,
    pub spawn: f64,
    pub boss_hp: f64,
    pub payout: f64,
}

/// A value that is not a number in the TypeScript is passed as NaN.
pub fn clamp_heat(heat: f64) -> f64 {
    if !heat.is_finite() {
        return 0.0;
    }
    heat.trunc().clamp(0.0, WAVES.heat_max)
}
pub fn heat_modifiers(heat: f64) -> HeatModifiers {
    let h = clamp_heat(heat);
    HeatModifiers {
        hp: 1.0 + 0.1 * h,
        damage: 1.0 + 0.05 * h,
        speed: 1.0 + 0.01 * h,
        spawn: 1.0 + 0.04 * h,
        boss_hp: 1.0 + 0.12 * h,
        payout: 1.0 + 0.12 * h,
    }
}
pub fn unlocked_heat(cleared_tiers: &[f64]) -> f64 {
    let best = cleared_tiers.iter().fold(-1.0, |best: f64, t| best.max(clamp_heat(*t)));
    (best + 1.0).min(WAVES.heat_max)
}
