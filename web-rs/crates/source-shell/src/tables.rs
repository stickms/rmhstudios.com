//! The shapes of the table, which `build.rs` reads too (`data/shell.json`, written by `pnpm games:tables source-shell`).

use kit::data::{List, Text};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drawn {
    pub id: Text,
    /// What is inside the `svg`.
    pub shape: Text,
}

/// What an action is called where the game's own list does not say.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Name {
    pub id: Text,
    pub key: Text,
    pub text: Text,
}

/// The drawn parts of a game's menus, as markup.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Art {
    pub scene: Text,
    pub glyph: Text,
    pub chapter: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Map {
    pub name: Text,
    pub title: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Maps {
    pub game: Text,
    pub maps: List<Map>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drawings {
    pub icons: List<Drawn>,
    pub actions: List<Name>,
    pub hl2: Art,
    pub portal: Art,
    pub maps: List<Maps>,
}
