//! YAML, JSON and TOML into one another (`lib/toolbox/data-convert.ts`), keys in the order written. YAML is read by
//! `saphyr-parser` and TOML by `toml`; YAML and TOML are written here, as the `yaml` and `smol-toml` packages wrote them.

use std::collections::HashMap;

use saphyr_parser::{Event, Parser, ScalarStyle};

use super::json::{self, Members, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Json,
    Yaml,
    Toml,
}

impl Format {
    pub fn of(id: &str) -> Self {
        match id {
            "yaml" => Self::Yaml,
            "toml" => Self::Toml,
            _ => Self::Json,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Json => "JSON",
            Self::Yaml => "YAML",
            Self::Toml => "TOML",
        }
    }
}

#[derive(Debug)]
pub enum Unreadable {
    Json(json::Error),
    /// The reader's own first line.
    Said(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Unwritable {
    TomlRoot,
    Unsupported,
}

/// What `text` holds. Nothing typed is null.
pub fn read(text: &str, format: Format) -> Result<Value, Unreadable> {
    if text.trim().is_empty() {
        return Ok(Value::Null);
    }
    match format {
        Format::Json => json::parse(text).map_err(Unreadable::Json),
        Format::Yaml => yaml(text).map_err(Unreadable::Said),
        Format::Toml => toml_read(text).map_err(Unreadable::Said),
    }
}

pub fn write(value: &Value, format: Format) -> Result<String, Unwritable> {
    match format {
        Format::Json => Ok(json::stringify(value, "  ")),
        Format::Yaml => Ok(yaml_write(value)),
        Format::Toml => match value {
            Value::Obj(members) => {
                let mut out = toml_table("", members)?;
                if !out.ends_with('\n') {
                    out.push('\n');
                }
                Ok(out)
            }
            _ => Err(Unwritable::TomlRoot),
        },
    }
}

/// What a plain scalar stands for in YAML 1.2's core schema.
fn resolve(text: &str) -> Value {
    match text {
        "" | "~" | "null" | "Null" | "NULL" => return Value::Null,
        "true" | "True" | "TRUE" => return Value::Bool(true),
        "false" | "False" | "FALSE" => return Value::Bool(false),
        ".nan" | ".NaN" | ".NAN" => return Value::Num("NaN".to_owned()),
        ".inf" | ".Inf" | ".INF" | "+.inf" | "+.Inf" | "+.INF" => return Value::Num("Infinity".to_owned()),
        "-.inf" | "-.Inf" | "-.INF" => return Value::Num("-Infinity".to_owned()),
        _ => {}
    }
    for (prefix, radix) in [("0x", 16), ("0o", 8)] {
        if let Some(rest) = text.strip_prefix(prefix)
            && rest.bytes().all(|b| b.is_ascii_alphanumeric())
            && let Ok(n) = u64::from_str_radix(rest, radix)
        {
            return Value::Num(n.to_string());
        }
    }
    let body = text.strip_prefix(['-', '+']).unwrap_or(text);
    let (mantissa, power) = match body.split_once(['e', 'E']) {
        Some((m, p)) => (m, Some(p.strip_prefix(['-', '+']).unwrap_or(p))),
        None => (body, None),
    };
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let number = digits(whole)
        && digits(fraction)
        && !(whole.is_empty() && fraction.is_empty())
        && power.is_none_or(|p| !p.is_empty() && digits(p));
    match text.parse::<f64>() {
        Ok(n) if number => {
            let long = power.is_none() && !mantissa.contains('.') && n.abs() > 9_007_199_254_740_991.0;
            Value::Num(if long { text.trim_start_matches('+').to_owned() } else { json::js_number(n) })
        }
        _ => Value::Str(text.to_owned()),
    }
}

enum Open {
    Seq(Vec<Value>, usize),
    Map(Members, Option<String>, usize),
}

/// How many values aliases may copy in all, so that a few lines cannot fill the memory.
const MAX_ALIASED: usize = 100_000;

fn size(value: &Value) -> usize {
    1 + match value {
        Value::Arr(items) => items.iter().map(size).sum(),
        Value::Obj(members) => members.iter().map(|(_, v)| size(v)).sum(),
        _ => 0,
    }
}

fn yaml(text: &str) -> Result<Value, String> {
    let mut stack: Vec<Open> = Vec::new();
    let mut anchors: HashMap<usize, Value> = HashMap::new();
    let (mut documents, mut aliased) = (0, 0);
    let mut root = Value::Null;
    for event in Parser::new_from_str(text) {
        let (event, span) =
            event.map_err(|e| format!("{} (line {}, column {})", e.info(), e.marker().line(), e.marker().col() + 1))?;
        let fail = |what: &str| format!("{what} (line {}, column {})", span.start.line(), span.start.col() + 1);
        let (value, anchor) = match event {
            Event::DocumentStart(_) => {
                documents += 1;
                if documents > 1 {
                    return Err(fail("Only one document can be converted"));
                }
                continue;
            }
            Event::SequenceStart(..) | Event::MappingStart(..) if stack.len() >= json::MAX_DEPTH => {
                return Err(fail("The document nests too deeply"));
            }
            Event::SequenceStart(anchor, _) => {
                stack.push(Open::Seq(Vec::new(), anchor));
                continue;
            }
            Event::MappingStart(anchor, _) => {
                stack.push(Open::Map(Members::default(), None, anchor));
                continue;
            }
            Event::SequenceEnd | Event::MappingEnd => match stack.pop() {
                Some(Open::Seq(items, anchor)) => (Value::Arr(items), anchor),
                Some(Open::Map(members, _, anchor)) => (members.done(), anchor),
                None => continue,
            },
            Event::Scalar(written, style, anchor, tag) => {
                let text_tag = tag.as_ref().is_some_and(|t| t.is_yaml_core_schema() && t.suffix == "str");
                let value = if style == ScalarStyle::Plain && !text_tag {
                    resolve(&written)
                } else {
                    Value::Str(written.into_owned())
                };
                (value, anchor)
            }
            Event::Alias(id) => {
                let value = anchors.get(&id).cloned().ok_or_else(|| fail("An alias refers to itself"))?;
                aliased += size(&value);
                if aliased > MAX_ALIASED {
                    return Err(fail("Too many aliases"));
                }
                (value, 0)
            }
            _ => continue,
        };
        if anchor > 0 {
            aliased += size(&value);
            if aliased > MAX_ALIASED * 10 {
                return Err(fail("Too many aliases"));
            }
            anchors.insert(anchor, value.clone());
        }
        match stack.last_mut() {
            Some(Open::Seq(items, _)) => items.push(value),
            Some(Open::Map(members, key, _)) => match key.take() {
                Some(key) => {
                    if !members.insert(key, value) {
                        return Err(fail("Map keys must be unique"));
                    }
                }
                None => {
                    *key = Some(match value {
                        Value::Str(s) | Value::Num(s) => s,
                        Value::Null => String::new(),
                        other => json::stringify(&other, ""),
                    });
                }
            },
            None => root = value,
        }
    }
    Ok(root)
}

/// Whether text can stand unquoted and be read back as the same text.
fn plain(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else { return false };
    let spaced = chars.next().is_none_or(|c| c == ' ');
    !(s.starts_with(' ')
        || s.ends_with([' ', ':'])
        || s.chars().any(char::is_control)
        || "[]{},#&*!|>'\"%@`".contains(first)
        || ("-?:".contains(first) && spaced)
        || s.starts_with("---")
        || s.starts_with("...")
        || s.contains(": ")
        || s.contains(" #"))
        && matches!(resolve(s), Value::Str(_))
}

fn yaml_string(s: &str) -> String {
    if plain(s) {
        return s.to_owned();
    }
    if s.contains('"') && !s.contains('\'') && !s.chars().any(char::is_control) {
        return format!("'{s}'");
    }
    let mut out = String::new();
    json::quote(s, &mut out);
    out
}

/// A value on the lines after its key or dash, or on the same line.
fn yaml_value(value: &Value, depth: usize, out: &mut String) {
    let pad = "  ".repeat(depth);
    match value {
        Value::Obj(members) if !members.is_empty() => {
            for (i, (key, item)) in members.iter().enumerate() {
                if i > 0 {
                    out.push_str(&pad);
                }
                out.push_str(&yaml_string(key));
                out.push(':');
                match item {
                    Value::Obj(m) if !m.is_empty() => {
                        out.push('\n');
                        out.push_str(&pad);
                        out.push_str("  ");
                        yaml_value(item, depth + 1, out);
                    }
                    Value::Arr(a) if !a.is_empty() => {
                        out.push('\n');
                        out.push_str(&pad);
                        out.push_str("  ");
                        yaml_value(item, depth + 1, out);
                    }
                    _ => {
                        out.push(' ');
                        yaml_value(item, depth + 1, out);
                    }
                }
            }
        }
        Value::Arr(items) if !items.is_empty() => {
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(&pad);
                }
                out.push_str("- ");
                yaml_value(item, depth + 1, out);
            }
        }
        _ => {
            match value {
                Value::Null => out.push_str("null"),
                Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
                Value::Num(n) => out.push_str(match n.as_str() {
                    "NaN" => ".nan",
                    "Infinity" => ".inf",
                    "-Infinity" => "-.inf",
                    n => n,
                }),
                Value::Date(d) => out.push_str(d),
                Value::Str(s) if block(s) => {
                    let body = s.trim_end_matches('\n');
                    let ends = s.len() - body.len();
                    out.push_str(match ends {
                        0 => "|-",
                        1 => "|",
                        _ => "|+",
                    });
                    out.push('\n');
                    let indent = "  ".repeat(depth.max(1));
                    for line in body.split('\n').chain(std::iter::repeat_n("", ends.saturating_sub(1))) {
                        if !line.is_empty() {
                            out.push_str(&indent);
                            out.push_str(line);
                        }
                        out.push('\n');
                    }
                    return;
                }
                Value::Str(s) => out.push_str(&yaml_string(s)),
                Value::Arr(_) => out.push_str("[]"),
                Value::Obj(_) => out.push_str("{}"),
            }
            out.push('\n');
        }
    }
}

