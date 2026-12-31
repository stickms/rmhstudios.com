//! JSON as `lib/toolbox/json.ts` reads it: a strict RFC 8259 scanner that says at which line and column a document
//! breaks, the value with its keys in the order written, and `JSON.stringify`'s way of writing it back.

use std::collections::HashMap;
use std::fmt::Write as _;

/// Deeper than this is refused rather than risking the call stack.
pub const MAX_DEPTH: usize = 1000;

/// What the empty tool shows its instrument with, and as its box's placeholder. It is never the box's text.
pub const EXAMPLE: &str = r#"{"name":"toolbox","tools":[{"id":"json","open":true},{"id":"csv","rows":120,"tags":["a","b"]}],"owner":null,"version":2}"#;

/// A document. A number is kept as the text it is written with; a date (TOML's) is written as a string here.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    Date(String),
    Arr(Vec<Value>),
    Obj(Vec<(String, Value)>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    Empty,
    UnexpectedCharacter,
    UnexpectedEnd,
    BadEscape,
    BadNumber,
    ControlCharacter,
    TrailingContent,
    ExpectedColon,
    ExpectedKey,
    ExpectedComma,
    TooDeep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Error {
    pub code: Code,
    /// 0-based, in UTF-16 code units.
    pub offset: usize,
    /// 1-based.
    pub line: usize,
    /// 1-based, in UTF-16 code units.
    pub column: usize,
}

/// JavaScript's `String(n)`.
pub fn js_number(n: f64) -> String {
    if n.is_nan() {
        return "NaN".to_owned();
    }
    if n == 0.0 {
        return "0".to_owned();
    }
    if n.is_infinite() {
        return if n > 0.0 { "Infinity" } else { "-Infinity" }.to_owned();
    }
    // The shortest digits that read back as `n`, and the power of ten of the first.
    let short = format!("{:e}", n.abs());
    let Some((mantissa, power)) = short.split_once('e') else { return short };
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let (k, at) = (digits.len() as i32, power.parse::<i32>().unwrap_or_default() + 1);
    let sign = if n < 0.0 { "-" } else { "" };
    let body = if k <= at && at <= 21 {
        digits + &"0".repeat((at - k) as usize)
    } else if 0 < at && at <= 21 {
        format!("{}.{}", &digits[..at as usize], &digits[at as usize..])
    } else if -6 < at && at <= 0 {
        format!("0.{}{digits}", "0".repeat((-at) as usize))
    } else {
        let point = if k > 1 { "." } else { "" };
        let plus = if at > 0 { "+" } else { "-" };
        format!("{}{point}{}e{plus}{}", &digits[..1], &digits[1..], (at - 1).abs())
    };
    format!("{sign}{body}")
}

/// A number as written in a document, as `JSON.parse` and back would write it. A whole number too long for that to
/// keep its digits stays as written.
fn number_text(written: &str) -> String {
    let n: f64 = written.parse().unwrap_or(f64::NAN);
    let whole = !written.contains(['.', 'e', 'E']);
    if whole && n.abs() > 9_007_199_254_740_991.0 { written.to_owned() } else { js_number(n) }
}

/// Members of an object in the order they are first written; a name written again takes the later value.
#[derive(Default)]
pub struct Members {
    list: Vec<(String, Value)>,
    at: HashMap<String, usize>,
}

impl Members {
    pub fn insert(&mut self, key: String, value: Value) -> bool {
        match self.at.get(&key) {
            Some(&at) => {
                self.list[at].1 = value;
                false
            }
            None => {
                self.at.insert(key.clone(), self.list.len());
                self.list.push((key, value));
                true
            }
        }
    }

    pub fn done(self) -> Value {
        Value::Obj(self.list)
    }
}

struct Scanner<'a> {
    s: &'a str,
    i: usize,
}

type Scan<T> = Result<T, (Code, usize)>;

