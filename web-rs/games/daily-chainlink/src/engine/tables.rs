//! The shapes of the tables, which `build.rs` reads too. A field of a table that is not here stops the build.

use kit::data::{List, Text};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Template {
    pub start_word: Text,
    pub end_word: Text,
    pub par_links: i64,
    pub difficulty: Text,
    pub example_chain: List<Text>,
    pub connection_explanations: List<Text>,
    pub tags: List<Text>,
}