/// Whether text of several lines can be written as a literal block.
fn block(s: &str) -> bool {
    s.contains('\n')
        && !s.starts_with([' ', '\n', '\t'])
        && s.chars().all(|c| c == '\n' || !c.is_control())
        && !s.split('\n').any(|line| line.ends_with(' '))
}

fn yaml_write(value: &Value) -> String {
    let mut out = String::new();
    yaml_value(value, 0, &mut out);
    out
}

fn from_toml(value: &toml::Value) -> Value {
    match value {
        toml::Value::String(s) => Value::Str(s.clone()),
        toml::Value::Integer(n) => Value::Num(n.to_string()),
        toml::Value::Float(n) => Value::Num(json::js_number(*n)),
        toml::Value::Boolean(b) => Value::Bool(*b),
        toml::Value::Datetime(d) => Value::Date(d.to_string()),
        toml::Value::Array(items) => Value::Arr(items.iter().map(from_toml).collect()),
        toml::Value::Table(table) => Value::Obj(table.iter().map(|(k, v)| (k.clone(), from_toml(v))).collect()),
    }
}

fn toml_read(text: &str) -> Result<Value, String> {
    match text.parse::<toml::Table>() {
        Ok(table) => Ok(from_toml(&toml::Value::Table(table))),
        Err(e) => {
            let at = e.span().map_or(0, |span| span.start).min(text.len());
            let before = String::from_utf8_lossy(&text.as_bytes()[..at]);
            let line = before.matches('\n').count() + 1;
            let column = before.rsplit('\n').next().unwrap_or_default().chars().count() + 1;
            let said = e.message().lines().next().unwrap_or_default();
            Err(format!("{said} (line {line}, column {column})"))
        }
    }
}

