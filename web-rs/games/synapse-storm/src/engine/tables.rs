//! The shapes of the tables, which `build.rs` reads too. A field of a table that is not here stops the build.

use kit::data::{List, Map, Text};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CategorySet {
    pub odd: List<Text>,
    #[serde(rename = "in")]
    pub within: List<Text>,
}

/// A word, how it begins and how it ends.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Affix {
    pub w: Text,
    pub p: Text,
    pub s: Text,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Words {
    /// The words of 3 letters, then of 4, and on.
    pub by_length: List<List<Text>>,
    pub category_sets: List<CategorySet>,
    pub affixes: List<Affix>,
    pub affix_distractors: List<Text>,
    pub palindromes: List<Text>,
    pub not_palindromes: List<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeColor {
    pub hex: Text,
    pub name: Text,
    pub glyph: Text,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Texts {
    pub fling: Map<Text>,
    pub meta: Map<Text>,
    pub category_colors: Map<Text>,
    pub category_labels: Map<Text>,
    pub shape_colors: List<ShapeColor>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Art {
    pub icons: Map<Text>,
    pub backdrop: Text,
}
