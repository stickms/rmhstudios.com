//! What the React pages work out in the browser, sum for sum (`tests/traces.jsonl`).

mod tables;

pub mod lessons;
pub mod play;
pub mod run;
pub mod text;

pub use tables::{Lesson, Targets};

use kit::data::{List, Text};

pub static COURSES: List<(Text, List<Lesson>)> = kit::table!("courses");
pub static WORDS: List<Text> = kit::table!("words");
pub static ROWS: List<(Text, List<Text>)> = kit::table!("rows");
pub static HEAT: List<(Text, List<Text>)> = kit::table!("heat");
/// A character, its row, its column and whether Shift is held.
pub type Place = (Text, u8, u8, bool);
pub static PLACES: List<(Text, List<Place>)> = kit::table!("places");
pub static ORDER: Text = kit::table!("order");
pub static PASSAGES: List<Text> = kit::table!("passages");
pub static ICONS: List<(Text, Text)> = kit::table!("icons");

pub const LAYOUTS: [&str; 4] = ["qwerty", "azerty", "dvorak", "colemak"];

/// A table by its layout's name; QWERTY's for a name there is none of.
pub fn of<T>(table: &'static List<(Text, T)>, layout: &str) -> &'static T {
    let found = table.0.iter().find(|(name, _)| &**name == layout);
    &found.unwrap_or(&table.0[0]).1
}

/// A string as script indexes it.
pub fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

pub fn len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `text.charAt(i)`.
pub fn char_at(text: &[u16], i: usize) -> String {
    text.get(i).map(|unit| String::from_utf16_lossy(&[*unit])).unwrap_or_default()
}

/// What `\s` matches in script.
pub fn space(c: char) -> bool {
    matches!(c, '\t'..='\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

/// `String(x)` of a number.
pub fn num(x: f64) -> String {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Number::from(x).to_string_with_radix(10).map(String::from).unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    x.to_string()
}

/// `x.toFixed(1)`.
pub fn fixed1(x: f64) -> String {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Number::from(x).to_fixed(1).map(String::from).unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    {
        // A tie goes up in script and to the even digit in Rust.
        let tie = (x * 4.0).fract() == 0.0 && (x * 20.0).fract() == 0.0 && ((x * 20.0) as i64) % 2 != 0;
        format!("{:.1}", if tie { x + x.signum() * 1e-9 } else { x })
    }
}

/// `Math.round`.
pub fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// One decimal (`round1`).
pub fn round1(x: f64) -> f64 {
    round(x * 10.0) / 10.0
}
