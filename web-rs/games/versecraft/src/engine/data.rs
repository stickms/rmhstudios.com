//! The tables, compiled in.

use kit::data::{List, Text};
use kit::table;

use super::tables::*;

pub static WORDS: List<WordRow> = table!("words");
pub static CAST: Cast = table!("cast");
pub static PROGRESS: Progress = table!("progress");
pub static CHAPTERS: List<Chapter> = table!("chapters");
pub static SPRITES: Sprites = table!("sprites");
pub static BANKS: Banks = table!("banks");
pub static LINES: Lines = table!("lines");
pub static CRAFT: Craft = table!("craft");
pub static SCENERY: Scenery = table!("scenery");

pub fn character(id: &str) -> Option<&'static Character> {
    CAST.characters.0.iter().find(|c| c.id.0 == id)
}

pub fn chapter(id: &str) -> Option<&'static Chapter> {
    CHAPTERS.0.iter().find(|c| c.id.0 == id)
}

/// The value under a name in a list of pairs.
pub fn under<'a, T>(pairs: &'a [(Text, T)], name: &str) -> Option<&'a T> {
    pairs.iter().find(|(had, _)| had.0 == name).map(|(_, value)| value)
}
