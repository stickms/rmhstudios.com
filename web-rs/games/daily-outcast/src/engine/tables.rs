//! The shapes of the tables, which `build.rs` reads too. A field of a table that is not here stops the build.

use kit::data::{List, Text};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Item {
    pub name: Text,
    pub emoji: Text,
    pub is_outcast: bool,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Template {
    pub items: List<Item>,
    #[serde(rename = "trait")]
    pub trait_: Text,
    pub red_herring: Text,
    pub difficulty: Text,
    pub tags: List<Text>,
}
