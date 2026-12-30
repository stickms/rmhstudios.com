//! The shapes of what only the screens have of the tables (`tables.ts`), which `build.rs` reads too.

use kit::data::{List, Map, Text};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchEntry {
    pub text: Text,
    #[serde(default)]
    pub detail: Option<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchCategory {
    pub label: Text,
    /// A name in `icons`.
    pub icon: Text,
    pub color: Text,
    pub entries: List<PatchEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchVersion {
    pub version: Text,
    pub title: Text,
    pub summary: Text,
    pub categories: List<PatchCategory>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shop {
    pub order: List<Text>,
    /// By upgrade id.
    pub categories: Map<Text>,
}