impl Scanner<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.as_bytes().get(self.i).copied()
    }

    fn fail<T>(&self, code: Code) -> Scan<T> {
        Err((code, self.i))
    }

    fn ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.i += 1;
        }
    }

    fn value(&mut self, depth: usize) -> Scan<Value> {
        self.ws();
        let Some(c) = self.peek() else { return self.fail(Code::UnexpectedEnd) };
        if (c == b'{' || c == b'[') && depth >= MAX_DEPTH {
            return self.fail(Code::TooDeep);
        }
        match c {
            b'{' => self.object(depth + 1),
            b'[' => self.array(depth + 1),
            b'"' => self.string().map(Value::Str),
            b'-' | b'0'..=b'9' => self.number(),
            _ => {
                for (word, value) in [("true", Value::Bool(true)), ("false", Value::Bool(false)), ("null", Value::Null)]
                {
                    if self.s.as_bytes()[self.i..].starts_with(word.as_bytes()) {
                        self.i += word.len();
                        return Ok(value);
                    }
                }
                self.fail(Code::UnexpectedCharacter)
            }
        }
    }

    /// After a member: whether another follows.
    fn more(&mut self, close: u8) -> Scan<bool> {
        self.ws();
        match self.peek() {
            Some(b',') => {
                self.i += 1;
                Ok(true)
            }
            Some(c) if c == close => {
                self.i += 1;
                Ok(false)
            }
            None => self.fail(Code::UnexpectedEnd),
            _ => self.fail(Code::ExpectedComma),
        }
    }

    fn object(&mut self, depth: usize) -> Scan<Value> {
        self.i += 1;
        self.ws();
        let mut members = Members::default();
        if self.peek() == Some(b'}') {
            self.i += 1;
            return Ok(members.done());
        }
        loop {
            self.ws();
            match self.peek() {
                None => return self.fail(Code::UnexpectedEnd),
                Some(b'"') => {}
                _ => return self.fail(Code::ExpectedKey),
            }
            let key = self.string()?;
            self.ws();
            match self.peek() {
                None => return self.fail(Code::UnexpectedEnd),
                Some(b':') => self.i += 1,
                _ => return self.fail(Code::ExpectedColon),
            }
            members.insert(key, self.value(depth)?);
            if !self.more(b'}')? {
                return Ok(members.done());
            }
        }
    }

    fn array(&mut self, depth: usize) -> Scan<Value> {
        self.i += 1;
        self.ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.i += 1;
            return Ok(Value::Arr(items));
        }
        loop {
            items.push(self.value(depth)?);
            if !self.more(b']')? {
                return Ok(Value::Arr(items));
            }
        }
    }

    /// Four hexadecimal digits at byte `at`.
    fn hex(&self, at: usize) -> Option<u32> {
        let four = self.s.as_bytes().get(at..at + 4)?;
        four.iter().try_fold(0, |n, &b| Some(n * 16 + (b as char).to_digit(16)?))
    }

    fn string(&mut self) -> Scan<String> {
        self.i += 1;
        let mut out = String::new();
        let mut from = self.i;
        loop {
            match self.peek() {
                None => return self.fail(Code::UnexpectedEnd),
                Some(b'"') => {
                    out.push_str(&self.s[from..self.i]);
                    self.i += 1;
                    return Ok(out);
                }
                Some(c) if c < 0x20 => return self.fail(Code::ControlCharacter),
                Some(b'\\') => {
                    out.push_str(&self.s[from..self.i]);
                    let Some(&escape) = self.s.as_bytes().get(self.i + 1) else {
                        return Err((Code::UnexpectedEnd, self.i + 1));
                    };
                    let plain = match escape {
                        b'"' => Some('"'),
                        b'\\' => Some('\\'),
                        b'/' => Some('/'),
                        b'b' => Some('\u{8}'),
                        b'f' => Some('\u{c}'),
                        b'n' => Some('\n'),
                        b'r' => Some('\r'),
                        b't' => Some('\t'),
                        _ => None,
                    };
                    if let Some(c) = plain {
                        out.push(c);
                        self.i += 2;
                    } else if escape == b'u'
                        && let Some(high) = self.hex(self.i + 2)
                    {
                        self.i += 6;
                        let pair = (0xd800..0xdc00)
                            .contains(&high)
                            .then(|| self.s.as_bytes()[self.i..].starts_with(b"\\u").then(|| self.hex(self.i + 2)))
                            .flatten()
                            .flatten()
                            .filter(|low| (0xdc00..0xe000).contains(low));
                        let code = match pair {
                            Some(low) => {
                                self.i += 6;
                                0x10000 + ((high - 0xd800) << 10) + (low - 0xdc00)
                            }
                            None => high,
                        };
                        out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                    } else {
                        return self.fail(Code::BadEscape);
                    }
                    from = self.i;
                }
                Some(_) => self.i += 1,
            }
        }
    }

    fn number(&mut self) -> Scan<Value> {
        let start = self.i;
        let length = number_length(&self.s[start..]).ok_or((Code::BadNumber, start))?;
        let next = self.s.as_bytes().get(start + length);
        if next.is_some_and(|&c| c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-')) {
            return self.fail(Code::BadNumber);
        }
        self.i += length;
        Ok(Value::Num(number_text(&self.s[start..self.i])))
    }
}

