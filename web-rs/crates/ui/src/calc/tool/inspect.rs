//! The logic of the inspect tools, apart from the browser, with its tests: what `lib/toolbox/regex.ts`,
//! `regex-build.ts`, `regex-explain.ts` and `colorblind.ts` work out. Matching itself is the browser's `RegExp`.
//!
//! Places in a text are JavaScript's: counted in UTF-16 units.

use std::fmt::Write as _;

use crate::calc::html::esc;
use crate::calc::js_space;
use crate::calc::toolbox::colour::{Rgb, parse_color, to_hex};

// ---------------------------------------------------------------------------
// Testing a pattern
// ---------------------------------------------------------------------------

pub const MAX_MATCHES: usize = 1000;
/// Matches listed in detail; the highlight shows them all.
pub const LIST_LIMIT: usize = 100;
/// As much of the test text as the AI helper is sent (`REGEX_AI_LIMITS`).
pub const AI_SAMPLE: usize = 2000;
pub const AI_PROMPT: usize = 600;

pub const FLAGS: [char; 6] = ['g', 'i', 'm', 's', 'u', 'y'];

/// What an untouched tester shows: the pattern its placeholder names, a text for it and where it matches.
pub const EXAMPLE_PATTERN: &str = r"(?<year>\d{4})-(\d{2})";
pub const EXAMPLE_TEXT: &str = "Released 2026-11-20, patched 2026-12-01.";
pub const EXAMPLE_SPANS: [(usize, usize); 2] = [(9, 16), (29, 36)];

/// A pattern pasted as a literal (`/ab+c/gi`): its source and its flags.
pub fn literal(pattern: &str) -> Option<(&str, &str)> {
    let rest = pattern.strip_prefix('/')?;
    let (source, flags) = rest.rsplit_once('/')?;
    flags.bytes().all(|b| b.is_ascii_lowercase()).then_some((source, flags))
}

/// What `new RegExp` is given: a literal unwrapped, its flags merged with the chosen ones, and `d` for the places of
/// the groups. A flag twice over in what was typed counts once.
pub fn compile_parts<'a>(pattern: &'a str, chosen: &str) -> (&'a str, String) {
    let (source, own) = literal(pattern).unwrap_or((pattern, ""));
    let mut flags = String::new();
    for flag in chosen.chars().chain(own.chars()).chain(['d']) {
        if !flags.contains(flag) {
            flags.push(flag);
        }
    }
    (source, flags)
}

