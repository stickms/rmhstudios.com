//! `components/rmhcalculator/keys.ts`: the keypad as data, where an arrow goes and which key a typed character is.

use kit::data::{List, Text};

use super::tables::{KeyDef, Keypad};

pub static PAD: Keypad = kit::table!("keys");

pub fn def(id: &str) -> Option<&'static KeyDef> {
    PAD.keys.0.iter().find(|key| key.id == *id)
}

/// The second-function layer of the narrow keypad.
pub fn second_layer(id: &str) -> Option<&'static str> {
    Some(match id {
        "sin" => "asin",
        "cos" => "acos",
        "tan" => "atan",
        "sqrt" => "fact",
        _ => return None,
    })
}

/// The visible twin of a key only the wide keypad shows.
pub fn base_of(id: &str) -> Option<&'static str> {
    Some(match id {
        "asin" => "sin",
        "acos" => "cos",
        "atan" => "tan",
        "fact" => "sqrt",
        _ => return None,
    })
}

/// The row a key starts in, from 0; -1 when the layout has none.
pub fn row_of(matrix: List<List<Text>>, id: &str) -> i32 {
    matrix.0.iter().position(|row| row.0.iter().any(|one| *one == *id)).map_or(-1, |at| at as i32)
}

pub fn areas(matrix: List<List<Text>>) -> String {
    let row = |row: &List<Text>| format!("\"{}\"", row.0.iter().map(|id| id.0).collect::<Vec<_>>().join(" "));
    matrix.0.iter().map(row).collect::<Vec<_>>().join(" ")
}

/// The key an arrow, Home or End moves to from `from`, or None for another key.
pub fn step(matrix: List<List<Text>>, from: &str, key: &str, ctrl: bool) -> Option<&'static str> {
    let rows = matrix.0;
    let r = rows.iter().position(|row| row.0.iter().any(|one| *one == *from))?;
    let row = rows[r].0;
    let is = |id: &Text| *id == *from;
    let first = row.iter().position(is)?;
    let last = row.iter().rposition(is)?;
    let at = |row: &'static List<Text>| row.0.get(first).map(|id| id.0);
    match key {
        "ArrowRight" => row.get(last + 1).map(|id| id.0),
        "ArrowLeft" => first.checked_sub(1).and_then(|i| row.get(i)).map(|id| id.0),
        "ArrowDown" => rows.get(r + 1).and_then(at),
        "ArrowUp" => r.checked_sub(1).and_then(|i| rows.get(i)).and_then(at),
        "Home" => if ctrl { rows.first()?.0.first() } else { row.first() }.map(|id| id.0),
        "End" => if ctrl { rows.last()?.0.last() } else { row.last() }.map(|id| id.0),
        _ => None,
    }
}

/// The on-screen key a typed character presses. Letters are left alone.
pub fn for_input(key: &str) -> Option<&'static str> {
    const DIGITS: [&str; 10] = ["k0", "k1", "k2", "k3", "k4", "k5", "k6", "k7", "k8", "k9"];
    if let &[b] = key.as_bytes()
        && b.is_ascii_digit()
    {
        return Some(DIGITS[usize::from(b - b'0')]);
    }
    Some(match key {
        "." => "point",
        "+" => "plus",
        "-" | "\u{2212}" => "minus",
        "*" | "\u{d7}" => "multiply",
        "/" | "\u{f7}" => "divide",
        "%" => "percent",
        "^" => "pow",
        "(" => "open",
        ")" => "close",
        "!" => "fact",
        "Enter" => "equals",
        "Backspace" => "back",
        "Escape" => "clear",
        _ => return None,
    })
}
