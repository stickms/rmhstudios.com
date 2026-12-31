//! The phone keyboard's rules (`engine/text-input.ts`): what Lua says about the open text field, which key types a
//! character, and the queue that presses one key a frame.

use std::collections::VecDeque;

pub const TEXT_FILE: &str = "/rmh/text";

/// A rectangle as fractions of the game's window (0-1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, PartialEq)]
pub struct TextState {
    /// A text field has the game's keyboard focus.
    pub hooked: bool,
    pub field: Option<FieldRect>,
}

/// Parses `<hooked>\n<x> <y> <w> <h>` (what rmh_web.lua writes).
pub fn parse_text_state(text: &str) -> TextState {
    let mut lines = text.split('\n');
    let hooked = lines.next().unwrap_or_default().trim() == "1";
    let numbers: Vec<f64> = lines
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .map(|n| n.parse().ok().filter(|n: &f64| n.is_finite()).unwrap_or(f64::NAN))
        .collect();
    let field = match numbers[..] {
        [x, y, w, h] if numbers.iter().all(|n| n.is_finite()) && w > 0.0 && h > 0.0 => Some(FieldRect { x, y, w, h }),
        _ => None,
    };
    TextState { hooked, field }
}

/// Whether a point (fractions of the canvas) is on the field, with a finger-sized margin.
pub fn hits_field(field: Option<FieldRect>, x: f64, y: f64, slop_x: f64, slop_y: f64) -> bool {
    field.is_some_and(|f| x >= f.x - slop_x && x <= f.x + f.w + slop_x && y >= f.y - slop_y && y <= f.y + f.h + slop_y)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeySpec {
    pub key: String,
    pub code: String,
    pub key_code: u32,
    pub shift: bool,
}

fn spec(key: &str, code: &str, key_code: u32, shift: bool) -> KeySpec {
    KeySpec { key: key.to_owned(), code: code.to_owned(), key_code, shift }
}

const SHIFTED: &str = "!@#$%^&*()_+:\"<>?";
const UNSHIFTED: &[u8] = b"1234567890-=;',./";
const PUNCT: [(char, &str, u32); 9] = [
    ('-', "Minus", 189),
    ('=', "Equal", 187),
    (';', "Semicolon", 186),
    ('\'', "Quote", 222),
    (',', "Comma", 188),
    ('.', "Period", 190),
    ('/', "Slash", 191),
    ('[', "BracketLeft", 219),
    (']', "BracketRight", 221),
];

/// The key presses that type one character on a US keyboard, or None when there is none.
pub fn key_for_char(ch: char) -> Option<KeySpec> {
    let mut buffer = [0; 4];
    let text: &str = ch.encode_utf8(&mut buffer);
    let upper = ch.to_ascii_uppercase();
    match ch {
        'a'..='z' => Some(spec(text, &["Key", upper.encode_utf8(&mut [0; 4])].concat(), u32::from(upper), false)),
        'A'..='Z' => Some(spec(text, &["Key", text].concat(), u32::from(ch), true)),
        '0'..='9' => Some(spec(text, &["Digit", text].concat(), u32::from(ch), false)),
        ' ' => Some(spec(" ", "Space", 32, false)),
        _ => {
            if let Some(at) = SHIFTED.chars().position(|c| c == ch) {
                let base = key_for_char(char::from(*UNSHIFTED.get(at)?))?;
                return Some(spec(text, &base.code, base.key_code, true));
            }
            let (_, code, key_code) = PUNCT.iter().find(|p| p.0 == ch)?;
            Some(spec(text, code, *key_code, false))
        }
    }
}

pub fn key_for_named(key: &str) -> Option<KeySpec> {
    let key_code = match key {
        "Backspace" => 8,
        "Delete" => 46,
        "Enter" => 13,
        "Escape" => 27,
        "ArrowLeft" => 37,
        "ArrowRight" => 39,
        _ => return None,
    };
    Some(spec(key, key, key_code, false))
}

/// One event to send to the document.
#[derive(Debug, PartialEq, Eq)]
pub struct Fire {
    pub down: bool,
    pub spec: KeySpec,
    pub shift: bool,
}

/// Presses keys one at a time, a frame down and a frame up: Balatro reads the keys that went down once a frame in hash
/// order, so two inside one frame would reach the field shuffled.
#[derive(Default)]
pub struct KeyQueue {
    queue: VecDeque<KeySpec>,
    held: Option<KeySpec>,
}

fn down(of: &KeySpec) -> Vec<Fire> {
    let mut out = Vec::new();
    if of.shift {
        out.push(Fire { down: true, spec: spec("Shift", "ShiftLeft", 16, false), shift: true });
    }
    out.push(Fire { down: true, spec: of.clone(), shift: of.shift });
    out
}

fn up(of: &KeySpec) -> Vec<Fire> {
    let mut out = vec![Fire { down: false, spec: of.clone(), shift: of.shift }];
    if of.shift {
        out.push(Fire { down: false, spec: spec("Shift", "ShiftLeft", 16, false), shift: false });
    }
    out
}

impl KeyQueue {
    pub fn push(&mut self, spec: KeySpec) {
        self.queue.push_back(spec);
    }

    /// The events of one frame.
    pub fn pump(&mut self) -> Vec<Fire> {
        match self.held.take() {
            Some(held) => up(&held),
            None => {
                self.held = self.queue.pop_front();
                self.held.as_ref().map(down).unwrap_or_default()
            }
        }
    }

    /// Whether another frame is wanted.
    pub fn busy(&self) -> bool {
        self.held.is_some() || !self.queue.is_empty()
    }

    /// Lets go of what is held and forgets the rest.
    pub fn stop(&mut self) -> Vec<Fire> {
        self.queue.clear();
        self.held.take().as_ref().map(up).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_lua_says_is_read() {
        let state = parse_text_state("1\n0.1 0.2 0.3 0.4\n");
        assert!(state.hooked && state.field.is_some());
        assert_eq!(parse_text_state("0"), TextState { hooked: false, field: None });
        for bad in ["1\n0 0 0 1", "1\n0 0 1", "1\n0 0 1 x", "1\n0 0 1 inf", ""] {
            assert_eq!(parse_text_state(bad).field, None, "{bad}");
        }
        assert!(hits_field(state.field, 0.095, 0.2, 0.01, 0.01));
        assert!(!hits_field(state.field, 0.08, 0.2, 0.01, 0.01) && !hits_field(None, 0.0, 0.0, 1.0, 1.0));
    }

    #[test]
    fn a_character_has_its_key() {
        assert_eq!(key_for_char('a'), Some(spec("a", "KeyA", 65, false)));
        assert_eq!(key_for_char('Q'), Some(spec("Q", "KeyQ", 81, true)));
        assert_eq!(key_for_char('7'), Some(spec("7", "Digit7", 55, false)));
        assert_eq!(key_for_char('!'), Some(spec("!", "Digit1", 49, true)));
        assert_eq!(key_for_char('?'), Some(spec("?", "Slash", 191, true)));
        assert_eq!(key_for_char(']'), Some(spec("]", "BracketRight", 221, false)));
        for none in ['é', '🃏', '\0', '{', '\n'] {
            assert_eq!(key_for_char(none), None);
        }
        assert_eq!(key_for_named("Enter").map(|k| k.key_code), Some(13));
        assert_eq!(key_for_named("Tab"), None);
    }

    #[test]
    fn keys_go_one_a_frame() {
        let mut queue = KeyQueue::default();
        queue.push(spec("A", "KeyA", 65, true));
        queue.push(spec("b", "KeyB", 66, false));
        let frame =
            |queue: &mut KeyQueue| queue.pump().iter().map(|f| (f.down, f.spec.key.clone())).collect::<Vec<_>>();
        let said = |list: &[(bool, &str)]| list.iter().map(|&(d, k)| (d, k.to_owned())).collect::<Vec<_>>();
        assert_eq!(frame(&mut queue), said(&[(true, "Shift"), (true, "A")]));
        assert_eq!(frame(&mut queue), said(&[(false, "A"), (false, "Shift")]));
        assert_eq!(frame(&mut queue), said(&[(true, "b")]));
        assert!(queue.busy());
        assert_eq!(queue.stop().len(), 1);
        assert!(!queue.busy());
    }
}