/// The name of each capturing group of `source`, in order; None where it has none.
pub fn group_names(source: &str) -> Vec<Option<String>> {
    let chars: Vec<char> = source.chars().collect();
    let mut names = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 2,
            '[' => {
                let mut end = i + 1;
                while end < chars.len() && chars[end] != ']' {
                    end += if chars[end] == '\\' { 2 } else { 1 };
                }
                i = if end < chars.len() { end + 1 } else { i + 1 };
            }
            '(' => {
                if chars.get(i + 1) != Some(&'?') {
                    names.push(None);
                } else if chars.get(i + 2) == Some(&'<')
                    && let Some((name, _)) = group_name(&chars[i + 3..])
                {
                    names.push(Some(name));
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    names
}

/// `([A-Za-z_$][\w$]*)>` at the start: the name, and how many characters it and its `>` take.
fn group_name(chars: &[char]) -> Option<(String, usize)> {
    let start = |c: char| c.is_ascii_alphabetic() || c == '_' || c == '$';
    if !chars.first().copied().is_some_and(start) {
        return None;
    }
    let length = chars.iter().position(|&c| !(start(c) || c.is_ascii_digit()))?;
    (chars[length] == '>').then(|| (chars[..length].iter().collect(), length + 1))
}

/// Where to look next after an empty match at `at`: one unit on, or two over an astral character under `u`.
pub fn next_index(text: &[u16], at: usize, unicode: bool) -> usize {
    let pair = text.get(at).is_some_and(|u| (0xD800..0xDC00).contains(u))
        && text.get(at + 1).is_some_and(|u| (0xDC00..0xE000).contains(u));
    at + if unicode && pair { 2 } else { 1 }
}

#[derive(Debug, PartialEq)]
pub struct Segment {
    pub text: String,
    /// Which match it is; None between matches.
    pub at: Option<usize>,
}

/// The text cut into alternating plain and matched runs, from each match's start and end.
pub fn segments(text: &[u16], matches: &[(usize, usize)]) -> Vec<Segment> {
    let cut = |from: usize, to: usize| String::from_utf16_lossy(&text[from.min(text.len())..to.min(text.len())]);
    let mut out = Vec::new();
    let mut cursor = 0;
    for (i, &(start, end)) in matches.iter().enumerate() {
        if start > cursor {
            out.push(Segment { text: cut(cursor, start), at: None });
        }
        if end > start {
            out.push(Segment { text: cut(start, end), at: Some(i) });
        }
        cursor = cursor.max(end);
    }
    if cursor < text.len() {
        out.push(Segment { text: cut(cursor, text.len()), at: None });
    }
    out
}

/// The text behind the field, its matches lit. Neighbours take turns in two looks, so they can be told apart.
pub fn lit(text: &str, matches: &[(usize, usize)]) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut out = String::new();
    for segment in segments(&units, matches) {
        match segment.at {
            None => out.push_str(&esc(&segment.text)),
            Some(i) => {
                let turn = if i % 2 == 0 { "a" } else { "b" };
                let _ = write!(out, r#"<mark data-turn="{turn}">{}</mark>"#, esc(&segment.text));
            }
        }
    }
    // A last line that is empty still takes its height, as it does in the field.
    out.push('\u{200b}');
    out
}

// ---------------------------------------------------------------------------
// Building a pattern
// ---------------------------------------------------------------------------

pub struct Block {
    /// Its word is `regex-block-<id>`.
    pub id: &'static str,
    pub english: &'static str,
    pub snippet: &'static str,
    /// How far back from the end of what it puts in the cursor lands.
    pub back: usize,
}

const fn block(id: &'static str, english: &'static str, snippet: &'static str, back: usize) -> Block {
    Block { id, english, snippet, back }
}

pub const BLOCKS: [Block; 15] = [
    block("digit", "Digit", r"\d", 0),
    block("letter", "Letter", "[A-Za-z]", 0),
    block("word", "Word character", r"\w", 0),
    block("space", "Whitespace", r"\s", 0),
    block("any", "Any character", ".", 0),
    block("start", "Start", "^", 0),
    block("end", "End", "$", 0),
    block("word-boundary", "Word edge", r"\b", 0),
    block("set", "Choice of characters", "[]", 1),
    block("group", "Group", "()", 1),
    block("named-group", "Named group", "(?<name>)", 1),
    block("or", "Or", "|", 0),
    block("optional", "Optional", "?", 0),
    block("one-or-more", "One or more", "+", 0),
    block("zero-or-more", "Any number", "*", 0),
];

/// `text` with `snippet` over the selection, and where the cursor goes. All in UTF-16 units.
pub fn insert_at(text: &str, start: usize, end: usize, snippet: &str, back: usize) -> (String, usize) {
    let units: Vec<u16> = text.encode_utf16().collect();
    let start = start.min(units.len());
    let end = end.min(units.len()).max(start);
    let mut out = units[..start].to_vec();
    out.extend(snippet.encode_utf16());
    let cursor = out.len().saturating_sub(back);
    out.extend_from_slice(&units[end..]);
    (String::from_utf16_lossy(&out), cursor)
}

pub struct Recipe {
    /// Its word is `regex-recipe-<id>`.
    pub id: &'static str,
    pub english: &'static str,
    pub pattern: &'static str,
    pub flags: &'static str,
    pub sample: &'static str,
}

const fn recipe(
    id: &'static str,
    english: &'static str,
    pattern: &'static str,
    flags: &'static str,
    sample: &'static str,
) -> Recipe {
    Recipe { id, english, pattern, flags, sample }
}

pub const RECIPES: [Recipe; 12] = [
    recipe(
        "email",
        "Email address",
        r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+",
        "gi",
        "Write to ada@example.com or grace.hopper@navy.mil for details.",
    ),
    recipe(
        "url",
        "Web address",
        r"https?:\/\/[^\s/$.?#].[^\s]*",
        "gi",
        "Docs at https://example.com/guide?x=1 and http://localhost:7005/tools.",
    ),
    recipe(
        "ipv4",
        "IPv4 address",
        r"\b(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)\b",
        "g",
        "Servers: 192.168.0.1, 10.0.0.255 and 999.1.1.1 (not valid).",
    ),
    recipe(
        "date",
        "Date (YYYY-MM-DD)",
        r"(?<year>\d{4})-(?<month>0[1-9]|1[0-2])-(?<day>0[1-9]|[12]\d|3[01])",
        "g",
        "Released 2026-11-20, patched 2026-12-01, not 2026-13-45.",
    ),
    recipe(
        "time",
        "24-hour time",
        r"\b(?:[01]\d|2[0-3]):[0-5]\d(?::[0-5]\d)?\b",
        "g",
        "Doors 18:30, show 20:00:15, never 25:61.",
    ),
    recipe("hex-color", "Hex colour", r"#(?:[0-9a-f]{3}){1,2}\b", "gi", "Use #fff, #0B0D10 and #2563eb, not #12345."),
    recipe("phone", "Phone number", r"\+?\d[\d\s().-]{7,}\d", "g", "Call +1 (555) 010-9999 or 020 7946 0958 today."),
    recipe(
        "uuid",
        "UUID",
        r"\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b",
        "gi",
        "id=123e4567-e89b-12d3-a456-426614174000 and 550e8400-e29b-41d4-a716-446655440000",
    ),
    recipe("hashtag", "Hashtag", r"(?<![\w&])#([A-Za-z]\w*)", "g", "Loving #steel and #design, but not a#b or #1."),
    recipe("number", "Number", r"-?\d+(?:\.\d+)?", "g", "Temps were -3.5, 0 and 12 degrees; the total was 1204."),
    recipe(
        "duplicate-words",
        "Repeated words",
        r"\b(\w+)\s+\1\b",
        "gi",
        "This sentence has has a repeated word, and the the other one.",
    ),
    recipe("trim", "Leading and trailing spaces", r"^\s+|\s+$", "gm", "   padded line   \nclean line\n\ttabbed"),
];

#[derive(Clone, Copy, PartialEq)]
enum Run {
    Digit,
    Letter,
    Space,
    Char(char),
}

fn runs(sample: &str, is_letter: &dyn Fn(char) -> bool) -> Vec<(Run, String)> {
    let mut out: Vec<(Run, String)> = Vec::new();
    for c in sample.chars() {
        let kind = if c.is_ascii_digit() {
            Run::Digit
        } else if is_letter(c) {
            Run::Letter
        } else if js_space(c) {
            Run::Space
        } else {
            Run::Char(c)
        };
        match out.last_mut() {
            Some((last, text)) if *last == kind => text.push(c),
            _ => out.push((kind, c.to_string())),
        }
    }
    out
}

fn quantify(unit: &str, min: usize, max: usize) -> String {
    match (min, max) {
        (1, 1) => unit.to_owned(),
        _ if min == max => format!("{unit}{{{min}}}"),
        _ => format!("{unit}{{{min},{max}}}"),
    }
}

fn escaped(c: char) -> String {
    if r".*+?^${}()|[]\/".contains(c) { format!("\\{c}") } else { c.to_string() }
}

/// One anchored pattern that fits every line of `input`, or None where they do not share one shape. `is_letter` is
/// `\p{L}`: the browser asks its own engine.
pub fn suggest(input: &str, is_letter: &dyn Fn(char) -> bool) -> Option<String> {
    let all: Vec<Vec<(Run, String)>> = input
        .split('\n')
        .map(|line| line.trim_matches(js_space))
        .filter(|line| !line.is_empty())
        .take(100)
        .map(|line| runs(line, is_letter))
        .collect();
    let first = all.first()?;
    let same =
        |other: &Vec<(Run, String)>| other.len() == first.len() && other.iter().zip(first).all(|(a, b)| a.0 == b.0);
    if !all.iter().all(same) {
        return None;
    }
    let mut out = String::from("^");
    for (i, (kind, _)) in first.iter().enumerate() {
        let column = || all.iter().map(|runs| runs[i].1.as_str());
        let min = column().map(|t| t.chars().count()).min()?;
        let max = column().map(|t| t.chars().count()).max()?;
        let unit = match kind {
            Run::Digit => r"\d".to_owned(),
            Run::Space => r"\s".to_owned(),
            Run::Char(c) => escaped(*c),
            Run::Letter => {
                let all_of = |is: fn(&char) -> bool| column().all(|t| t.chars().all(|c| is(&c)));
                if all_of(char::is_ascii_lowercase) {
                    "[a-z]"
                } else if all_of(char::is_ascii_uppercase) {
                    "[A-Z]"
                } else if all_of(char::is_ascii_alphabetic) {
                    "[A-Za-z]"
                } else {
                    r"\p{L}"
                }
                .to_owned()
            }
        };
        out += &quantify(&unit, min, max);
    }
    out.push('$');
    Some(out)
}

/// The flags a suggested pattern is tried with: `\p{L}` needs `u`.
pub fn suggested_flags(pattern: &str) -> &'static str {
    if pattern.contains(r"\p{") { "gmu" } else { "gm" }
}

// ---------------------------------------------------------------------------
// A pattern for other languages
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub enum Language {
    Literal,
    Constructor,
    Python,
}

/// A JSON string, as `JSON.stringify` writes one.
fn quoted(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

/// A name of `\w` characters and the `>` after `open`, at the start of `rest`.
fn named<'a>(rest: &'a str, open: &str) -> Option<(&'a str, &'a str)> {
    let rest = rest.strip_prefix(open)?;
    let (name, after) = rest.split_once('>')?;
    let mut chars = name.chars();
    let good = chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    good.then_some((name, after))
}

/// Every `open name>` rewritten as `write` has it.
fn rewrite(text: &str, open: &str, write: impl Fn(&str) -> String) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(open) {
        out.push_str(&rest[..at]);
        match named(&rest[at..], open) {
            Some((name, after)) => {
                out += &write(name);
                rest = after;
            }
            None => {
                out.push_str(open);
                rest = &rest[at + open.len()..];
            }
        }
    }
    out + rest
}

