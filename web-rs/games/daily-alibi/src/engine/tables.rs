//! The shapes of the tables, which `build.rs` reads too. A field of a table that is not here stops the build.

use kit::data::{List, Text};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Suspect {
    pub name: Text,
    pub emoji: Text,
    pub alibi: Text,
    pub is_guilty: bool,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Highlight {
    pub text: Text,
    pub source: Text,
    #[serde(default)]
    pub suspect_name: Option<Text>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contradiction {
    pub explanation: Text,
    pub highlights: List<Highlight>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub scenario: Text,
    pub suspects: List<Suspect>,
    pub contradiction: Contradiction,
    pub difficulty: Text,
    pub tags: List<Text>,
}
