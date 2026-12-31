//! The tables, in the program as they are.

use std::sync::LazyLock;

use kit::data::{List, Map, Text};
use kit::table;

pub use super::tables::*;

pub static SOURCES: List<Source> = table!("sources");
pub static BLESSINGS: List<Blessing> = table!("blessings");
pub static LEGACY: List<Legacy> = table!("legacy");
pub static TROPHIES: List<Trophy> = table!("trophies");
pub static WORLD: World = table!("world");

type ByName = Vec<(&'static str, u16)>;

fn named(ids: impl Iterator<Item = &'static str>) -> ByName {
    let mut all: ByName = ids.zip(0..).collect();
    all.sort_unstable_by(|a, b| a.0.cmp(b.0));
    all
}

fn at(all: &ByName, id: &str) -> Option<usize> {
    all.binary_search_by(|(had, _)| (*had).cmp(id)).ok().map(|i| usize::from(all[i].1))
}

static BLESSING_NAMES: LazyLock<ByName> = LazyLock::new(|| named(BLESSINGS.iter().map(|b| b.id.0)));
static TROPHY_NAMES: LazyLock<ByName> = LazyLock::new(|| named(TROPHIES.iter().map(|t| t.id.0)));

pub fn blessing(id: &str) -> Option<&'static Blessing> {
    at(&BLESSING_NAMES, id).map(|i| &BLESSINGS.0[i])
}

pub fn trophy(id: &str) -> Option<&'static Trophy> {
    at(&TROPHY_NAMES, id).map(|i| &TROPHIES.0[i])
}

pub fn legacy(id: &str) -> Option<&'static Legacy> {
    LEGACY.0.iter().find(|rung| rung.id.0 == id)
}

pub fn source(id: &str) -> Option<&'static Source> {
    SOURCES.0.iter().find(|source| source.id.0 == id)
}

pub fn globe(index: f64) -> Option<&'static Globe> {
    WORLD.globes.0.iter().find(|globe| f64::from(globe.index) == index)
}

pub fn seed(id: &str) -> Option<&'static Seed> {
    WORLD.seeds.0.iter().find(|seed| seed.id.0 == id)
}

/// Plain earth for a soil nobody has heard of.
pub fn soil(id: &str) -> &'static Soil {
    WORLD.soils.0.iter().find(|soil| soil.id.0 == id).unwrap_or(&WORLD.soils.0[0])
}

pub fn saint(id: &str) -> Option<&'static Saint> {
    WORLD.saints.0.iter().find(|saint| saint.id.0 == id)
}

pub fn good(id: &str) -> Option<&'static Good> {
    WORLD.goods.0.iter().find(|good| good.id.0 == id)
}

pub fn prayer(id: &str) -> Option<&'static Prayer> {
    WORLD.prayers.0.iter().find(|prayer| prayer.id.0 == id)
}

/// Plain manna for a kind nobody has heard of.
pub fn manna_kind(id: &str) -> &'static MannaKind {
    WORLD.manna.0.iter().find(|kind| kind.id.0 == id).unwrap_or(&WORLD.manna.0[0])
}