fn toml_string(s: &str, out: &mut String) {
    let mut quoted = String::new();
    json::quote(s, &mut quoted);
    out.push_str(&quoted.replace('\u{7f}', "\\u007f"));
}

fn toml_key(key: &str) -> String {
    if !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return key.to_owned();
    }
    let mut out = String::new();
    toml_string(key, &mut out);
    out
}

/// A value written on its line.
fn toml_inline(value: &Value, out: &mut String) -> Result<(), Unwritable> {
    match value {
        Value::Null => return Err(Unwritable::Unsupported),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Num(n) => out.push_str(match n.as_str() {
            "NaN" => "nan",
            "Infinity" => "inf",
            "-Infinity" => "-inf",
            n => n,
        }),
        Value::Str(s) => toml_string(s, out),
        Value::Date(d) => out.push_str(d),
        Value::Arr(items) if items.is_empty() => out.push_str("[]"),
        Value::Arr(items) => {
            out.push_str("[ ");
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                toml_inline(item, out)?;
            }
            out.push_str(" ]");
        }
        Value::Obj(members) if members.is_empty() => out.push_str("{}"),
        Value::Obj(members) => {
            out.push_str("{ ");
            for (i, (key, item)) in members.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                out.push_str(&toml_key(key));
                out.push_str(" = ");
                toml_inline(item, out)?;
            }
            out.push_str(" }");
        }
    }
    Ok(())
}

