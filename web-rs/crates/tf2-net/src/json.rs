//! JSON from a stranger, and JSON for one. A text is read into `serde_json`'s values, since the commands' own checks
//! (`source_sim::net::lobby`) take those, and each field is then asked for with its limits. What is written has its
//! names in the order the TypeScript gives them.

use serde_json::Value;
use source_sim::net::lobby::is_room_code;

/// The value of a text, `None` when it is not JSON or nests past what a message of ours ever does.
pub fn read(bytes: &[u8]) -> Option<Value> {
    if let Ok(value) = serde_json::from_slice(bytes) {
        return Some(value);
    }
    // Script cuts a text in the middle of an emoji and writes the half that is left as an escape. That is worth a
    // question mark, not a lost message.
    serde_json::from_str(&whole_escapes(std::str::from_utf8(bytes).ok()?)?).ok()
}

/// The text with halves of surrogate pairs replaced, `None` when there are none.
fn whole_escapes(text: &str) -> Option<String> {
    let half = |at: usize| {
        let digits = text.get(at..at + 6)?.strip_prefix("\\u")?;
        u32::from_str_radix(digits, 16).ok()
    };
    let mut out = String::new();
    let (mut from, mut at) = (0, 0);
    while let Some(next) = text.get(at..).and_then(|rest| rest.find('\\')) {
        at += next;
        match half(at) {
            Some(0xd800..=0xdbff) if half(at + 6).is_some_and(|low| (0xdc00..=0xdfff).contains(&low)) => at += 12,
            Some(0xd800..=0xdfff) => {
                out.push_str(text.get(from..at)?);
                out.push_str("\\ufffd");
                at += 6;
                from = at;
            }
            Some(_) => at += 6,
            None => at += 2,
        }
    }
    (from > 0).then(|| out + text.get(from..).unwrap_or(""))
}

/// Characters as script counts them.
pub fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The first `most` of them. A pair the end would split is left out.
pub fn cut(text: &str, most: usize) -> &str {
    let mut left = most;
    for (at, c) in text.char_indices() {
        let wide = c.len_utf16();
        if wide > left {
            return text.get(..at).unwrap_or("");
        }
        left -= wide;
    }
    text
}

/// A field that may be left out: `None` when it is there and wrong.
pub fn maybe<'a, T>(of: &'a Value, name: &str, read: impl FnOnce(&'a Value) -> Option<T>) -> Option<Option<T>> {
    match of.as_object()?.get(name) {
        None => Some(None),
        Some(value) => read(value).map(Some),
    }
}

pub fn flag(of: &Value, name: &str) -> Option<bool> {
    of.get(name)?.as_bool()
}

pub fn number(of: &Value, name: &str) -> Option<f64> {
    of.get(name)?.as_f64()
}

/// A number in a range, both ends included.
pub fn within(value: &Value, least: f64, most: f64) -> Option<f64> {
    value.as_f64().filter(|n| *n >= least && *n <= most)
}

/// The largest number script calls whole.
pub const MOST_WHOLE: f64 = 9_007_199_254_740_991.0;

pub fn whole(value: &Value, least: f64, most: f64) -> Option<f64> {
    within(value, least.max(-MOST_WHOLE), most.min(MOST_WHOLE)).filter(|n| n.fract() == 0.0)
}

/// A small whole number.
pub fn int(of: &Value, name: &str, least: i32, most: i32) -> Option<i32> {
    whole(of.get(name)?, f64::from(least), f64::from(most)).map(|n| n as i32)
}

pub fn text<'a>(of: &'a Value, name: &str, most: usize) -> Option<&'a str> {
    short(of.get(name)?, most)
}

/// A text of at most so many characters. An emoji is one here, as zod counts, and two for [`units`].
pub fn short(value: &Value, most: usize) -> Option<&str> {
    value.as_str().filter(|s| s.len() <= most || s.chars().count() <= most)
}

/// A room's code, `ABC234`.
pub fn code(of: &Value) -> Option<String> {
    of.get("code")?.as_str().filter(|c| is_room_code(c)).map(str::to_owned)
}

/// What the hub makes up: letters and digits, so many of them.
pub fn made_up(value: &Value, length: usize) -> Option<String> {
    value.as_str().filter(|s| s.len() == length && s.bytes().all(|b| b.is_ascii_alphanumeric())).map(str::to_owned)
}

/// The one of a list that a text is.
pub fn one_of(value: &Value, list: &[&'static str]) -> Option<&'static str> {
    let had = value.as_str()?;
    list.iter().find(|word| **word == had).copied()
}

/// An object being written.
#[derive(Debug)]
pub struct Object(String);

impl Default for Object {
    fn default() -> Self {
        Self("{".into())
    }
}

impl Object {
    fn name(&mut self, name: &str) {
        if self.0.len() > 1 {
            self.0.push(',');
        }
        self.0 += &quoted(name);
        self.0.push(':');
    }

    /// A field whose value is JSON already.
    #[must_use]
    pub fn raw(mut self, name: &str, json: &str) -> Self {
        self.name(name);
        self.0 += json;
        self
    }

    #[must_use]
    pub fn text(self, name: &str, value: &str) -> Self {
        self.raw(name, &quoted(value))
    }

    #[must_use]
    pub fn number(self, name: &str, value: impl Into<f64>) -> Self {
        self.raw(name, &digits(value.into()))
    }

    #[must_use]
    pub fn flag(self, name: &str, value: bool) -> Self {
        self.raw(name, if value { "true" } else { "false" })
    }

    /// Goes on with `write` when there is something to write.
    #[must_use]
    pub fn when<T>(self, value: Option<T>, write: impl FnOnce(Self, T) -> Self) -> Self {
        match value {
            Some(value) => write(self, value),
            None => self,
        }
    }

    pub fn done(mut self) -> String {
        self.0.push('}');
        self.0
    }
}

pub fn object() -> Object {
    Object::default()
}

pub fn list(items: impl IntoIterator<Item = String>) -> String {
    let all: Vec<String> = items.into_iter().collect();
    format!("[{}]", all.join(","))
}

pub fn quoted(text: &str) -> String {
    // Writing a text cannot fail.
    serde_json::to_string(text).unwrap_or_default()
}

/// A number as script writes it into JSON, which has no word for what is not finite.
pub fn digits(value: f64) -> String {
    if !value.is_finite() {
        return "null".into();
    }
    if value == 0.0 || (1e-6..1e21).contains(&value.abs()) {
        return (value + 0.0).to_string();
    }
    let short = format!("{value:e}");
    match short.split_once('e') {
        Some((digits, power)) if !power.starts_with('-') => format!("{digits}e+{power}"),
        _ => short,
    }
}
