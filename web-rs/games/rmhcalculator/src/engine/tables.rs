//! The shapes of `data/*.json` (`tables.ts`). `build.rs` reads them into these, so a new field stops the build.

use kit::data::{List, Text};
use serde::Deserialize;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Keypad {
    pub keys: List<KeyDef>,
    pub fn_wide: List<List<Text>>,
    pub fn_narrow: List<List<Text>>,
    pub main: List<List<Text>>,
    pub fn_keys: List<Text>,
    pub main_keys: List<Text>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyDef {
    pub id: Text,
    pub tone: Text,
    pub text: Option<Text>,
    pub sup: Option<Text>,
    pub glyph: Option<Text>,
    pub insert: Option<Text>,
    pub action: Option<Text>,
    pub func: bool,
    pub strong: bool,
    pub wide: bool,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unit {
    pub name: Text,
    pub dim: Text,
    pub f: f64,
    pub label: Text,
}

/// An icon's name and its drawing.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Icon(pub Text, pub Text);
