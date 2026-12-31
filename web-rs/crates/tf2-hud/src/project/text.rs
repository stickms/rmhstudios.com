//! The text of a file, and of the same file in the code editor. Valve's files end their lines with CR LF and the code
//! editor holds LF: opening a file changes nothing, and an edit keeps the line ends the file came with.

use std::borrow::Cow;
use std::rc::Rc;

/// A byte that is no UTF-8 is U+FFFD. A byte order mark stays.
pub fn decode(bytes: &[u8]) -> Rc<str> {
    String::from_utf8_lossy(bytes).into()
}

pub fn has_crlf(text: &str) -> bool {
    text.contains("\r\n")
}

pub fn to_editor(text: &str) -> Cow<'_, str> {
    if text.contains('\r') { text.replace("\r\n", "\n").replace('\r', "\n").into() } else { text.into() }
}

pub fn from_editor(text: &str, crlf: bool) -> Cow<'_, str> {
    if crlf { text.replace('\n', "\r\n").into() } else { text.into() }
}

/// Where a place of the file is in the code editor, both in bytes.
pub fn place_in_editor(text: &str, at: usize) -> usize {
    let before = &text.as_bytes()[..at.min(text.len())];
    // A CR LF cut in two counts as the one line end it was.
    before.len() - before.windows(2).filter(|pair| pair == b"\r\n").count()
}
