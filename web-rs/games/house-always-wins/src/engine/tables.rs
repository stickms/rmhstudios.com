//! The shapes of `data/*.json` (`tables.ts`). `build.rs` reads the JSON into them.

use kit::data::{List, Map, Text};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Room {
    pub id: Text,
    pub name: Text,
    pub music: Text,
    pub theme: Text,
    pub grid: List<Text>,
    pub doors: List<Door>,
    pub npcs: List<Npc>,
    pub entities: List<Entity>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Door {
    pub id: Text,
    pub col: f64,
    pub row: f64,
    pub to: Text,
    pub to_door: Text,
    pub locked_by_key: Option<f64>,
    pub locked_by_ability: Option<Text>,
    pub cost_chips: Option<f64>,
    pub facing: Option<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Npc {
    pub id: Text,
    pub col: f64,
    pub row: f64,
    pub facing: Option<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Entity {
    pub kind: Text,
    pub id: Text,
    pub col: f64,
    pub row: f64,
    pub ability: Option<Text>,
    pub dx: Option<f64>,
    pub dy: Option<f64>,
    pub speed: Option<f64>,
    pub vertical: Option<bool>,
    pub length: Option<f64>,
    pub on_time: Option<f64>,
    pub off_time: Option<f64>,
    pub phase: Option<f64>,
    pub group: Option<Text>,
    pub text: Option<Text>,
    pub target: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Words {
    pub objectives: List<Objective>,
    pub signs: Map<Text>,
    pub endings: Map<Ending>,
    pub hands: List<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Objective {
    pub id: Text,
    pub text: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ending {
    pub title: Text,
    pub body: Text,
    pub accent: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Talk {
    pub id: Text,
    pub lines: List<Said>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Said {
    pub speaker: Text,
    pub text: Text,
    pub choices: Option<List<Answer>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    pub text: Text,
    pub action: Text,
}

/// Markup of React's own (`tables.ts`).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Art {
    pub menu: Text,
    pub music: Text,
    pub music_off: Text,
    pub sound: Text,
    pub sound_off: Text,
    pub coins: Text,
    pub keys: Text,
    pub debt: Text,
    pub target: Text,
    pub check: Text,
    pub warning: Text,
    pub account: Text,
    pub device: Text,
}