/// The table at `path`: its plain keys, then the tables under it. A null is left out.
fn toml_table(path: &str, members: &[(String, Value)]) -> Result<String, Unwritable> {
    let (mut keys, mut tables) = (String::new(), String::new());
    let under = |key: &str| if path.is_empty() { key.to_owned() } else { format!("{path}.{key}") };
    let add = |tables: &mut String, part: &str| {
        if !tables.is_empty() {
            tables.push('\n');
        }
        tables.push_str(part);
    };
    for (name, value) in members {
        let key = toml_key(name);
        match value {
            Value::Null => {}
            Value::Arr(items) if !items.is_empty() && items.iter().all(|v| matches!(v, Value::Obj(_))) => {
                let at = under(&key);
                let mut part = String::new();
                for item in items {
                    let Value::Obj(inner) = item else { continue };
                    if !part.is_empty() {
                        part.push('\n');
                    }
                    let (mine, below) = toml_parts(&at, inner)?;
                    part.push_str(&format!("[[{at}]]\n{}", joined(&mine, &below)));
                }
                add(&mut tables, &part);
            }
            Value::Obj(inner) => {
                let at = under(&key);
                let (mine, below) = toml_parts(&at, inner)?;
                let head = match (mine.is_empty(), below.is_empty()) {
                    (false, _) => format!("[{at}]\n{mine}"),
                    (true, true) => format!("[{at}]"),
                    (true, false) => String::new(),
                };
                add(&mut tables, &joined(&head, &below));
            }
            other => {
                keys.push_str(&key);
                keys.push_str(" = ");
                toml_inline(other, &mut keys)?;
                keys.push('\n');
            }
        }
    }
    Ok(joined(&keys, &tables))
}

fn joined(a: &str, b: &str) -> String {
    match (a.is_empty(), b.is_empty()) {
        (false, false) => format!("{a}\n{b}"),
        (false, true) => a.to_owned(),
        _ => b.to_owned(),
    }
}

