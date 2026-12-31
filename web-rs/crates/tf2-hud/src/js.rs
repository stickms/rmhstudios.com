//! Text and numbers as the TypeScript reads and writes them, where Rust's own differ.

use std::cmp::Ordering;

/// `\s`.
pub fn is_space(c: char) -> bool {
    c.is_whitespace() && c != '\u{85}' || c == '\u{feff}'
}

/// `String.trim`.
pub fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// How much of `text` is a decimal number: a sign, digits with a point, an exponent.
fn number_len(text: &str) -> usize {
    let bytes = text.as_bytes();
    let digits = |mut at: usize| {
        let from = at;
        while bytes.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        at - from
    };
    let mut at = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let whole = digits(at);
    at += whole;
    let mut after = 0;
    if bytes.get(at) == Some(&b'.') {
        after = digits(at + 1);
        if whole + after > 0 {
            at += 1 + after;
        }
    }
    if whole + after == 0 {
        return 0;
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(at + 1), Some(b'+' | b'-')));
        let power = digits(at + 1 + sign);
        if power > 0 {
            at += 1 + sign + power;
        }
    }
    at
}

/// `Number.parseFloat`, None for NaN. An endless one is None too: nothing here wants it.
pub fn parse_float(text: &str) -> Option<f64> {
    let text = text.trim_start_matches(is_space);
    text[..number_len(text)].parse().ok().filter(|n: &f64| n.is_finite())
}

/// `Number.parseInt(text, 10)`, None for NaN.
pub fn parse_int(text: &str) -> Option<f64> {
    let text = text.trim_start_matches(is_space);
    let sign = usize::from(text.starts_with(['+', '-']));
    let end = text[sign..].find(|c: char| !c.is_ascii_digit()).map_or(text.len(), |end| end + sign);
    text[..end].parse().ok()
}

/// `Number(text)`, None for NaN: the whole of it, and nothing at all is 0. Hexadecimal and the like are not read.
pub fn number(text: &str) -> Option<f64> {
    let text = trim(text);
    if text.is_empty() {
        return Some(0.0);
    }
    if number_len(text) == text.len() { text.parse().ok() } else { None }
}

/// `String(number)`.
pub fn show(n: f64) -> String {
    #[cfg(target_arch = "wasm32")]
    return js_sys::Number::from(n).to_string_with_radix(10).map_or_else(|_| String::new(), String::from);
    #[cfg(not(target_arch = "wasm32"))]
    if n == 0.0 { "0".to_owned() } else { n.to_string() }
}

/// `Math.round`: a half goes up.
pub fn round(n: f64) -> f64 {
    (n + 0.5).floor()
}

/// `text.split(/\s+/)`: a space at either end leaves an empty piece there.
pub fn words(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(is_space) {
        out.push(&rest[..at]);
        rest = rest[at..].trim_start_matches(is_space);
    }
    out.push(rest);
    out
}

/// How many UTF-16 units a text is: what an editor and the TypeScript count in.
pub fn units(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

pub fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || (!a.is_ascii() || !b.is_ascii()) && a.to_lowercase() == b.to_lowercase()
}

/// `a.localeCompare(b)`; `numeric` puts `2` before `10`. In the browser it is the browser's own. Outside it, letters go
/// before their case and signs before letters, which is as much of the order as file names show.
pub fn compare(a: &str, b: &str, numeric: bool) -> Ordering {
    #[cfg(target_arch = "wasm32")]
    {
        // To make one takes far longer than to ask it, and a list asks thousands of times.
        fn made(numeric: bool) -> js_sys::Function {
            let options = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&options, &"numeric".into(), &numeric.into());
            js_sys::Intl::Collator::new(&js_sys::Array::of1(&"en".into()), &options).compare()
        }
        thread_local!(static ORDERS: [js_sys::Function; 2] = [made(false), made(true)]);
        let [a, b] = [a, b].map(js_sys::JsString::from);
        let said = ORDERS.with(|orders| orders[usize::from(numeric)].call2(&a, &a, &b));
        said.ok().and_then(|said| said.as_f64()).unwrap_or_default().total_cmp(&0.0)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        fn keys(text: &str, numeric: bool) -> Vec<(u8, u64, char)> {
            let mut out = Vec::new();
            let mut chars = text.chars().peekable();
            while let Some(c) = chars.next() {
                let lower = c.to_lowercase().next().unwrap_or(c);
                let sign = "_-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$".find(c).map(|at| at as u64);
                out.push(match (c.to_digit(10), sign) {
                    (Some(digit), _) => {
                        let mut value = u64::from(digit);
                        while numeric && let Some(next) = chars.peek().and_then(|c| c.to_digit(10)) {
                            value = value.saturating_mul(10).saturating_add(next.into());
                            chars.next();
                        }
                        (2, value, '0')
                    }
                    (_, Some(at)) => (1, at, c),
                    _ if is_space(c) => (0, 0, c),
                    _ => (3, 0, lower),
                });
            }
            out
        }
        // Of two that differ in case alone the small letters go first.
        keys(a, numeric).cmp(&keys(b, numeric)).then_with(|| b.cmp(a))
    }
}

/// Values by name, in the order they came.
#[derive(Clone, Debug, PartialEq)]
pub struct Named<V>(pub Vec<(String, V)>);

impl<V> Default for Named<V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<V> Named<V> {
    pub fn get(&self, name: &str) -> Option<&V> {
        self.0.iter().find(|(had, _)| had == name).map(|(_, value)| value)
    }
    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }
    /// Puts it in the place it had, or last.
    pub fn set(&mut self, name: impl Into<String>, value: V) {
        let name = name.into();
        match self.0.iter_mut().find(|(had, _)| *had == name) {
            Some((_, had)) => *had = value,
            None => self.0.push((name, value)),
        }
    }
    pub fn remove(&mut self, name: &str) -> Option<V> {
        let at = self.0.iter().position(|(had, _)| had == name)?;
        Some(self.0.remove(at).1)
    }
    pub fn iter(&self) -> impl Iterator<Item = (&str, &V)> {
        self.0.iter().map(|(name, value)| (name.as_str(), value))
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl<V> FromIterator<(String, V)> for Named<V> {
    fn from_iter<I: IntoIterator<Item = (String, V)>>(from: I) -> Self {
        let mut out = Self::default();
        for (name, value) in from {
            out.set(name, value);
        }
        out
    }
}

impl<V: serde::Serialize> serde::Serialize for Named<V> {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_map(self.0.iter().map(|(name, value)| (name, value)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_read_as_script_reads_them() {
        let read = ["12abc", " -.5", "1.", ".", "-", "1e3x", "1e", "", "Infinity"].map(parse_float);
        assert_eq!(read, [Some(12.0), Some(-0.5), Some(1.0), None, None, Some(1000.0), Some(1.0), None, None]);
        assert_eq!(["12.9", " -3x", "x", "+"].map(parse_int), [Some(12.0), Some(-3.0), None, None]);
        assert_eq!(["", " 4 ", "4x", "1e2"].map(number), [Some(0.0), Some(4.0), None, Some(100.0)]);
        assert_eq!([show(1.0), show(-0.5), show(-0.0)], ["1", "-0.5", "0"]);
    }

    #[test]
    fn words_and_order() {
        assert_eq!(words(" 1  2 "), ["", "1", "2", ""]);
        let mut names = ["b10", "b2", "B1", "a_c", "a.b", "ab"];
        kit::js::sort_by(&mut names, |a, b| compare(a, b, true));
        assert_eq!(names, ["a_c", "a.b", "ab", "B1", "b2", "b10"]);
    }
}
