//! Map entity classes (`sim/logic.ts`, `sim/entities/`). The logic entities are here; triggers and pickups are
//! `game::triggers` and `game::pickups`. Brushes and movers are here too; the control points and rounds are
//! `game::objectives`. Effects are not written.

mod brushes;
mod logic;
mod movers;
pub use brushes::{AreaPortal, FuncBrush, FuncIllusionary, FuncRenderVolume, FuncWallToggle};
pub use logic::*;
pub use movers::{Kind, Mover, TS_AT_BOTTOM, TS_AT_TOP, TS_GOING_DOWN, TS_GOING_UP};

use super::world::Factory;

/// Every class this crate has, by classname.
pub fn factories() -> impl Iterator<Item = (String, Factory)> {
    logic::FACTORIES
        .iter()
        .chain(&brushes::FACTORIES)
        .chain(&movers::FACTORIES)
        .chain(&super::triggers::FACTORIES)
        .chain(&super::pickups::FACTORIES)
        .map(|&(name, f)| (name.to_owned(), f))
}
