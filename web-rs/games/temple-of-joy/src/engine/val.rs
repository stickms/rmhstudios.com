//! Any JSON, for reading a save as script reads it: whatever is in it, and whatever is missing.

use std::fmt;

use kit::json::{Raw, read};
use serde::de::{MapAccess, Visitor};
use serde::ser::{SerializeMap, SerializeSeq};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Val {
    #[default]
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Val>),
    /// In the order they are written.
    Obj(Vec<(String, Val)>),
}

struct Pairs(Vec<(String, Raw)>);

impl<'de> Deserialize<'de> for Pairs {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All;
        impl<'de> Visitor<'de> for All {
            type Value = Pairs;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Pairs, M::Error> {
                let mut all = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    all.push(entry);
                }
                Ok(Pairs(all))
            }
        }
        from.deserialize_map(All)
    }
}

/// None for a text that is not JSON.
pub fn parse(text: &str) -> Option<Val> {
    deeper(&read::<Raw>(text)?.0, 0)
}

fn deeper(text: &str, depth: u8) -> Option<Val> {
    let text = text.trim();
    if depth > 32 {
        return None;
    }
    Some(match text.as_bytes().first()? {
        b'{' => {
            let mut all: Vec<(String, Val)> = Vec::new();
            for (name, raw) in read::<Pairs>(text)?.0 {
                let value = deeper(&raw.0, depth + 1)?;
                // A name twice is the later value, as `JSON.parse` has it.
                match all.iter_mut().find(|(had, _)| *had == name) {
                    Some(had) => had.1 = value,
                    None => all.push((name, value)),
                }
            }
            Val::Obj(all)
        }
        b'[' => {
            let items = read::<Vec<Raw>>(text)?;
            Val::Arr(items.iter().map(|raw| deeper(&raw.0, depth + 1)).collect::<Option<_>>()?)
        }
        b'"' => Val::Str(read(text)?),
        _ => match text {
            "null" => Val::Null,
            "true" => Val::Bool(true),
            "false" => Val::Bool(false),
            _ => Val::Num(read(text)?),
        },
    })
}

impl Val {
    /// A member of an object. None is script's `undefined`.
    pub fn get(&self, name: &str) -> Option<&Val> {
        self.pairs().iter().find(|(had, _)| had == name).map(|(_, value)| value)
    }

    pub fn pairs(&self) -> &[(String, Val)] {
        match self {
            Val::Obj(pairs) => pairs,
            _ => &[],
        }
    }

    pub fn items(&self) -> &[Val] {
        match self {
            Val::Arr(items) => items,
            _ => &[],
        }
    }

    pub fn number(&self) -> Option<f64> {
        match self {
            Val::Num(n) if n.is_finite() => Some(*n),
            _ => None,
        }
    }

    pub fn string(&self) -> Option<&str> {
        match self {
            Val::Str(s) => Some(s),
            _ => None,
        }
    }

    /// `num()` of `persistence.ts`: what is no finite number is nothing.
    pub fn num(value: Option<&Val>) -> f64 {
        value.and_then(Val::number).unwrap_or(0.0)
    }

    /// The members that have none of `known`'s names: kept, and written again.
    pub fn others(&self, known: &[&str]) -> Extra {
        Extra(self.pairs().iter().filter(|(name, _)| !known.contains(&name.as_str())).cloned().collect())
    }
}

impl Serialize for Val {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Val::Null => to.serialize_unit(),
            Val::Bool(b) => to.serialize_bool(*b),
            Val::Num(n) => to.serialize_f64(*n),
            Val::Str(s) => to.serialize_str(s),
            Val::Arr(items) => {
                let mut seq = to.serialize_seq(Some(items.len()))?;
                for item in items {
                    seq.serialize_element(item)?;
                }
                seq.end()
            }
            Val::Obj(pairs) => entries(to, pairs),
        }
    }
}

fn entries<S: Serializer>(to: S, pairs: &[(String, Val)]) -> Result<S::Ok, S::Error> {
    let mut map = to.serialize_map(None)?;
    for (name, value) in pairs {
        map.serialize_entry(name, value)?;
    }
    map.end()
}

/// Members a newer build, or a hand, put beside the known ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extra(pub Vec<(String, Val)>);

impl Serialize for Extra {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        entries(to, &self.0)
    }
}
