//! The picture of an emoji, for the server's drawing and the browser's.

pub const BASE: &str = "https://cdn.jsdelivr.net/gh/jdecked/twemoji@17.0.2/assets/svg/";

/// The picture's file name for an emoji, as twemoji's `grabTheRightIcon` names it. None stays the reader's own glyph.
pub fn file(glyph: &str) -> Option<String> {
    let joined = glyph.contains('\u{200d}');
    let name = glyph
        .chars()
        .filter(|c| joined || *c != '\u{fe0f}')
        .map(|c| format!("{:x}", u32::from(c)))
        .collect::<Vec<_>>()
        .join("-");
    // The arrows of formulas look wrong as pictures (`SKIP`).
    (!name.is_empty() && name != "21aa" && name != "21a9").then_some(name)
}
