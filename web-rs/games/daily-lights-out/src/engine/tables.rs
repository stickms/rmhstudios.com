//! The shapes of the tables, which `build.rs` reads too. A field of a table that is not here stops the build.

use kit::data::{List, Text};
use serde::Deserialize;

/// `GridShape`: `rect` has rows and columns, `triangle` a size, `custom` a mask and a name.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    #[serde(rename = "type")]
    pub kind: Text,
    #[serde(default)]
    pub rows: usize,
    #[serde(default)]
    pub cols: usize,
    #[serde(default)]
    pub size: usize,
    #[serde(default)]
    pub mask: List<List<bool>>,
    #[serde(default)]
    pub label: Text,
}
