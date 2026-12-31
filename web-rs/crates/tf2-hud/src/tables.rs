//! The shapes of the tables, which `build.rs` reads too (`data/*.json`, written by `pnpm games:tables tf2-hud`).

use kit::data::{List, Text};
use kit::names;
use serde::Deserialize;

names!(Class {
    Scout = "scout",
    Soldier = "soldier",
    Pyro = "pyro",
    Demoman = "demoman",
    Heavy = "heavy",
    Engineer = "engineer",
    Medic = "medic",
    Sniper = "sniper",
    Spy = "spy",
});
names!(Team { Red = "red", Blue = "blue" });
names!(
    /// What is behind a page: a match, or the menu's picture.
    Backdrop { Game = "game", Menu = "menu" }
);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassStats {
    pub id: Class,
    pub health: f64,
    /// Rounds in a full clip. 0 draws straight from the reserve.
    pub clip: f64,
    pub reserve: f64,
    pub weapon: Text,
}

/// Part of a [`State`](crate::state::State): what a page or a button of the test panel sets.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Patch {
    pub player_class: Option<Class>,
    pub team: Option<Team>,
    pub health: Option<f64>,
    pub max_health: Option<f64>,
    pub ammo_clip: Option<f64>,
    pub ammo_reserve: Option<f64>,
    pub metal: Option<f64>,
    pub charge: Option<f64>,
    pub red_score: Option<f64>,
    pub blue_score: Option<f64>,
    pub round_seconds: Option<f64>,
    pub currency: Option<f64>,
    pub progress: Option<f64>,
    pub weapon: Option<Text>,
    pub pipes: Option<f64>,
    pub meter: Option<f64>,
    pub sentry_level: Option<f64>,
    pub events: Option<List<Text>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub id: Text,
    pub label: Text,
    pub patch: Patch,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Weapon {
    pub id: Text,
    /// A class's name, or `any`.
    pub class_id: Text,
    pub label: Text,
    /// The file, without its ending, that shows this weapon's meter.
    pub meter: Option<Text>,
}

/// Something that shows for a moment, with the files that show it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub id: Text,
    pub label: Text,
    #[serde(default)]
    pub files: List<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Play {
    pub classes: List<ClassStats>,
    pub presets: List<Preset>,
    pub weapons: List<Weapon>,
    pub events: List<Event>,
    pub situations: List<Event>,
}

/// Panel files that are drawn together.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub id: Text,
    pub label: Text,
    pub group: Text,
    pub backdrop: Backdrop,
    pub files: List<Text>,
    /// What it sets of the test state, to show what it is for.
    pub state: Option<Patch>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pages {
    pub groups: List<Text>,
    pub pages: List<Page>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Language {
    /// The end of the name of its file, `tf_<id>.txt`.
    pub id: Text,
    pub label: Text,
}

/// What a panel file is written with.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Words {
    /// Classes, for `ControlName`.
    pub controls: List<Text>,
    pub properties: List<Text>,
    /// For `textAlignment`.
    pub alignments: List<Text>,
}
