//! The tables themselves (`data/*.json`, written from the TypeScript by `pnpm games:tables`), and what is looked up in
//! them.

use kit::data::{List, Map, Text};
use kit::table;

pub use super::tables::*;

// An angle of the TypeScript that is a quarter turn is written out as its number.
#[allow(clippy::approx_constant)]
pub static GAME: Game = table!("game");
pub static ART: Art = table!("art");

pub fn difficulty(of: Difficulty) -> &'static DifficultyMul {
    let found = GAME.difficulty.get(of.word());
    found.unwrap_or(&GAME.difficulty.0[0].1)
}

pub fn stats(of: CharId) -> &'static CharStat {
    let found = GAME.stats.get(of.word());
    found.unwrap_or(&GAME.stats.0[0].1)
}

pub fn character(of: CharId) -> &'static CharConfig {
    let found = GAME.chars.iter().find(|c| c.id == of);
    found.unwrap_or(&GAME.chars.0[0])
}

pub fn stage(index: usize) -> &'static StageDef {
    &GAME.stages.0[index.min(GAME.stages.len() - 1)]
}

pub fn theme(index: usize) -> &'static StageTheme {
    &GAME.themes.0[index.min(GAME.themes.len() - 1)]
}

pub fn shape(of: Shape) -> &'static ShapeDef {
    let found = GAME.shapes.get(of.word());
    found.unwrap_or(&GAME.shapes.0[0].1)
}

pub fn comments(event: &str) -> List<Text> {
    GAME.comments.get(event).copied().unwrap_or_default()
}

/// The words of `map`, for a list drawn in the TypeScript's order.
pub fn named<T>(map: &'static Map<T>, name: &str) -> Option<&'static T> {
    map.get(name)
}