pub fn export(source: &str, flags: &str, language: Language) -> String {
    let flags: String = FLAGS.iter().filter(|f| flags.contains(**f)).collect();
    match language {
        Language::Literal => {
            // A `/` outside a character class must be escaped in a literal.
            let mut out = String::new();
            let mut in_set = false;
            let mut chars = source.chars();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    out.push(c);
                    out.extend(chars.next());
                    continue;
                }
                if c == '[' {
                    in_set = true;
                } else if c == ']' {
                    in_set = false;
                }
                if c == '/' && !in_set {
                    out.push('\\');
                }
                out.push(c);
            }
            let body = if out.is_empty() { "(?:)" } else { &out };
            format!("/{body}/{flags}")
        }
        Language::Constructor => {
            let flags = if flags.is_empty() { String::new() } else { format!(", {}", quoted(&flags)) };
            format!("new RegExp({}{flags})", quoted(source))
        }
        Language::Python => {
            let body = rewrite(source, "(?<", |name| format!("(?P<{name}>"));
            let body = rewrite(&body, r"\k<", |name| format!("(?P={name})"));
            let names: Vec<&str> = [('i', "re.IGNORECASE"), ('m', "re.MULTILINE"), ('s', "re.DOTALL")]
                .iter()
                .filter(|(flag, _)| flags.contains(*flag))
                .map(|(_, name)| *name)
                .collect();
            let body = match (body.contains('"'), body.contains('\'')) {
                (false, _) => format!("r\"{body}\""),
                (true, false) => format!("r'{body}'"),
                (true, true) => quoted(&body),
            };
            let names = if names.is_empty() { String::new() } else { format!(", {}", names.join(" | ")) };
            format!("re.compile({body}{names})")
        }
    }
}

