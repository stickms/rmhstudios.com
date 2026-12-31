//! What an editor of a panel file offers to write: the keys the game knows, and the values a key can have.

use kit::data::{List, Text};
use kit::table;

use crate::scheme::Scheme;
use crate::tables::Words;

/// Classes of controls, keys, and the values of `textAlignment`.
pub static WORDS: Words = table!("words");

fn is_flag(key: &str) -> bool {
    matches!(
        key,
        "visible"
            | "enabled"
            | "wrap"
            | "centerwrap"
            | "scaleimage"
            | "dulltext"
            | "brighttext"
            | "paintbackground"
            | "use_proportional_insets"
            | "proportionaltoparent"
            | "autoresize"
    )
}

/// What a key can be set to. Fonts, colours and borders are the scheme's.
pub fn values<'a>(key: &str, scheme: &'a Scheme) -> Vec<&'a str> {
    fn names<'a, V: 'a>(all: impl Iterator<Item = (&'a str, V)>) -> Vec<&'a str> {
        all.map(|(name, _)| name).collect()
    }
    let words = |all: &[Text]| all.iter().map(|word| word.0).collect();
    let key = key.to_lowercase();
    match key.as_str() {
        "controlname" => words(&WORDS.controls),
        "textalignment" => words(&WORDS.alignments),
        key if is_flag(key) => vec!["0", "1"],
        "paintbackgroundtype" => vec!["0", "1", "2"],
        key if key.ends_with("font") => names(scheme.fonts.iter()),
        key if key.contains("color") => {
            let mut all = names(scheme.colors.iter().chain(scheme.base.iter()));
            // Some settings of the base are kept under a number.
            all.retain(|name| !name.starts_with(|c: char| c.is_ascii_digit()));
            all
        }
        key if key == "border" || key.starts_with("border_") => names(scheme.borders.iter()),
        "xpos" | "ypos" => vec!["0", "c0", "r0"],
        "wide" | "tall" => vec!["f0", "0"],
        _ => Vec::new(),
    }
}
