//! The numbers the game plays by (`engine/data.ts`), compiled in.

pub use super::tables::*;
use kit::data::{List, Text};

pub static RULES: Rules = kit::table!("rules");
pub static LOOKS: Looks = kit::table!("looks");
pub static ART: Art = kit::table!("art");

// The board (`BOARD`): the logical size of the playfield, which the canvas scales to fit.
pub const WIDTH: f64 = 1200.0;
pub const HEIGHT: f64 = 780.0;
pub const CELL: f64 = 60.0;
pub const COLS: i32 = 20;
pub const ROWS: i32 = 13;

/// The fixed simulation step, seconds.
pub const STEP_S: f64 = 1.0 / 60.0;

pub const TOWERS: [TowerType; 8] = {
    use TowerType as T;
    [T::Synapse, T::Suppressor, T::Cautery, T::Centrifuge, T::Defibrillator, T::Lobotomizer, T::Echo, T::Biobank]
};

pub fn tower(of: TowerType) -> &'static TowerDef {
    &RULES.towers.0[of as usize]
}

pub fn enemy(of: EnemyType) -> &'static EnemyDef {
    &RULES.enemies.0[of as usize]
}

pub fn map(of: MapId) -> &'static MapDef {
    &RULES.maps.0[of as usize]
}

pub const MAPS: [MapId; 3] = [MapId::Intake, MapId::Vault, MapId::Theatre];

/// HP multiplier for a wave (`hpScale`).
pub fn hp_scale(wave: i32) -> f64 {
    let table = RULES.hp.0;
    table[usize::try_from(wave - 1).unwrap_or(0).min(table.len() - 1)]
}

/// Bounty multiplier for a wave.
pub fn bounty_scale(wave: i32) -> f64 {
    1.0 + 0.005 * f64::from(wave - 1)
}

/// `Math.hypot` of two, as V8 sums it: the library's differs from it in the last bit, and a range is a comparison.
pub fn hypot(a: f64, b: f64) -> f64 {
    let (a, b) = (a.abs(), b.abs());
    let max = if a > b { a } else { b };
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut lost) = (0.0_f64, 0.0_f64);
    for x in [a, b] {
        let n = x / max;
        let summand = n * n - lost;
        let next = sum + summand;
        lost = (next - sum) - summand;
        sum = next;
    }
    sum.sqrt() * max
}
