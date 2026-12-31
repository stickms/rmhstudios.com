//! The shapes of the tables, which `build.rs` reads too. A field of a table that is not here stops the build.

use kit::data::{List, Text};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Building {
    pub id: Text,
    pub name: Text,
    pub cost: i64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Crop {
    pub id: Text,
    pub name: Text,
    pub seed_price: i64,
    pub stages: i64,
    pub stage_ms: i64,
    pub yield_item: Text,
    pub yield_qty: i64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub id: Text,
    pub name: Text,
    pub price: i64,
    #[serde(default)]
    pub contraband: bool,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Recipe {
    pub id: Text,
    pub name: Text,
    pub inputs: List<(Text, i64)>,
    pub output: Text,
    pub output_qty: i64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Weapon {
    pub id: Text,
    pub name: Text,
    pub inspired_by: Text,
    pub damage: f64,
    pub pellets: i64,
    pub fire_ticks: i64,
    pub magazine: i64,
    pub reload_ticks: i64,
    pub range: f64,
    pub spread: f64,
    pub falloff: f64,
    pub price: i64,
    pub ammo_price: i64,
    pub start_mags: i64,
    pub max_mags: i64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Officer {
    pub id: Text,
    pub name: Text,
    pub hp: i64,
    pub weapon: Text,
    pub damage_mul: f64,
    pub fire_mul: f64,
    pub spread_mul: f64,
    pub drop: i64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Zone {
    pub id: Text,
    pub name: Text,
    pub cost: i64,
    pub housing: [f64; 3],
    pub jobs: [f64; 3],
    pub serves: [f64; 3],
    pub trade: [f64; 3],
    pub power: [i64; 3],
    pub water: [i64; 3],
    pub land_value_for: [f64; 2],
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Utility {
    pub id: Text,
    pub name: Text,
    pub supplies: Text,
    pub supply: i64,
    pub reach: i64,
    pub cost: i64,
    pub upkeep: f64,
    pub needs_shore: bool,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CityEvent {
    pub id: Text,
    pub name: Text,
    pub days: i64,
    pub weight: f64,
    pub happiness: f64,
    pub power: f64,
    pub water: f64,
    pub trade: f64,
    pub tax: f64,
    pub needs: Option<Text>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Need {
    pub metric: Text,
    pub min: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Milestone {
    pub id: Text,
    pub name: Text,
    pub goal: Text,
    pub needs: List<Need>,
    pub reward: i64,
    #[serde(default)]
    pub reward_skin: Option<Text>,
    pub unlocks: List<Text>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skin {
    pub id: Text,
    pub name: Text,
    pub tier: Text,
    pub price: i64,
    pub source: Option<Text>,
}

/// One solid of a model: `box`, `cylinder`, `cone` or `sphere`, its full extents and its middle, in tiles.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Part {
    pub shape: Text,
    pub size: [f64; 3],
    pub pos: [f64; 3],
    pub color: Text,
    #[serde(default)]
    pub rot_y: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hat {
    pub kind: Text,
    pub color: Text,
}

/// The stand-in figure of a skin.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    pub id: Text,
    pub suit: Text,
    pub trim: Text,
    pub skin: Text,
    #[serde(default)]
    pub hat: Option<Hat>,
    #[serde(default)]
    pub prop: Option<Text>,
    pub build: f64,
    pub height: f64,
}