// ---------------------------------------------------------------------------
// The outline of a pattern
// ---------------------------------------------------------------------------

/// Every kind of row, and the English of its sentence (`regex-x-<kind>`). `unicode-not` is a negated
/// `unicode-property`.
pub const SENTENCES: [(&str, &str); 37] = [
    ("literal", "The text “{{text}}”"),
    ("any", "Any one character (a line break only with the s flag)"),
    ("digit", "A digit, 0 to 9"),
    ("not-digit", "Anything but a digit"),
    ("word", "A letter, digit or underscore"),
    ("not-word", "Anything but a letter, digit or underscore"),
    ("space", "A space, tab or line break"),
    ("not-space", "Anything but a space, tab or line break"),
    ("word-boundary", "The edge of a word"),
    ("not-word-boundary", "Not at the edge of a word"),
    ("start", "The start of the text (of each line with the m flag)"),
    ("end", "The end of the text (of each line with the m flag)"),
    ("tab", "A tab"),
    ("newline", "A line break"),
    ("return", "A carriage return"),
    ("escaped", "The character “{{text}}”"),
    ("unicode", "A character with the Unicode property {{name}}"),
    ("unicode-not", "A character without the Unicode property {{name}}"),
    ("char-code", "The character with code {{code}}"),
    ("backreference", "The same text that group {{ref}} matched"),
    ("set", "One character from: {{set}}"),
    ("not-set", "One character not in: {{set}}"),
    ("group", "Start of capture group {{index}}"),
    ("named-group", "Start of capture group {{index}}, named {{name}}"),
    ("non-capturing", "Start of a group that is not captured"),
    ("lookahead", "Only if what follows is:"),
    ("not-lookahead", "Only if what follows is not:"),
    ("lookbehind", "Only if what comes before is:"),
    ("not-lookbehind", "Only if what comes before is not:"),
    ("or", "Or, instead match what comes next"),
    ("zero-or-more", "Repeated any number of times, or not at all{{lazy}}"),
    ("one-or-more", "Repeated one or more times{{lazy}}"),
    ("optional", "Optional: once or not at all{{lazy}}"),
    ("exactly", "Repeated exactly {{n}} times"),
    ("at-least", "Repeated {{n}} or more times{{lazy}}"),
    ("between", "Repeated {{min}} to {{max}} times{{lazy}}"),
    // Not a row: what a lazy quantifier's sentence ends with (`regex-x-lazy`).
    ("lazy", ", as few as possible"),
];

#[derive(Debug, Default, PartialEq)]
pub struct Row {
    /// A name from [`SENTENCES`].
    pub kind: &'static str,
    /// The piece of the pattern, as written.
    pub token: String,
    pub depth: usize,
    /// The text of a literal, an escape or a set; the name of a group or a reference.
    pub arg: String,
    /// Repeat counts, as digits.
    pub min: String,
    pub max: String,
    /// A quantifier followed by `?`.
    pub lazy: bool,
    /// A group's number among the capturing groups.
    pub index: usize,
}

fn row(kind: &'static str, token: impl Into<String>, depth: usize) -> Row {
    Row { kind, token: token.into(), depth, ..Row::default() }
}

fn push_literal(rows: &mut Vec<Row>, literal: &str, depth: usize) {
    if !literal.is_empty() {
        rows.push(Row { arg: literal.to_owned(), ..row("literal", literal, depth) });
    }
}