/// How long the number at the start of `text` is, by JSON's grammar.
pub fn number_length(text: &str) -> Option<usize> {
    let b = text.as_bytes();
    let digits = |mut at: usize| {
        while b.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        at
    };
    let mut at = usize::from(b.first() == Some(&b'-'));
    at = match b.get(at) {
        Some(b'0') => at + 1,
        Some(b'1'..=b'9') => digits(at),
        _ => return None,
    };
    if b.get(at) == Some(&b'.') && digits(at + 1) > at + 1 {
        at = digits(at + 1);
    }
    if matches!(b.get(at), Some(b'e' | b'E')) {
        let from = at + 1 + usize::from(matches!(b.get(at + 1), Some(b'+' | b'-')));
        if digits(from) > from {
            at = digits(from);
        }
    }
    Some(at)
}

/// The document `text` holds, or its first error.
pub fn parse(text: &str) -> Result<Value, Error> {
    if text.trim().is_empty() {
        return Err(Error { code: Code::Empty, offset: 0, line: 1, column: 1 });
    }
    let mut scanner = Scanner { s: text, i: 0 };
    let read = scanner.value(0).and_then(|value| {
        scanner.ws();
        if scanner.i < text.len() { scanner.fail(Code::TrailingContent) } else { Ok(value) }
    });
    read.map_err(|(code, at)| {
        let before = &text.as_bytes()[..at.min(text.len())];
        let line_start = before.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
        // Every error is found at the start of a character.
        let units = |part: &str| part.encode_utf16().count();
        let head = text.get(..before.len()).unwrap_or(text);
        Error {
            code,
            offset: units(head),
            line: before.iter().filter(|&&b| b == b'\n').count() + 1,
            column: units(head.get(line_start..).unwrap_or_default()) + 1,
        }
    })
}

/// A string between its quotes, as `JSON.stringify` writes it.
pub fn quote(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write(value: &Value, indent: &str, depth: usize, out: &mut String) {
    let line = |depth: usize, out: &mut String| {
        if !indent.is_empty() {
            out.push('\n');
            for _ in 0..depth {
                out.push_str(indent);
            }
        }
    };
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        // What JSON cannot say is null.
        Value::Num(n) if n.ends_with("Infinity") || n == "NaN" => out.push_str("null"),
        Value::Num(n) => out.push_str(n),
        Value::Str(s) | Value::Date(s) => quote(s, out),
        Value::Arr(items) if items.is_empty() => out.push_str("[]"),
        Value::Obj(members) if members.is_empty() => out.push_str("{}"),
        Value::Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                line(depth + 1, out);
                write(item, indent, depth + 1, out);
            }
            line(depth, out);
            out.push(']');
        }
        Value::Obj(members) => {
            out.push('{');
            for (i, (key, item)) in members.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                line(depth + 1, out);
                quote(key, out);
                out.push(':');
                if !indent.is_empty() {
                    out.push(' ');
                }
                write(item, indent, depth + 1, out);
            }
            line(depth, out);
            out.push('}');
        }
    }
}

/// `JSON.stringify(value, null, indent)`; an empty `indent` is the minified form.
pub fn stringify(value: &Value, indent: &str) -> String {
    let mut out = String::new();
    write(value, indent, 0, &mut out);
    out
}

/// Every object's members in the order of their names, all the way down.
pub fn sort_keys(value: &mut Value) {
    match value {
        Value::Arr(items) => items.iter_mut().for_each(sort_keys),
        Value::Obj(members) => {
            members.sort_by(|a, b| a.0.cmp(&b.0));
            members.iter_mut().for_each(|(_, v)| sort_keys(v));
        }
        _ => {}
    }
}

