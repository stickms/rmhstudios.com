//! The shapes of the tables, which `build.rs` reads too (`data/*.json`, written by `pnpm games:tables tf2-loadout`).

use kit::data::{List, Text};
use serde::Deserialize;

/// A tier of items and the colours the game's HUD gives it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tier {
    /// What items call it.
    pub name: Text,
    /// What weapons call it: the game's "grade".
    pub weapon_name: Text,
    pub rgb: List<u8>,
    /// On a dimmed tile, and behind an item.
    pub dim: List<u8>,
}

/// The colour a killstreak kit draws a weapon and its killstreaker in, for each team.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sheen {
    pub id: i32,
    pub name: Text,
    pub red: List<u8>,
    pub blu: List<u8>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Killstreaker {
    pub id: i32,
    pub name: Text,
    /// The number in its particle systems' names.
    pub tier: i32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lists {
    /// What each class has before anything is changed, in the classes' order. An item a catalog lacks is passed over.
    pub stock: List<List<i32>>,
    /// The game's colour for each quality, in the qualities' order.
    pub qualities: List<Text>,
    /// In the rarities' order.
    pub rarities: List<Tier>,
    pub sheens: List<Sheen>,
    pub streakers: List<Killstreaker>,
    /// Of a war paint, best to worst: the first is level 1.
    pub wear: List<Text>,
    /// Which build of the models is asked for. It is in their addresses, so that a new one is fetched.
    pub builder: i32,
}