/// `{n}`, `{n,}` or `{n,m}` at the start: its length and its row's kind and counts.
fn brace(chars: &[char]) -> Option<(usize, &'static str, String, String)> {
    let digits = |from: usize| chars.iter().skip(from).take_while(|c| c.is_ascii_digit()).collect::<String>();
    let min = digits(1);
    if min.is_empty() {
        return None;
    }
    let mut at = 1 + min.len();
    let (mut kind, mut max) = ("exactly", String::new());
    if chars.get(at) == Some(&',') {
        at += 1;
        max = digits(at);
        at += max.len();
        kind = if max.is_empty() { "at-least" } else { "between" };
    }
    (chars.get(at) == Some(&'}')).then_some((at + 1, kind, min, max))
}

/// One row for each piece of `source`, in order. The pattern is read, never run.
pub fn explain(source: &str) -> Vec<Row> {
    let chars: Vec<char> = source.chars().collect();
    let n = chars.len();
    let cut = |from: usize, to: usize| chars[from.min(n)..to.min(n)].iter().collect::<String>();
    let is = |at: usize, what: char| chars.get(at) == Some(&what);
    let hex =
        |from: usize, count: usize| from + count <= n && chars[from..from + count].iter().all(char::is_ascii_hexdigit);
    let mut rows = Vec::new();
    let (mut depth, mut groups, mut i) = (0, 0, 0);
    let mut literal = String::new();

    while i < n {
        let c = chars[i];
        let quantifier = match c {
            '*' => Some((1, "zero-or-more", String::new(), String::new())),
            '+' => Some((1, "one-or-more", String::new(), String::new())),
            '?' => Some((1, "optional", String::new(), String::new())),
            '{' => brace(&chars[i..]),
            _ => None,
        };
        if let Some((length, kind, min, max)) = quantifier {
            // It belongs to the character before it, not to the whole run.
            let last = literal.pop();
            push_literal(&mut rows, &literal, depth);
            literal.clear();
            if let Some(last) = last {
                push_literal(&mut rows, &last.to_string(), depth);
            }
            let lazy = is(i + length, '?');
            let end = i + length + usize::from(lazy);
            rows.push(Row { min, max, lazy, ..row(kind, cut(i, end), depth) });
            i = end;
            continue;
        }
        if !"\\[()|.^$".contains(c) {
            literal.push(c);
            i += 1;
            continue;
        }
        push_literal(&mut rows, &literal, depth);
        literal.clear();
        match c {
            '\\' => {
                let Some(&next) = chars.get(i + 1) else {
                    rows.push(Row { arg: "\\".to_owned(), ..row("escaped", "\\", depth) });
                    i += 1;
                    continue;
                };
                let simple = match next {
                    'd' => Some("digit"),
                    'D' => Some("not-digit"),
                    'w' => Some("word"),
                    'W' => Some("not-word"),
                    's' => Some("space"),
                    'S' => Some("not-space"),
                    'b' => Some("word-boundary"),
                    'B' => Some("not-word-boundary"),
                    't' => Some("tab"),
                    'n' => Some("newline"),
                    'r' => Some("return"),
                    _ => None,
                };
                // What runs to a closing character, or to the end.
                let until = |from: usize, close: char| {
                    let end = chars.iter().skip(from).position(|&c| c == close).map(|p| p + from);
                    (end.map_or(n, |e| e + 1), cut(from, end.unwrap_or(n)))
                };
                let (end, kind, arg) = if let Some(kind) = simple {
                    (i + 2, kind, String::new())
                } else if (next == 'p' || next == 'P') && is(i + 2, '{') {
                    let (end, arg) = until(i + 3, '}');
                    (end, if next == 'P' { "unicode-not" } else { "unicode" }, arg)
                } else if next == 'k' && is(i + 2, '<') {
                    let (end, arg) = until(i + 3, '>');
                    (end, "backreference", arg)
                } else if ('1'..='9').contains(&next) {
                    let mut end = i + 2;
                    while chars.get(end).is_some_and(char::is_ascii_digit) {
                        end += 1;
                    }
                    (end, "backreference", cut(i + 1, end))
                } else if next == 'x' && hex(i + 2, 2) {
                    (i + 4, "char-code", cut(i + 2, i + 4))
                } else if next == 'u' && hex(i + 2, 4) {
                    (i + 6, "char-code", cut(i + 2, i + 6))
                } else {
                    (i + 2, "escaped", next.to_string())
                };
                rows.push(Row { arg, ..row(kind, cut(i, end), depth) });
                i = end;
            }
            '[' => {
                let negated = is(i + 1, '^');
                let start = i + 1 + usize::from(negated);
                let mut end = start;
                while end < n && chars[end] != ']' {
                    end += if chars[end] == '\\' { 2 } else { 1 };
                }
                let stop = (end + 1).min(n);
                let kind = if negated { "not-set" } else { "set" };
                rows.push(Row { arg: cut(start, end), ..row(kind, cut(i, stop), depth) });
                i = stop;
            }
            '(' => {
                let opens = [
                    ("(?:", "non-capturing"),
                    ("(?=", "lookahead"),
                    ("(?!", "not-lookahead"),
                    ("(?<=", "lookbehind"),
                    ("(?<!", "not-lookbehind"),
                ];
                let head = cut(i, i + 4);
                let found = opens.iter().find(|(open, _)| head.starts_with(open));
                let named = (is(i + 1, '?') && is(i + 2, '<')).then(|| group_name(&chars[(i + 3).min(n)..])).flatten();
                let (kind, length, arg, index) = if let Some((open, kind)) = found {
                    (*kind, open.len(), String::new(), 0)
                } else if let Some((name, length)) = named {
                    groups += 1;
                    ("named-group", 3 + length, name, groups)
                } else {
                    groups += 1;
                    ("group", 1, String::new(), groups)
                };
                rows.push(Row { arg, index, ..row(kind, cut(i, i + length), depth) });
                depth += 1;
                i += length;
            }
            ')' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            _ => {
                let kind = match c {
                    '|' => "or",
                    '.' => "any",
                    '^' => "start",
                    _ => "end",
                };
                rows.push(row(kind, c.to_string(), depth));
                i += 1;
            }
        }
    }
    push_literal(&mut rows, &literal, depth);
    rows
}

