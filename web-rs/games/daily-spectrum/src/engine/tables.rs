//! The shapes of the tables, which `build.rs` reads too. A field of a table that is not here stops the build.

use kit::data::{List, Text};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Item {
    pub name: Text,
    pub emoji: Text,
    pub true_rank: i64,
    pub value: f64,
    pub display_value: Text,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Set {
    pub label: Text,
    pub category: Text,
    pub tags: List<Text>,
    pub items: List<Item>,
    pub fun_fact: Text,
}
