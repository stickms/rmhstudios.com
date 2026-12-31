//! JSON that may be anybody's, read as what it is before it is asked for anything. `kit::json` reads what this program
//! wrote itself and wants to know the type; a file in a HUD or a setting of an older editor can hold something else.

use crate::js::{Named, number, show};

#[derive(Clone, Debug, PartialEq)]
pub enum Any {
    Null,
    Flag(bool),
    Number(f64),
    Text(String),
    List(Vec<Any>),
    /// As they were written. Of two with one name the last counts.
    Map(Vec<(String, Any)>),
}

/// Lists in lists past this are not read: nothing here has them.
const DEEPEST: usize = 100;

impl Any {
    /// None for what is not JSON.
    pub fn read(text: &str) -> Option<Self> {
        let mut from = Reader { text, at: 0 };
        let value = from.value(0)?;
        from.space();
        (from.at == text.len()).then_some(value)
    }

    pub fn get(&self, name: &str) -> Option<&Self> {
        let Self::Map(all) = self else { return None };
        all.iter().rev().find(|(had, _)| had == name).map(|(_, value)| value)
    }
    pub fn text(&self) -> Option<&str> {
        if let Self::Text(text) = self { Some(text) } else { None }
    }
    pub fn number(&self) -> Option<f64> {
        if let Self::Number(n) = self { Some(*n) } else { None }
    }
    pub fn flag(&self) -> Option<bool> {
        if let Self::Flag(flag) = self { Some(*flag) } else { None }
    }
    pub fn list(&self) -> Option<&[Self]> {
        if let Self::List(all) = self { Some(all) } else { None }
    }
    /// The texts of a list, without what is no text.
    pub fn texts(&self) -> Vec<String> {
        self.list().unwrap_or_default().iter().filter_map(|one| one.text().map(str::to_owned)).collect()
    }

    /// `JSON.stringify(value, null, 2)`.
    pub fn pretty(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, Some(0));
        out
    }
    /// `JSON.stringify(value)`.
    pub fn compact(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, None);
        out
    }

    fn write(&self, out: &mut String, deep: Option<usize>) {
        let inside = deep.map(|deep| deep + 1);
        let line = |out: &mut String, deep: Option<usize>| {
            if let Some(deep) = deep {
                out.push('\n');
                out.extend(std::iter::repeat_n("  ", deep));
            }
        };
        match self {
            Self::Null => out.push_str("null"),
            Self::Flag(flag) => out.push_str(if *flag { "true" } else { "false" }),
            Self::Number(n) => out.push_str(&show(*n)),
            Self::Text(text) => quote(out, text),
            Self::List(all) if all.is_empty() => out.push_str("[]"),
            Self::Map(all) if all.is_empty() => out.push_str("{}"),
            Self::List(all) => {
                for (at, one) in all.iter().enumerate() {
                    out.push(if at == 0 { '[' } else { ',' });
                    line(out, inside);
                    one.write(out, inside);
                }
                line(out, deep);
                out.push(']');
            }
            Self::Map(all) => {
                for (at, (name, one)) in all.iter().enumerate() {
                    out.push(if at == 0 { '{' } else { ',' });
                    line(out, inside);
                    quote(out, name);
                    out.push_str(if deep.is_some() { ": " } else { ":" });
                    one.write(out, inside);
                }
                line(out, deep);
                out.push('}');
            }
        }
    }
}

impl From<&str> for Any {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}
impl From<bool> for Any {
    fn from(flag: bool) -> Self {
        Self::Flag(flag)
    }
}
impl From<f64> for Any {
    fn from(n: f64) -> Self {
        Self::Number(n)
    }
}
impl From<&[String]> for Any {
    fn from(all: &[String]) -> Self {
        Self::List(all.iter().map(|text| text.as_str().into()).collect())
    }
}
impl From<&Named<String>> for Any {
    fn from(all: &Named<String>) -> Self {
        Self::Map(all.iter().map(|(name, value)| (name.to_owned(), value.as_str().into())).collect())
    }
}

