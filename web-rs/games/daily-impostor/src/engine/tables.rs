//! The shapes of the tables, which `build.rs` reads too. A field of a table that is not here stops the build.

use kit::data::{List, Text};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Statement {
    pub text: Text,
    pub is_fake: bool,
    pub explanation: Text,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Template {
    pub topic: Text,
    pub topic_emoji: Text,
    pub category: Text,
    pub statements: List<Statement>,
    pub tags: List<Text>,
}