/// The layout named by the tool's list: `2`, `4`, `tab` or `minify`.
pub fn indent(choice: &str) -> &'static str {
    match choice {
        "4" => "    ",
        "tab" => "\t",
        "minify" => "",
        _ => "  ",
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub objects: usize,
    pub arrays: usize,
    pub keys: usize,
    pub strings: usize,
    pub numbers: usize,
    pub booleans: usize,
    pub nulls: usize,
    /// Nesting depth: a scalar is 0, `[]` is 1.
    pub depth: usize,
}

pub fn stats(value: &Value) -> Stats {
    let mut s = Stats::default();
    let mut stack = vec![(value, 0)];
    while let Some((value, d)) = stack.pop() {
        match value {
            Value::Arr(items) => {
                s.arrays += 1;
                s.depth = s.depth.max(d + 1);
                stack.extend(items.iter().map(|item| (item, d + 1)));
            }
            Value::Obj(members) => {
                s.objects += 1;
                s.depth = s.depth.max(d + 1);
                s.keys += members.len();
                stack.extend(members.iter().map(|(_, item)| (item, d + 1)));
            }
            Value::Null => s.nulls += 1,
            Value::Str(_) | Value::Date(_) => s.strings += 1,
            Value::Num(_) => s.numbers += 1,
            Value::Bool(_) => s.booleans += 1,
        }
    }
    s
}

/// How deep each line of a laid-out document stands (brackets open before it), for the silhouette of its shape:
/// at most `bars` values, each the deepest of its share of the lines.
pub fn silhouette(value: &Value, bars: usize) -> Vec<usize> {
    let laid = stringify(value, " ");
    let depths: Vec<usize> = laid
        .split('\n')
        .map(|line| {
            let deep = line.len() - line.trim_start_matches(' ').len();
            // The line that opens a level already belongs to it.
            deep + usize::from(line.ends_with(['{', '[']))
        })
        .collect();
    let n = depths.len().min(bars);
    (0..n)
        .map(|i| {
            let (from, to) = (i * depths.len() / n, (i + 1) * depths.len() / n);
            depths[from..to].iter().copied().max().unwrap_or_default()
        })
        .collect()
}

/// The outline of a silhouette, in a box `values.len()` wide and 100 tall: a bar a value.
pub fn skyline(values: &[usize]) -> String {
    let top = values.iter().copied().max().unwrap_or_default().max(1);
    let mut path = String::from("M0 100");
    for (x, &v) in values.iter().enumerate() {
        let y = 100 - 8 - v * 92 / top;
        let _ = write!(path, "V{y}H{}", x + 1);
    }
    path.push_str("V100Z");
    path
}