// ---------------------------------------------------------------------------
// Colour vision
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Vision {
    Protanopia,
    Deuteranopia,
    Tritanopia,
    Achromatopsia,
}

pub const VISIONS: [Vision; 4] = [Vision::Protanopia, Vision::Deuteranopia, Vision::Tritanopia, Vision::Achromatopsia];

impl Vision {
    pub fn id(self) -> &'static str {
        match self {
            Vision::Protanopia => "protanopia",
            Vision::Deuteranopia => "deuteranopia",
            Vision::Tritanopia => "tritanopia",
            Vision::Achromatopsia => "achromatopsia",
        }
    }

    pub fn of(id: &str) -> Vision {
        VISIONS.into_iter().find(|v| v.id() == id).unwrap_or(Vision::Deuteranopia)
    }

    pub fn english(self) -> &'static str {
        match self {
            Vision::Protanopia => "Protanopia (no red cones)",
            Vision::Deuteranopia => "Deuteranopia (no green cones)",
            Vision::Tritanopia => "Tritanopia (no blue cones)",
            Vision::Achromatopsia => "Achromatopsia (no colour)",
        }
    }

    /// Machado, Oliveira and Fernandes (2009) at full severity, for linear RGB. None is plain luminance.
    fn matrix(self) -> Option<[f64; 9]> {
        match self {
            Vision::Protanopia => {
                Some([0.152286, 1.052583, -0.204868, 0.114503, 0.786281, 0.099216, -0.003882, -0.048116, 1.051998])
            }
            Vision::Deuteranopia => {
                Some([0.367322, 0.860646, -0.227968, 0.280085, 0.672501, 0.047413, -0.01182, 0.04294, 0.968881])
            }
            Vision::Tritanopia => {
                Some([1.255528, -0.076749, -0.178779, -0.078411, 0.930809, 0.147602, 0.004733, 0.691367, 0.3039])
            }
            Vision::Achromatopsia => None,
        }
    }
}

fn to_linear(c: f64) -> f64 {
    let s = c / 255.0;
    if s <= 0.040_45 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
}

