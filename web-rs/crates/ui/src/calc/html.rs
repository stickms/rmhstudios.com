//! For html built as a string, on the server or in the browser.

/// Text made safe inside an element or a double-quoted attribute.
pub fn esc(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