/// A map written in the program.
pub fn map<const N: usize>(all: [(&str, Any); N]) -> Any {
    Any::Map(all.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}

fn quote(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        let short = match c {
            '"' => '"',
            '\\' => '\\',
            '\n' => 'n',
            '\r' => 'r',
            '\t' => 't',
            '\u{8}' => 'b',
            '\u{c}' => 'f',
            c if c < ' ' => {
                out.push_str("\\u00");
                out.extend([u32::from(c) >> 4, u32::from(c) & 15].map(|n| char::from_digit(n, 16).unwrap_or('0')));
                continue;
            }
            c => {
                out.push(c);
                continue;
            }
        };
        out.extend(['\\', short]);
    }
    out.push('"');
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn next(&self) -> u8 {
        self.text.as_bytes().get(self.at).copied().unwrap_or(0)
    }
    fn space(&mut self) {
        while matches!(self.next(), b' ' | b'\n' | b'\r' | b'\t') {
            self.at += 1;
        }
    }
    fn eat(&mut self, byte: u8) -> bool {
        self.space();
        let is = self.next() == byte;
        self.at += usize::from(is);
        is
    }

    fn value(&mut self, deep: usize) -> Option<Any> {
        self.space();
        if deep > DEEPEST {
            return None;
        }
        Some(match self.next() {
            b'"' => Any::Text(self.string()?),
            b'[' => {
                self.at += 1;
                let mut all = Vec::new();
                if !self.eat(b']') {
                    loop {
                        all.push(self.value(deep + 1)?);
                        if self.eat(b']') {
                            break;
                        }
                        self.eat(b',').then_some(())?;
                    }
                }
                Any::List(all)
            }
            b'{' => {
                self.at += 1;
                let mut all = Vec::new();
                if !self.eat(b'}') {
                    loop {
                        self.space();
                        let name = self.string()?;
                        self.eat(b':').then_some(())?;
                        all.push((name, self.value(deep + 1)?));
                        if self.eat(b'}') {
                            break;
                        }
                        self.eat(b',').then_some(())?;
                    }
                }
                Any::Map(all)
            }
            b'-' | b'0'..=b'9' => Any::Number(self.number()?),
            _ => {
                let words = [("null", Any::Null), ("true", Any::Flag(true)), ("false", Any::Flag(false))];
                let (word, value) = words.into_iter().find(|(word, _)| self.text[self.at..].starts_with(word))?;
                self.at += word.len();
                value
            }
        })
    }

    fn digits(&mut self) -> usize {
        let from = self.at;
        while self.next().is_ascii_digit() {
            self.at += 1;
        }
        self.at - from
    }

    fn number(&mut self) -> Option<f64> {
        let from = self.at;
        self.at += usize::from(self.next() == b'-');
        let zero = self.next() == b'0';
        let whole = self.digits();
        // `01` is no number.
        if whole == 0 || zero && whole > 1 {
            return None;
        }
        if self.next() == b'.' {
            self.at += 1;
            (self.digits() > 0).then_some(())?;
        }
        if matches!(self.next(), b'e' | b'E') {
            self.at += 1;
            self.at += usize::from(matches!(self.next(), b'+' | b'-'));
            (self.digits() > 0).then_some(())?;
        }
        number(&self.text[from..self.at])
    }

    fn half(&mut self) -> Option<u32> {
        let digits = self.text.get(self.at..self.at + 4).filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit()))?;
        self.at += 4;
        u32::from_str_radix(digits, 16).ok()
    }

    fn string(&mut self) -> Option<String> {
        (self.next() == b'"').then_some(())?;
        self.at += 1;
        let mut out = String::new();
        loop {
            let rest = &self.text[self.at..];
            let end = rest.find(|c| c == '"' || c == '\\' || c < ' ')?;
            out.push_str(&rest[..end]);
            self.at += end + 1;
            match rest.as_bytes()[end] {
                b'"' => return Some(out),
                b'\\' => {}
                _ => return None,
            }
            let escape = self.next();
            self.at += 1;
            out.push(match escape {
                b'"' | b'\\' | b'/' => escape as char,
                b'b' => '\u{8}',
                b'f' => '\u{c}',
                b'n' => '\n',
                b'r' => '\r',
                b't' => '\t',
                b'u' => {
                    let first = self.half()?;
                    let back = self.at;
                    let mut code = first;
                    if (0xd800..0xdc00).contains(&first) && self.text[self.at..].starts_with("\\u") {
                        self.at += 2;
                        let second = self.half()?;
                        if (0xdc00..0xe000).contains(&second) {
                            code = 0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00);
                        } else {
                            self.at = back;
                        }
                    }
                    // Half a pair is no character.
                    char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)
                }
                _ => return None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_and_writes_json() {
        let text = r#" {"a":[1,-0.5,2e3,true,null,{}],"b":"\u00e9\ud83d\ude00\ud800\u0041\t\"/","a2":[]} "#;
        let read = Any::read(text).unwrap();
        assert_eq!(read.get("b").and_then(Any::text), Some("é\u{1F600}\u{fffd}A\t\"/"));
        assert_eq!(
            read.compact(),
            "{\"a\":[1,-0.5,2000,true,null,{}],\"b\":\"é\u{1F600}\u{fffd}A\\t\\\"/\",\"a2\":[]}"
        );
        assert_eq!(map([("x", Any::List(vec![Any::Null]))]).pretty(), "{\n  \"x\": [\n    null\n  ]\n}");
        assert_eq!(Any::read(r#"{"a":1,"a":2}"#).unwrap().get("a").and_then(Any::number), Some(2.0));
    }

    #[test]
    fn what_is_no_json_is_nothing() {
        let wrong = [
            "",
            "[1,]",
            "{,}",
            "[1 2]",
            "01",
            "1.",
            "-",
            "tru",
            "\"\n\"",
            "\"\\x\"",
            "\"\\u+123\"",
            "{\"a\"}",
            "[] []",
            "\"é",
            "\"\\",
            "\u{feff}1",
        ];
        for text in wrong {
            assert_eq!(Any::read(text), None, "{text}");
        }
        assert_eq!(Any::read(&"[".repeat(100_000)), None);
    }
}
