//! Map entity classes (`sim/logic.ts`, `sim/entities/`). The logic entities are here; triggers and pickups are
//! `game::triggers` and `game::pickups`. Objectives and effects are not written.

mod logic;
pub use logic::*;

use super::world::Factory;

/// Every class this crate has, by classname.
pub fn factories() -> impl Iterator<Item = (String, Factory)> {
    logic::FACTORIES
        .iter()
        .chain(&super::triggers::FACTORIES)
        .chain(&super::pickups::FACTORIES)
        .map(|&(name, f)| (name.to_owned(), f))
}