/// The line an error stands on, around its column: what is before the spot, the character at it, and the rest.
pub fn excerpt(text: &str, line: usize, column: usize) -> (String, String, String) {
    const SIDE: usize = 36;
    let line: Vec<char> = text
        .split('\n')
        .nth(line.saturating_sub(1))
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let (mut at, mut units) = (0, 1);
    while at < line.len() && units < column {
        units += line[at].len_utf16();
        at += 1;
    }
    let from = at.saturating_sub(SIDE);
    let mut before: String = line[from..at].iter().collect();
    if from > 0 {
        before.insert(0, '…');
    }
    let here = line.get(at).map_or_else(|| " ".to_owned(), ToString::to_string);
    let mut after: String = line.iter().skip(at + 1).take(SIDE).collect();
    if line.len() > at + 1 + SIDE {
        after.push('…');
    }
    (before, here, after)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_every_kind_of_valid_document() {
        for doc in ["{}", "[]", "0", "-1.5e+10", "\"a\\u00e9\\n\"", "true", "null", " {\"a\":[1,{\"b\":null}]} "] {
            assert!(parse(doc).is_ok(), "{doc}");
        }
    }

    #[test]
    fn refuses_broken_documents() {
        for doc in [
            "{",
            "[1,]",
            "{\"a\":1,}",
            "{'a':1}",
            "01",
            "1.",
            "\"\\x\"",
            "[1 2]",
            "{\"a\" 1}",
            "tru",
            "\"a\tb\"",
            "{} x",
            "-",
            "\"\\u12",
            "\"é",
        ] {
            assert!(parse(doc).is_err(), "{doc}");
        }
    }

    #[test]
    fn says_line_column_and_reason() {
        let at = |doc: &str| parse(doc).unwrap_err();
        assert_eq!(
            at("{\n  \"a\": 1,\n  \"b\" 2\n}"),
            Error { code: Code::ExpectedColon, offset: 18, line: 3, column: 7 }
        );
        assert_eq!(at("[1,2"), Error { code: Code::UnexpectedEnd, offset: 4, line: 1, column: 5 });
        assert_eq!((at("{\"a\":1} {}").code, at("{\"a\":1} {}").column), (Code::TrailingContent, 9));
        assert_eq!(at("   ").code, Code::Empty);
        assert_eq!((at("{1:2}").code, at("{1:2}").column), (Code::ExpectedKey, 2));
        let deep = at(&("[".repeat(5000) + &"]".repeat(5000)));
        assert_eq!((deep.code, deep.column), (Code::TooDeep, 1001));
        // A column counts UTF-16 code units, as the browser's does.
        assert_eq!(at("[\"😀\" x").column, 7);
    }

    fn formatted(doc: &str, layout: &str, sorted: bool) -> String {
        let mut value = parse(doc).unwrap();
        if sorted {
            sort_keys(&mut value);
        }
        stringify(&value, indent(layout))
    }

    #[test]
    fn indents_minifies_and_sorts() {
        let doc = "{\"b\":1,\"a\":[1,2]}";
        assert_eq!(formatted(doc, "2", false), "{\n  \"b\": 1,\n  \"a\": [\n    1,\n    2\n  ]\n}");
        assert_eq!(formatted(doc, "tab", true), "{\n\t\"a\": [\n\t\t1,\n\t\t2\n\t],\n\t\"b\": 1\n}");
        assert_eq!(formatted(" { \"b\" : 1 } ", "minify", false), "{\"b\":1}");
        assert_eq!(
            formatted("{\"z\":{\"y\":1,\"x\":2},\"a\":[{\"d\":1,\"c\":2}]}", "minify", true),
            "{\"a\":[{\"c\":2,\"d\":1}],\"z\":{\"x\":2,\"y\":1}}"
        );
    }

    #[test]
    fn writes_values_as_the_browser_does() {
        assert_eq!(formatted("[1.0,1e3,-0,1e21,1.5e-7,0.000001]", "minify", false), "[1,1000,0,1e+21,1.5e-7,0.000001]");
        assert_eq!(formatted("12345678901234567890", "2", false), "12345678901234567890");
        assert_eq!(formatted("\"\\u00e9\\ud83d\\ude00\\u0001\\/\"", "2", false), "\"é😀\\u0001/\"");
        assert_eq!(formatted("{\"a\":1,\"b\":2,\"a\":3}", "minify", false), "{\"a\":3,\"b\":2}");
    }

    #[test]
    fn counts_every_kind_and_the_depth() {
        let s = stats(&parse("{\"a\":[1,\"x\",true,null,{\"b\":{}}]}").unwrap());
        let expected =
            Stats { objects: 3, arrays: 1, keys: 2, strings: 1, numbers: 1, booleans: 1, nulls: 1, depth: 4 };
        assert_eq!(s, expected);
        assert_eq!(stats(&parse("5").unwrap()).depth, 0);
        assert_eq!(silhouette(&parse("{\"a\":[1]}").unwrap(), 100), [1, 2, 2, 1, 0]);
        assert_eq!(silhouette(&parse("[1,2,3,4,5,6,7,8]").unwrap(), 3).len(), 3);
        assert_eq!(skyline(&[1, 2]), "M0 100V46H1V0H2V100Z");
    }

    #[test]
    fn shows_the_spot_of_an_error() {
        assert_eq!(excerpt("{\n  \"b\" 2\n}", 2, 7), ("  \"b\" ".to_owned(), "2".to_owned(), String::new()));
        assert_eq!(excerpt("[1,2", 1, 5), ("[1,2".to_owned(), " ".to_owned(), String::new()));
        let long = "x".repeat(200);
        let (before, _, after) = excerpt(&long, 1, 100);
        assert_eq!((before.chars().count(), after.chars().count()), (37, 37));
    }
}
