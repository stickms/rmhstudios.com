//! The tables, compiled in.

use std::sync::LazyLock;

use kit::table;

use kit::data::{List, Map, Text};

use super::tables::{Affix, Art, CategorySet, ShapeColor, Texts, Words};

pub static WORDS: Words = table!("words");
pub static TEXTS: Texts = table!("texts");
pub static ART: Art = table!("art");

/// Every word, shortest first (`Object.values(WORDS_BY_LENGTH).flat()`).
pub static ALL_WORDS: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| WORDS.by_length.iter().flat_map(|words| words.iter().map(|word| word.0)).collect());

/// Those of the lists for 4, 5 and 6 letters, which are typed. A list has what it has: "zap" is among the fours.
pub static TYPING_WORDS: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| WORDS.by_length[1..4].iter().flat_map(|words| words.iter().map(|word| word.0)).collect());

pub fn shape_color(hex: &str) -> Option<&'static ShapeColor> {
    TEXTS.shape_colors.iter().find(|color| color.hex.0 == hex)
}

pub fn icon(name: &str) -> &'static str {
    ART.icons.get(name).map_or("", |svg| svg.0)
}
