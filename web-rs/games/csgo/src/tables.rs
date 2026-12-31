//! The shapes of the table, which `build.rs` reads too (`data/art.json`, written by `pnpm games:tables csgo`).

use kit::data::{List, Text};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Icon {
    pub id: Text,
    /// What is inside the `svg`.
    pub shape: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Art {
    pub logo: Text,
    /// Dust II, for as long as there is no picture of the game's own.
    pub scene: Text,
    pub icons: List<Icon>,
}
