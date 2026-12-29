//! For html built as a string, on the server or in the browser.

/// Text made safe inside an element or a double-quoted attribute.
pub fn esc(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A value about to be set into a sentence, marked so that [`isolated`] gives it its own direction.
pub fn apart(value: impl std::fmt::Display) -> String {
    format!("\u{2}{value}\u{3}")
}

/// A sentence escaped, each value [`apart`] marked in a `<bdi>`: a date or a count in Latin figures
/// must not be reordered by the right-to-left words around it.
pub fn isolated(sentence: &str) -> String {
    esc(sentence).replace('\u{2}', "<bdi>").replace('\u{3}', "</bdi>")
}