/// The plain keys of a table at `path`, and the tables under it, apart.
fn toml_parts(path: &str, members: &[(String, Value)]) -> Result<(String, String), Unwritable> {
    let is_table = |v: &Value| match v {
        Value::Obj(_) => true,
        Value::Arr(items) => !items.is_empty() && items.iter().all(|v| matches!(v, Value::Obj(_))),
        _ => false,
    };
    let (below, plain): (Vec<_>, Vec<_>) = members.iter().cloned().partition(|(_, v)| is_table(v));
    Ok((toml_table(path, &plain)?, toml_table(path, &below)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value() -> Value {
        json::parse(r#"{"name":"x","list":[1,2],"nested":{"ok":true}}"#).unwrap()
    }

    #[test]
    fn round_trips_through_each_format() {
        for format in [Format::Json, Format::Yaml, Format::Toml] {
            let text = write(&value(), format).unwrap();
            assert_eq!(read(&text, format).unwrap(), value(), "{}", format.name());
        }
    }

    #[test]
    fn writes_as_the_packages_did() {
        assert_eq!(write(&value(), Format::Yaml).unwrap(), "name: x\nlist:\n  - 1\n  - 2\nnested:\n  ok: true\n");
        assert_eq!(write(&value(), Format::Toml).unwrap(), "name = \"x\"\nlist = [ 1, 2 ]\n\n[nested]\nok = true\n");
        let tables = json::parse(r#"{"a":[{"b":1,"c":{"d":2}},{"b":3}]}"#).unwrap();
        let toml = write(&tables, Format::Toml).unwrap();
        assert_eq!(read(&toml, Format::Toml).unwrap(), tables, "{toml}");
        assert!(toml.starts_with("[[a]]\nb = 1\n\n[a.c]\nd = 2\n\n[[a]]\nb = 3\n"), "{toml}");
    }

    #[test]
    fn keeps_key_order_and_text_that_looks_like_something_else() {
        let odd = json::parse(
            r##"{"z":"true","a":"12","m":"a: b","n":"","o":"line\nnext","p":"- x","q":[[],{}],"r":[{"b":1,"a":"#"}],"s":"two\n\n","t":" x ","u":"say \"hi\""}"##,
        )
        .unwrap();
        let yaml = write(&odd, Format::Yaml).unwrap();
        assert_eq!(read(&yaml, Format::Yaml).unwrap(), odd, "{yaml}");
        let Value::Obj(members) = read("z = 1\na = 2\n[y]\nk = 1979-05-27\n", Format::Toml).unwrap() else { panic!() };
        assert_eq!(members.iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), ["z", "a", "y"]);
    }

    #[test]
    fn reports_errors_and_the_toml_root_rule() {
        assert!(read("{ bad", Format::Json).is_err());
        assert!(read("a: [1", Format::Yaml).is_err());
        assert!(read("a: 1\na: 2", Format::Yaml).is_err());
        assert!(read("--- 1\n--- 2", Format::Yaml).is_err());
        assert!(read("a =", Format::Toml).is_err());
        assert_eq!(write(&json::parse("[1,2]").unwrap(), Format::Toml), Err(Unwritable::TomlRoot));
        assert_eq!(write(&json::parse(r#"{"a":[null]}"#).unwrap(), Format::Toml), Err(Unwritable::Unsupported));
        assert_eq!(read("   ", Format::Json).unwrap(), Value::Null);
    }

    #[test]
    fn follows_aliases_but_not_bombs() {
        let read_yaml = |text: &str| read(text, Format::Yaml);
        assert_eq!(write(&read_yaml("a: &x [1]\nb: *x").unwrap(), Format::Json).unwrap().matches('1').count(), 2);
        let mut bomb = String::from("a0: &a0 [x,x,x,x,x,x,x,x,x]\n");
        for i in 1..9 {
            let refs = vec![format!("*a{}", i - 1); 9].join(",");
            bomb += &format!("a{i}: &a{i} [{refs}]\n");
        }
        assert!(read_yaml(&bomb).is_err());
    }
}
