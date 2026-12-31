//! JSON of any shape, in the order it was written: what an import reads, what a character keeps that this program does
//! not know, and how both are written again. `kit::json` reads only what a type asks for, so this asks piece by piece.

use std::fmt;

use kit::json::{self, Raw};
use serde::de::{MapAccess, Visitor};
use serde::ser::{SerializeMap, SerializeSeq};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An object's names and values.
pub type Obj = Vec<(String, Value)>;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Value {
    #[default]
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Value>),
    Obj(Obj),
}

struct Entries(Vec<(String, Raw)>);

impl<'de> Deserialize<'de> for Entries {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All;
        impl<'de> Visitor<'de> for All {
            type Value = Entries;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Entries, M::Error> {
                let mut all = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    all.push(entry);
                }
                Ok(Entries(all))
            }
        }
        from.deserialize_map(All)
    }
}

fn of_raw(text: &str, depth: u32) -> Option<Value> {
    if depth > 64 {
        return None;
    }
    let text = text.trim_matches([' ', '\n', '\r', '\t']);
    Some(match text.as_bytes().first()? {
        b'{' => {
            let mut out: Obj = Vec::new();
            for (name, raw) in json::read::<Entries>(text)?.0 {
                let value = of_raw(&raw.0, depth + 1)?;
                // A name twice: the last value, in the first place (`JSON.parse`).
                match out.iter_mut().find(|(had, _)| *had == name) {
                    Some(had) => had.1 = value,
                    None => out.push((name, value)),
                }
            }
            Value::Obj(out)
        }
        b'[' => {
            let all = json::read::<Vec<Raw>>(text)?;
            Value::Arr(all.iter().map(|raw| of_raw(&raw.0, depth + 1)).collect::<Option<_>>()?)
        }
        b'"' => Value::Str(json::read(text)?),
        b't' if text == "true" => Value::Bool(true),
        b'f' if text == "false" => Value::Bool(false),
        b'n' if text == "null" => Value::Null,
        _ => Value::Num(json::read(text)?),
    })
}

static NULL: Value = Value::Null;

impl Value {
    pub fn parse(text: &str) -> Option<Self> {
        of_raw(&json::read::<Raw>(text)?.0, 0)
    }

    pub fn text(&self) -> String {
        json::write(self).unwrap_or_default()
    }

    /// The value under a name; `Null` where there is none, or this is no object.
    pub fn get(&self, name: &str) -> &Value {
        match self {
            Value::Obj(all) => all.iter().find(|(had, _)| had == name).map_or(&NULL, |(_, v)| v),
            _ => &NULL,
        }
    }

    /// Whether the object has the name at all.
    pub fn has(&self, name: &str) -> bool {
        matches!(self, Value::Obj(all) if all.iter().any(|(had, _)| had == name))
    }

    pub fn is_obj(&self) -> bool {
        matches!(self, Value::Obj(_))
    }

    pub fn str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            _ => None,
        }
    }

    pub fn bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// The items of a list; none of anything else.
    pub fn arr(&self) -> &[Value] {
        match self {
            Value::Arr(all) => all,
            _ => &[],
        }
    }

    pub fn entries(&self) -> &[(String, Value)] {
        match self {
            Value::Obj(all) => all,
            _ => &[],
        }
    }

    /// `JSON.stringify(value, null, 2)`.
    pub fn pretty(&self) -> String {
        let mut out = String::new();
        self.indented(&mut out, 0);
        out
    }

    fn indented(&self, out: &mut String, depth: usize) {
        let newline = |out: &mut String, depth: usize| {
            out.push('\n');
            out.extend(std::iter::repeat_n("  ", depth));
        };
        match self {
            Value::Arr(all) if !all.is_empty() => {
                out.push('[');
                for (i, value) in all.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    newline(out, depth + 1);
                    value.indented(out, depth + 1);
                }
                newline(out, depth);
                out.push(']');
            }
            Value::Obj(all) if !all.is_empty() => {
                out.push('{');
                for (i, (name, value)) in all.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    newline(out, depth + 1);
                    out.push_str(&Value::Str(name.clone()).text());
                    out.push_str(": ");
                    value.indented(out, depth + 1);
                }
                newline(out, depth);
                out.push('}');
            }
            _ => out.push_str(&self.text()),
        }
    }
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Value::Null => to.serialize_unit(),
            Value::Bool(b) => to.serialize_bool(*b),
            // `-0` is written `0`, as script writes it.
            Value::Num(n) => to.serialize_f64(if *n == 0.0 { 0.0 } else { *n }),
            Value::Str(s) => to.serialize_str(s),
            Value::Arr(all) => {
                let mut list = to.serialize_seq(Some(all.len()))?;
                for value in all {
                    list.serialize_element(value)?;
                }
                list.end()
            }
            Value::Obj(all) => {
                let mut map = to.serialize_map(Some(all.len()))?;
                for (name, value) in all {
                    map.serialize_entry(name, value)?;
                }
                map.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let raw = Raw::deserialize(from)?;
        of_raw(&raw.0, 0).ok_or_else(|| serde::de::Error::custom("not JSON"))
    }
}

impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Value::Str(s.to_owned())
    }
}
impl From<String> for Value {
    fn from(s: String) -> Self {
        Value::Str(s)
    }
}
impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Value::Bool(b)
    }
}
impl From<f64> for Value {
    fn from(n: f64) -> Self {
        Value::Num(n)
    }
}
impl From<i32> for Value {
    fn from(n: i32) -> Self {
        Value::Num(n.into())
    }
}
impl<T: Into<Value>> From<Vec<T>> for Value {
    fn from(all: Vec<T>) -> Self {
        Value::Arr(all.into_iter().map(Into::into).collect())
    }
}
impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(one: Option<T>) -> Self {
        one.map_or(Value::Null, Into::into)
    }
}

/// An object, written as one: `obj! { "name": value, "other": value }`.
macro_rules! obj {
    ($($name:literal : $value:expr),* $(,)?) => {
        $crate::engine::value::Value::Obj(vec![$(($name.to_owned(), $crate::engine::value::Value::from($value))),*])
    };
}
pub(crate) use obj;
