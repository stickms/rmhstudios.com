//! Map entity classes (`sim/logic.ts`, `sim/entities/`). Written: the logic entities. Doors, triggers,
//! pickups, objectives and effects are not.

mod logic;
pub use logic::*;

use super::world::Factory;

/// Every class this crate has, by classname.
pub fn factories() -> impl Iterator<Item = (String, Factory)> {
    logic::FACTORIES.iter().map(|&(name, f)| (name.to_owned(), f))
}