fn from_linear(c: f64) -> u8 {
    let v = if c <= 0.003_130_8 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn seen(linear: [f64; 3], matrix: Option<[f64; 9]>) -> [u8; 3] {
    let [r, g, b] = linear;
    match matrix {
        Some(m) => [0, 3, 6].map(|at| from_linear(m[at] * r + m[at + 1] * g + m[at + 2] * b)),
        None => [from_linear(0.2126 * r + 0.7152 * g + 0.0722 * b); 3],
    }
}

pub fn simulate(c: Rgb, vision: Vision) -> Rgb {
    let [r, g, b] = seen([c.r, c.g, c.b].map(to_linear), vision.matrix()).map(f64::from);
    Rgb { r, g, b }
}

/// Every pixel of RGBA data in place; alpha is left alone. A table keeps big pictures fast.
pub fn simulate_pixels(data: &mut [u8], vision: Vision) {
    let table: [f64; 256] = std::array::from_fn(|i| to_linear(i as f64));
    let matrix = vision.matrix();
    for pixel in data.as_chunks_mut::<4>().0 {
        let linear = [pixel[0], pixel[1], pixel[2]].map(|c| table[usize::from(c)]);
        pixel[..3].copy_from_slice(&seen(linear, matrix));
    }
}

/// The most colours of the reader's that are shown.
pub const MOST_COLOURS: usize = 12;

/// The reader's colours, each as typed and as seen. `not_colour` is the sentence with `%{text}` in it.
pub fn swatches(colours: &str, vision: Vision, not_colour: &str) -> String {
    colours
        .split(|c| js_space(c) || c == ',' || c == ';')
        .filter(|c| !c.is_empty())
        .take(MOST_COLOURS)
        .map(|text| match parse_color(text) {
            Some(rgb) => {
                let (was, is) = (to_hex(rgb), to_hex(simulate(rgb, vision)));
                format!(
                    r#"<li class="cb-swatch"><span class="cb-chip" style="background-color:{was}" aria-hidden="true"></span><span class="cb-chip" style="background-color:{is}" aria-hidden="true"></span><span class="cb-code" dir="ltr">{was} → {is}</span></li>"#
                )
            }
            None => format!(
                r#"<li class="cb-swatch cb-unread"><span>{}</span></li>"#,
                esc(&not_colour.replace("%{text}", text))
            ),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(source: &str) -> Vec<(&'static str, String, usize)> {
        explain(source).into_iter().map(|r| (r.kind, r.token, r.depth)).collect()
    }

    fn names(source: &str) -> Vec<&'static str> {
        explain(source).into_iter().map(|r| r.kind).collect()
    }

    fn letter(c: char) -> bool {
        c.is_alphabetic()
    }

    fn suggested(input: &str) -> Option<String> {
        suggest(input, &letter)
    }

    #[test]
    fn reads_a_dated_pattern_piece_by_piece() {
        let want = [
            ("start", "^", 0),
            ("named-group", "(?<year>", 0),
            ("digit", r"\d", 1),
            ("exactly", "{4}", 1),
            ("literal", "-", 0),
            ("digit", r"\d", 0),
            ("one-or-more", "+", 0),
            ("end", "$", 0),
        ];
        assert_eq!(kinds(r"^(?<year>\d{4})-\d+$"), want.map(|(k, t, d)| (k, t.to_owned(), d)));
        let rows = explain(r"^(?<year>\d{4})-\d+$");
        assert_eq!((rows[1].arg.as_str(), rows[1].index, rows[3].min.as_str()), ("year", 1, "4"));
    }

    #[test]
    fn quantifies_only_the_last_character_of_a_run() {
        let found: Vec<_> = kinds("abc+").into_iter().map(|(k, t, _)| (k, t)).collect();
        assert_eq!(found, [("literal", "ab".into()), ("literal", "c".into()), ("one-or-more", "+".to_owned())]);
    }

    #[test]
    fn reads_sets_lazy_quantifiers_ranges_and_lookarounds() {
        let want = [
            "not-set",
            "between",
            "lookahead",
            "literal",
            "non-capturing",
            "literal",
            "or",
            "word-boundary",
            "literal",
            "word-boundary",
        ];
        assert_eq!(names(r"[^a-z]{2,5}?(?=x)(?:y)|\bz\b"), want);
        let rows = explain("[^a-z]{2,5}?");
        assert_eq!((rows[1].min.as_str(), rows[1].max.as_str(), rows[1].lazy), ("2", "5", true));
        assert_eq!(rows[0].arg, "a-z");
    }

    #[test]
    fn a_lone_brace_is_text_and_a_broken_pattern_is_survived() {
        assert_eq!(names("a{b"), ["literal"]);
        for source in ["[abc", r"(\", r"[\", r"\p{", r"\k<", "(?<", r"\x4", "{", "a{2,"] {
            explain(source);
        }
        assert_eq!(
            names(r"\p{L}\P{Lu}\x41\u0041\12\k<a>\."),
            ["unicode", "unicode-not", "char-code", "char-code", "backreference", "backreference", "escaped"]
        );
    }

    #[test]
    fn every_kind_of_row_has_a_sentence() {
        for row in
            explain(r"a.\d\D\w\W\s\S\b\B^$\t\n\r\.[a][^a](b)(?<c>d)(?:e)(?=f)(?!g)(?<=h)(?<!i)|j*k+l?m{1}n{1,}o{1,2}")
        {
            assert!(SENTENCES.iter().any(|(kind, _)| *kind == row.kind), "{}", row.kind);
        }
    }

    #[test]
    fn unwraps_a_literal_and_merges_flags() {
        assert_eq!(compile_parts("/ab+c/i", "g"), ("ab+c", "gid".to_owned()));
        assert_eq!(compile_parts("a/b", "gi"), ("a/b", "gid".to_owned()));
        assert_eq!(compile_parts("//", ""), ("", "d".to_owned()));
        assert_eq!(compile_parts("/a/G", ""), ("/a/G", "d".to_owned()));
        assert_eq!(compile_parts("/a/gg", "g"), ("a", "gd".to_owned()));
    }

    #[test]
    fn names_the_capturing_groups_only() {
        let named = |n: &str| Some(n.to_owned());
        assert_eq!(group_names(r"(?<year>\d{4})-(\d{2})"), [named("year"), None]);
        assert_eq!(group_names(r"(?:x)\((?<n>[(]?\d)(?<=a)(?<!b)(?=c)"), [named("n")]);
        assert_eq!(group_names("a(b)?"), [None]);
    }

    #[test]
    fn advances_past_empty_matches_over_whole_characters() {
        let text: Vec<u16> = "😀😀".encode_utf16().collect();
        assert_eq!(next_index(&text, 0, true), 2);
        assert_eq!(next_index(&text, 0, false), 1);
        assert_eq!(next_index(&text, 4, true), 5);
    }

    #[test]
    fn alternates_plain_and_matched_runs() {
        let text: Vec<u16> = "a1b22c".encode_utf16().collect();
        let found = segments(&text, &[(1, 2), (3, 5)]);
        let want = [("a", None), ("1", Some(0)), ("b", None), ("22", Some(1)), ("c", None)];
        assert_eq!(found, want.map(|(text, at)| Segment { text: text.to_owned(), at }));
        assert!(lit("<a>", &[(0, 1), (2, 2)]).starts_with(r#"<mark data-turn="a">&lt;</mark>a&gt;"#));
    }

    #[test]
    fn marks_the_example_where_it_matches() {
        for (start, end) in EXAMPLE_SPANS {
            assert!(EXAMPLE_TEXT[start..end].starts_with("2026-1"), "{start}..{end}");
        }
    }

    #[test]
    fn inserts_at_the_cursor_and_replaces_a_selection() {
        assert_eq!(insert_at("ab", 1, 1, r"\d", 0), (r"a\db".to_owned(), 3));
        assert_eq!(insert_at("abc", 1, 2, "()", 1), ("a()c".to_owned(), 2));
        assert_eq!(insert_at("x", 99, 99, "+", 0), ("x+".to_owned(), 2));
        for block in BLOCKS {
            assert!(block.back <= block.snippet.len());
        }
    }

    #[test]
    fn generalises_examples() {
        assert_eq!(suggested("555-1234").as_deref(), Some(r"^\d{3}-\d{4}$"));
        assert_eq!(suggested("ab-12\r\nabcd-345").as_deref(), Some(r"^[a-z]{2,4}-\d{2,3}$"));
        for input in ["a-1\nb_2", "abc\nabc def", "  \n "] {
            assert_eq!(suggested(input), None, "{input}");
        }
        let pattern = suggested("é.x").unwrap_or_default();
        assert_eq!(pattern, r"^\p{L}\.[a-z]$");
        assert_eq!(suggested_flags(&pattern), "gmu");
    }

    #[test]
    fn writes_code_for_other_languages() {
        assert_eq!(export("a/b[/]", "ig", Language::Literal), r"/a\/b[/]/gi");
        assert_eq!(export("", "", Language::Literal), "/(?:)/");
        assert_eq!(export("\\d+\"", "gi", Language::Constructor), r#"new RegExp("\\d+\"", "gi")"#);
        assert_eq!(export("x", "", Language::Constructor), r#"new RegExp("x")"#);
        assert_eq!(
            export(r"(?<y>\d+)\k<y>", "gim", Language::Python),
            r#"re.compile(r"(?P<y>\d+)(?P=y)", re.IGNORECASE | re.MULTILINE)"#
        );
        assert_eq!(export(r#"say "hi""#, "", Language::Python), r#"re.compile(r'say "hi"')"#);
        assert_eq!(export("(?<=a)", "", Language::Python), r#"re.compile(r"(?<=a)")"#);
    }

    #[test]
    fn leaves_white_and_greys_alone() {
        let rgb = |r: u8, g: u8, b: u8| Rgb { r: r.into(), g: g.into(), b: b.into() };
        for vision in VISIONS {
            assert_eq!(simulate(rgb(255, 255, 255), vision), rgb(255, 255, 255));
            let grey = simulate(rgb(128, 128, 128), vision);
            assert!([grey.r, grey.g, grey.b].iter().all(|c| (c - 128.0).abs() <= 1.0));
        }
        assert!(simulate(rgb(255, 0, 0), Vision::Protanopia).r < 120.0);
        let a = simulate(rgb(200, 60, 40), Vision::Deuteranopia);
        let b = simulate(rgb(60, 160, 40), Vision::Deuteranopia);
        assert!((a.r - b.r).abs() < 110.0);
        assert_eq!(simulate(rgb(255, 0, 0), Vision::Achromatopsia), rgb(127, 127, 127));
    }

    #[test]
    fn transforms_pixels_as_it_does_one_colour() {
        let mut data = [255, 0, 0, 200, 10, 200, 90, 255];
        simulate_pixels(&mut data, Vision::Tritanopia);
        let one = |r: f64, g: f64, b: f64| simulate(Rgb { r, g, b }, Vision::Tritanopia);
        let (a, b) = (one(255.0, 0.0, 0.0), one(10.0, 200.0, 90.0));
        let want = [a.r, a.g, a.b, 200.0, b.r, b.g, b.b, 255.0];
        assert_eq!(data.map(f64::from), want);
    }

    #[test]
    fn shows_twelve_colours_and_says_what_is_none() {
        let html = swatches("red; #000,#fff", Vision::Achromatopsia, "“%{text}” is not a colour");
        assert!(html.contains("“red” is not a colour"));
        assert!(html.contains("#000000 → #000000"));
        assert_eq!(swatches(&"#000 ".repeat(40), Vision::Tritanopia, "").matches("<li").count(), MOST_COLOURS);
        assert_eq!(swatches(" , ", Vision::Tritanopia, ""), "");
    }
}
