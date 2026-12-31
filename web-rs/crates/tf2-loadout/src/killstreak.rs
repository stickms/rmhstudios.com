//! Killstreak kits: the sheen that sweeps over a weapon, and the killstreaker, whose particles are at the wearer's eyes
//! in the sheen's colour during a streak of five kills or more.

use crate::catalog::LISTS;
use crate::models::Team;
pub use crate::tables::{Killstreaker, Sheen};

/// Kills in a streak at which the killstreaker shows, and at which it grows.
pub const STREAK_LEVELS: [u32; 2] = [5, 10];

pub fn sheens() -> &'static [Sheen] {
    LISTS.sheens.0
}
pub fn killstreakers() -> &'static [Killstreaker] {
    LISTS.streakers.0
}
pub fn sheen(id: i32) -> Option<&'static Sheen> {
    sheens().iter().find(|sheen| sheen.id == id)
}
pub fn killstreaker(id: i32) -> Option<&'static Killstreaker> {
    killstreakers().iter().find(|streaker| streaker.id == id)
}

/// A sheen's colour, 0 to 1 as sRGB.
pub fn sheen_color(id: i32, team: Team) -> Option<[f64; 3]> {
    let sheen = sheen(id)?;
    let rgb = if team == Team::Blu { sheen.blu } else { sheen.red };
    Some(std::array::from_fn(|i| f64::from(rgb.get(i).copied().unwrap_or(0)) / 255.0))
}

/// The particle system of a killstreaker after so many kills.
pub fn killstreaker_system(id: i32, kills: u32) -> Option<String> {
    let tier = killstreaker(id).filter(|_| kills >= STREAK_LEVELS[0])?.tier;
    Some(system(tier, kills >= STREAK_LEVELS[1]))
}

/// Every one a killstreaker can start.
pub fn killstreaker_systems() -> impl Iterator<Item = String> {
    killstreakers().iter().flat_map(|streaker| [false, true].map(|grown| system(streaker.tier, grown)))
}

fn system(tier: i32, grown: bool) -> String {
    ["killstreak_t", &tier.to_string(), if grown { "_lvl2" } else { "_lvl1" }].concat()
}
