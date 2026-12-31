//! The shapes of the tables, which `build.rs` reads too. A field of a table that is not here stops the build.

use kit::data::{List, Text};
use kit::names;
use serde::{Deserialize, Serialize};

names!(Class {
    StoneTiger = "stone_tiger",
    RedPhoenix = "red_phoenix",
    JadeDragon = "jade_dragon",
    SilverViper = "silver_viper",
    NightCrane = "night_crane",
    GhostMonkey = "ghost_monkey",
    BlackTortoise = "black_tortoise",
    IronBull = "iron_bull",
    SmokeLeopard = "smoke_leopard",
});
names!(Punch { Jab = "jab", Cross = "cross", Hook = "hook", Uppercut = "uppercut" });

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Stats {
    pub max_health: f64,
    pub power: f64,
    pub punch_speed: f64,
    pub defense: f64,
    pub move_speed: f64,
    pub stamina: f64,
    pub stamina_regen: f64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FighterDef {
    pub id: Class,
    pub stats: Stats,
    pub name: Text,
    pub description: Text,
    pub color: Text,
    pub accent: Text,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PunchDef {
    #[serde(rename = "type")]
    pub kind: Punch,
    pub base_damage: f64,
    pub speed: f64,
    pub range: f64,
    pub stamina_cost: f64,
    pub knockback: f64,
    pub stun_frames: f64,
    /// `PUNCH_COMMIT_FRAMES`.
    pub commit: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComboDef {
    pub name: Text,
    pub sequence: List<Punch>,
    pub bonus_damage_multiplier: f64,
    pub bonus_stun: i32,
    pub display_name: Text,
    #[serde(default)]
    pub class_restriction: Option<Class>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelDef {
    pub id: Text,
    pub label: Text,
    pub group: Text,
    pub family: Option<Text>,
    pub tf2: Option<Text>,
    pub sources: List<List<Text>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tables {
    pub fighters: List<FighterDef>,
    pub punches: List<PunchDef>,
    pub combos: List<ComboDef>,
    pub models: List<ModelDef>,
    pub ai_models: List<Text>,
}
