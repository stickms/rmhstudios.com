//! The shapes of `data/*.json`, which `tables.ts` writes from the TypeScript.

use kit::data::Text;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HitSound {
    /// What the settings keep; a sample's is its file's name.
    pub id: Text,
    pub label: Text,
    pub category: Text,
    pub is_sample: bool,
}
