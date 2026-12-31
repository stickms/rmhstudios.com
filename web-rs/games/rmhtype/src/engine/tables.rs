//! The shapes of `data/*.json` (`tables.ts`), read by `build.rs` too.

use kit::data::{List, Text};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Targets {
    pub wpm: (u32, u32, u32),
    pub accuracy: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Lesson {
    pub id: Text,
    pub n: u32,
    pub unit: u32,
    pub review: bool,
    pub new_keys: List<Text>,
    pub allowed_keys: List<Text>,
    pub focus_keys: List<Text>,
    pub targets: Targets,
}
