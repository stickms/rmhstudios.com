//! What the pages about Team Fortress 2 share: the controls of the game's own menus, the bar on top, the notes that come
//! and go, and what of the browser they all need ([`page`]). It is `components/tf2-hud/ui.tsx` and its neighbours: the
//! same markup and classes, so that one sheet serves both.

mod controls;
pub mod dates;
pub mod icons;
mod menus;
pub mod page;
pub mod report;
mod tile;
mod toasts;

pub use controls::*;
pub use icons::{Icon, icon};
pub use menus::*;
pub use tile::{picture, tile, tile_button};
pub use toasts::{Toasts, Tone};

use kit::use_t;

/// The namespace of all TF2 pages.
pub const WORDS: &str = "c-tf2-hud";

pub fn t() -> kit::T {
    use_t(WORDS)
}

/// A part of an address, as `encodeURIComponent` writes it.
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')' => {
                out.push(byte as char);
            }
            _ => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push('%');
                out.push(HEX[usize::from(byte >> 4)] as char);
                out.push(HEX[usize::from(byte & 15)] as char);
            }
        }
    }
    out
}

/// What the address says after `?name=`, read back. What is no text is none.
pub fn decode(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        out.push(match byte {
            b'+' => b' ',
            b'%' => {
                let mut digit = || bytes.next().and_then(|digit| (digit as char).to_digit(16));
                (digit()? * 16 + digit()?) as u8
            }
            _ => byte,
        });
    }
    String::from_utf8(out).ok()
}

/// A question to the API with what is asked for, leaving out what is empty.
pub fn asking(path: &str, pairs: &[(&str, &str)]) -> String {
    let mut out = path.to_owned();
    let mut mark = '?';
    for (name, value) in pairs.iter().filter(|(_, value)| !value.is_empty()) {
        out.push(mark);
        out.push_str(name);
        out.push('=');
        out.push_str(&encode(value));
        mark = '&';
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_holds_any_text() {
        for text in ["a b/ü?&=%+", "", "日本"] {
            assert_eq!(decode(&encode(text)).as_deref(), Some(text));
        }
        assert_eq!(
            (decode("%4"), decode("%zz"), decode("%ff"), decode("a+b").as_deref()),
            (None, None, None, Some("a b"))
        );
        assert_eq!(asking("/api", &[("q", ""), ("sort", "top"), ("tag", "a b")]), "/api?sort=top&tag=a%20b");
    }
}
