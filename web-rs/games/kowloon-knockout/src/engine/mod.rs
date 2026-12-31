//! The rules, function for function as `lib/kowloon-knockout/game/` has them: the same order of draws and of sums.
//! `Math.random()` and `Date.now()` are handed in, so that a game can be played again.

pub mod ai;
pub mod combat;
pub mod fighter;
pub mod input;
pub mod maths;
pub mod tables;
pub mod training;
pub mod world;

use std::sync::LazyLock;

pub use tables::{Class, ComboDef, FighterDef, ModelDef, Punch, PunchDef, Stats};

pub static TABLES: LazyLock<tables::Tables> = LazyLock::new(|| {
    use kit::data::{List, Text};
    use tables::{Class, ComboDef, FighterDef, ModelDef, Punch, PunchDef, Stats, Tables};
    kit::table!("tables")
});

pub fn fighter_def(class: Class) -> &'static FighterDef {
    // The table is in the roster's order, which is the order of `Class`.
    &TABLES.fighters.0[class as usize]
}

pub fn punch_def(punch: Punch) -> &'static PunchDef {
    &TABLES.punches.0[punch as usize]
}

/// `ALL_FIGHTERS`.
pub fn classes() -> impl Iterator<Item = Class> {
    TABLES.fighters.0.iter().map(|def| def.id)
}

pub const DEFAULT_MODEL: &str = "ybot";

/// `sanitizeFighterModelId`: an id that is not in the roster is the Y-Bot.
pub fn model(id: &str) -> &'static ModelDef {
    let models = TABLES.models.0;
    models.iter().find(|model| model.id.0 == id).unwrap_or(&models[0])
}
