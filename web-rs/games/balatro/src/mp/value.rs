//! Any JSON value, and an object that keeps its keys in script's order. `kit::json` reads only what a type says it wants;
//! the checks in [`super::schema`] need the text as it is, read as strictly as `JSON.parse`.

use std::fmt;

use kit::json;
use serde::Deserialize;
use serde::de::{self, DeserializeOwned, Deserializer, IntoDeserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};

/// Deeper than any message is, and shallow enough for the stack.
const MAX_DEPTH: u32 = 128;
/// The largest whole number script holds exactly.
pub const MAX_SAFE: f64 = 9_007_199_254_740_991.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Value {
    #[default]
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Value>),
    Obj(Record<Value>),
}

/// `Record<string, V>`: in the order `Object.keys` gives, which the referee's loops depend on.
#[derive(Clone, Debug)]
pub struct Record<V>(Vec<(String, V)>);

/// A key script treats as an array index: those come first, by number.
fn index(key: &str) -> Option<u32> {
    let digits = !key.is_empty() && key.len() <= 10 && key.bytes().all(|b| b.is_ascii_digit());
    if !digits || (key.len() > 1 && key.starts_with('0')) {
        return None;
    }
    key.parse().ok().filter(|n| *n != u32::MAX)
}

impl<V> Default for Record<V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<V> Record<V> {
    pub fn new() -> Self {
        Self::default()
    }

    /// From pairs in the order they were written: a repeated key keeps its first place and its last value.
    pub fn from_pairs(pairs: Vec<(String, V)>) -> Self {
        let mut seen = std::collections::BTreeMap::new();
        let mut out: Vec<(String, V)> = Vec::with_capacity(pairs.len());
        let mut numbered = false;
        for (key, value) in pairs {
            numbered |= index(&key).is_some();
            match seen.get(&key) {
                Some(&at) => {
                    let slot: &mut (String, V) = &mut out[at];
                    slot.1 = value;
                }
                None => {
                    seen.insert(key.clone(), out.len());
                    out.push((key, value));
                }
            }
        }
        if numbered {
            let mut record = Self::new();
            for (key, value) in out {
                record.insert(key, value);
            }
            return record;
        }
        Self(out)
    }

    fn position(&self, key: &str) -> Option<usize> {
        self.0.iter().position(|(k, _)| k == key)
    }

    pub fn get(&self, key: &str) -> Option<&V> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut V> {
        self.0.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn contains_key(&self, key: &str) -> bool {
        self.position(key).is_some()
    }

    /// `record[key] = value`.
    pub fn insert(&mut self, key: impl Into<String>, value: V) -> Option<V> {
        let key = key.into();
        if let Some(at) = self.position(&key) {
            return Some(std::mem::replace(&mut self.0[at].1, value));
        }
        let at = match index(&key) {
            Some(n) => self.0.iter().position(|(k, _)| index(k).is_none_or(|m| m > n)).unwrap_or(self.0.len()),
            None => self.0.len(),
        };
        self.0.insert(at, (key, value));
        None
    }

    /// `delete record[key]`.
    pub fn remove(&mut self, key: &str) -> Option<V> {
        self.position(key).map(|at| self.0.remove(at).1)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (&String, &V)> {
        self.0.iter().map(|(k, v)| (k, v))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&String, &mut V)> {
        self.0.iter_mut().map(|(k, v)| (&*k, v))
    }

    pub fn keys(&self) -> impl DoubleEndedIterator<Item = &String> {
        self.0.iter().map(|(k, _)| k)
    }

    pub fn values(&self) -> impl DoubleEndedIterator<Item = &V> {
        self.0.iter().map(|(_, v)| v)
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.0.iter_mut().map(|(_, v)| v)
    }
}

/// The same entries, in any order.
impl<V: PartialEq> PartialEq for Record<V> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len()
            && self.0.iter().enumerate().all(|(i, (k, v))| {
                let there = other.0.get(i).filter(|e| &e.0 == k).map(|e| &e.1);
                there.or_else(|| other.get(k)) == Some(v)
            })
    }
}

impl<K: Into<String>, V> FromIterator<(K, V)> for Record<V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(items: I) -> Self {
        Self::from_pairs(items.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }
}

impl<V> IntoIterator for Record<V> {
    type Item = (String, V);
    type IntoIter = std::vec::IntoIter<(String, V)>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<V: Serialize> Serialize for Record<V> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut map = to.serialize_map(Some(self.len()))?;
        for (k, v) in &self.0 {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

impl<'de, V: Deserialize<'de>> Deserialize<'de> for Record<V> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Pairs<V>(std::marker::PhantomData<V>);
        impl<'de, V: Deserialize<'de>> Visitor<'de> for Pairs<V> {
            type Value = Record<V>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Record<V>, A::Error> {
                let mut pairs = Vec::new();
                while let Some(pair) = map.next_entry::<String, V>()? {
                    pairs.push(pair);
                }
                Ok(Record::from_pairs(pairs))
            }
        }
        from.deserialize_map(Pairs(std::marker::PhantomData))
    }
}

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Num(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Self::Arr(a) => Some(a),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&Record<Value>> {
        match self {
            Self::Obj(o) => Some(o),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.as_object()?.get(key)
    }

    pub fn to_json(&self) -> String {
        json::write(self).unwrap_or_default()
    }

    /// `JSON.parse`, but for more than [`MAX_DEPTH`] levels. Half a surrogate pair reads as U+FFFD.
    pub fn parse(text: &str) -> Option<Value> {
        let mut from = Parser { text, at: 0 };
        let value = from.value(0)?;
        from.space();
        (from.at == text.len()).then_some(value)
    }
}

/// A type as the value it is written as.
pub fn to_value<T: Serialize + ?Sized>(value: &T) -> Value {
    json::write(value).and_then(|text| Value::parse(&text)).unwrap_or_default()
}

/// A type from a value already checked. None if it does not fit.
pub fn from_value<T: DeserializeOwned>(value: &Value) -> Option<T> {
    T::deserialize(value).ok()
}

/// A type from JSON text, tagged enums too. No schema is checked: not for what a peer, the hub or Lua sent.
pub fn read<T: DeserializeOwned>(text: &str) -> Option<T> {
    from_value(&Value::parse(text)?)
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
}

impl Parser<'_> {
    fn byte(&self) -> u8 {
        self.text.as_bytes().get(self.at).copied().unwrap_or(0)
    }

    fn space(&mut self) {
        while matches!(self.byte(), b' ' | b'\n' | b'\r' | b'\t') {
            self.at += 1;
        }
    }

    fn eat(&mut self, byte: u8) -> bool {
        self.space();
        let is = self.byte() == byte;
        self.at += usize::from(is);
        is
    }

    fn word(&mut self, word: &str, value: Value) -> Option<Value> {
        self.text.get(self.at..)?.starts_with(word).then(|| {
            self.at += word.len();
            value
        })
    }

    fn value(&mut self, depth: u32) -> Option<Value> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.space();
        match self.byte() {
            b'n' => self.word("null", Value::Null),
            b't' => self.word("true", Value::Bool(true)),
            b'f' => self.word("false", Value::Bool(false)),
            b'"' => self.string().map(Value::Str),
            b'[' => {
                self.at += 1;
                let mut items = Vec::new();
                if self.eat(b']') {
                    return Some(Value::Arr(items));
                }
                loop {
                    items.push(self.value(depth + 1)?);
                    if self.eat(b']') {
                        return Some(Value::Arr(items));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'{' => {
                self.at += 1;
                let mut pairs = Vec::new();
                if self.eat(b'}') {
                    return Some(Value::Obj(Record::new()));
                }
                loop {
                    self.space();
                    let key = self.string()?;
                    if !self.eat(b':') {
                        return None;
                    }
                    pairs.push((key, self.value(depth + 1)?));
                    if self.eat(b'}') {
                        return Some(Value::Obj(Record::from_pairs(pairs)));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            _ => self.number().map(Value::Num),
        }
    }

    fn digits(&mut self) -> Option<()> {
        let from = self.at;
        while self.byte().is_ascii_digit() {
            self.at += 1;
        }
        (self.at > from).then_some(())
    }

    fn number(&mut self) -> Option<f64> {
        let from = self.at;
        self.at += usize::from(self.byte() == b'-');
        if self.byte() == b'0' {
            self.at += 1;
        } else {
            self.digits()?;
        }
        if self.byte() == b'.' {
            self.at += 1;
            self.digits()?;
        }
        if matches!(self.byte(), b'e' | b'E') {
            self.at += 1;
            self.at += usize::from(matches!(self.byte(), b'+' | b'-'));
            self.digits()?;
        }
        let text = self.text.get(from..self.at)?;
        #[cfg(target_arch = "wasm32")]
        return Some(js_sys::Number::parse_float(text));
        #[cfg(not(target_arch = "wasm32"))]
        text.parse().ok()
    }

    fn hex(&mut self) -> Option<u32> {
        let digits = self.text.get(self.at..self.at + 4)?;
        self.at += 4;
        digits.bytes().all(|b| b.is_ascii_hexdigit()).then_some(())?;
        u32::from_str_radix(digits, 16).ok()
    }

    fn string(&mut self) -> Option<String> {
        if self.byte() != b'"' {
            return None;
        }
        self.at += 1;
        let mut out = String::new();
        loop {
            let rest = self.text.get(self.at..)?;
            let end = rest.bytes().position(|b| b == b'"' || b == b'\\' || b < 0x20)?;
            out.push_str(rest.get(..end)?);
            self.at += end + 1;
            match rest.as_bytes()[end] {
                b'"' => return Some(out),
                b'\\' => {}
                _ => return None,
            }
            let escape = self.byte();
            self.at += 1;
            out.push(match escape {
                b'"' | b'\\' | b'/' => escape as char,
                b'b' => '\u{8}',
                b'f' => '\u{c}',
                b'n' => '\n',
                b'r' => '\r',
                b't' => '\t',
                b'u' => {
                    let first = self.hex()?;
                    let mut code = first;
                    if (0xd800..0xdc00).contains(&first) && self.text.get(self.at..)?.starts_with("\\u") {
                        let back = self.at;
                        self.at += 2;
                        let second = self.hex()?;
                        if (0xdc00..0xe000).contains(&second) {
                            code = 0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00);
                        } else {
                            self.at = back;
                        }
                    }
                    char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)
                }
                _ => return None,
            });
        }
    }
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Null => to.serialize_unit(),
            Self::Bool(b) => to.serialize_bool(*b),
            Self::Num(n) if n.fract() == 0.0 && n.abs() <= MAX_SAFE => to.serialize_i64(*n as i64),
            Self::Num(n) => to.serialize_f64(*n),
            Self::Str(s) => to.serialize_str(s),
            Self::Arr(items) => {
                let mut seq = to.serialize_seq(Some(items.len()))?;
                for item in items {
                    seq.serialize_element(item)?;
                }
                seq.end()
            }
            Self::Obj(o) => o.serialize(to),
        }
    }
}

/// The name `kit::json` knows its `Raw` by: its reader then hands over the value's text.
const RAW: &str = "$kit::json::Raw";

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Any;
        impl<'de> Visitor<'de> for Any {
            type Value = Value;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a value")
            }
            fn visit_bool<E>(self, b: bool) -> Result<Value, E> {
                Ok(Value::Bool(b))
            }
            fn visit_i64<E>(self, n: i64) -> Result<Value, E> {
                Ok(Value::Num(n as f64))
            }
            fn visit_u64<E>(self, n: u64) -> Result<Value, E> {
                Ok(Value::Num(n as f64))
            }
            fn visit_f64<E>(self, n: f64) -> Result<Value, E> {
                Ok(Value::Num(n))
            }
            fn visit_str<E>(self, s: &str) -> Result<Value, E> {
                Ok(Value::Str(s.to_owned()))
            }
            fn visit_unit<E>(self) -> Result<Value, E> {
                Ok(Value::Null)
            }
            fn visit_none<E>(self) -> Result<Value, E> {
                Ok(Value::Null)
            }
            fn visit_some<D: Deserializer<'de>>(self, from: D) -> Result<Value, D::Error> {
                from.deserialize_any(Any)
            }
            fn visit_newtype_struct<D: Deserializer<'de>>(self, from: D) -> Result<Value, D::Error> {
                from.deserialize_any(Any)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
                let mut items = Vec::new();
                while let Some(item) = seq.next_element()? {
                    items.push(item);
                }
                Ok(Value::Arr(items))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
                let mut pairs = Vec::new();
                while let Some(pair) = map.next_entry::<String, Value>()? {
                    pairs.push(pair);
                }
                Ok(Value::Obj(Record::from_pairs(pairs)))
            }
        }
        /// The outer visitor: a string here is the raw text from `kit::json`, not a string value.
        struct Outer;
        impl<'de> Visitor<'de> for Outer {
            type Value = Value;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a value")
            }
            fn visit_str<E: de::Error>(self, text: &str) -> Result<Value, E> {
                Value::parse(text).ok_or_else(|| E::custom("not JSON"))
            }
            fn visit_newtype_struct<D: Deserializer<'de>>(self, from: D) -> Result<Value, D::Error> {
                from.deserialize_any(Any)
            }
        }
        from.deserialize_newtype_struct(RAW, Outer)
    }
}

struct Items<'a>(std::slice::Iter<'a, Value>);

impl<'de> SeqAccess<'de> for Items<'de> {
    type Error = json::Wrong;
    fn next_element_seed<T: de::DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>, json::Wrong> {
        self.0.next().map(|v| seed.deserialize(v)).transpose()
    }
}

struct Entries<'a> {
    rest: std::slice::Iter<'a, (String, Value)>,
    value: Option<&'a Value>,
}

impl<'de> MapAccess<'de> for Entries<'de> {
    type Error = json::Wrong;
    fn next_key_seed<K: de::DeserializeSeed<'de>>(&mut self, seed: K) -> Result<Option<K::Value>, json::Wrong> {
        let Some((key, value)) = self.rest.next() else { return Ok(None) };
        self.value = Some(value);
        seed.deserialize(de::value::BorrowedStrDeserializer::new(key)).map(Some)
    }
    fn next_value_seed<V: de::DeserializeSeed<'de>>(&mut self, seed: V) -> Result<V::Value, json::Wrong> {
        seed.deserialize(self.value.take().ok_or(json::Wrong)?)
    }
}

impl<'de> Deserializer<'de> for &'de Value {
    type Error = json::Wrong;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, json::Wrong> {
        match self {
            Value::Null => visitor.visit_unit(),
            Value::Bool(b) => visitor.visit_bool(*b),
            Value::Num(n) if n.fract() == 0.0 && n.abs() <= MAX_SAFE => {
                if *n >= 0.0 {
                    visitor.visit_u64(*n as u64)
                } else {
                    visitor.visit_i64(*n as i64)
                }
            }
            Value::Num(n) => visitor.visit_f64(*n),
            Value::Str(s) => visitor.visit_borrowed_str(s),
            Value::Arr(items) => visitor.visit_seq(Items(items.iter())),
            Value::Obj(o) => visitor.visit_map(Entries { rest: o.0.iter(), value: None }),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, json::Wrong> {
        match self {
            Value::Null => visitor.visit_none(),
            _ => visitor.visit_some(self),
        }
    }

    /// `kit::json::Raw` gets the text, as from `kit::json`.
    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        name: &'static str,
        visitor: V,
    ) -> Result<V::Value, json::Wrong> {
        if name == RAW { visitor.visit_str(&self.to_json()) } else { visitor.visit_newtype_struct(self) }
    }

    /// Only the string-named variants.
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, json::Wrong> {
        visitor.visit_enum(self.as_str().ok_or(json::Wrong)?.into_deserializer())
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 char str string bytes byte_buf unit unit_struct seq tuple
        tuple_struct map struct identifier ignored_any
    }
}

/// For a field that may be absent, `null` or a value: `Option<Option<T>>` with `default`.
pub fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(from: D) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(from).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_what_json_parse_does() {
        for bad in ["", "01", "1.", ".5", "+1", "-", "[1,]", "{\"a\":1,}", "\"\u{1}\"", "nul", "1 2", "{a:1}"] {
            assert_eq!(Value::parse(bad), None, "{bad:?}");
        }
        assert_eq!(Value::parse(&"[".repeat(100_000)), None);
        let text = r#"{"b":1,"a":[null,true,-1.5e2,"\ud83d\ude00\ud800x"],"b":2,"10":0,"2":0}"#;
        assert_eq!(
            Value::parse(text).unwrap().to_json(),
            "{\"2\":0,\"10\":0,\"b\":2,\"a\":[null,true,-150,\"\u{1F600}\u{fffd}x\"]}"
        );
    }

    #[test]
    fn kit_reads_it_too() {
        #[derive(Deserialize)]
        struct Holds {
            it: Value,
        }
        assert_eq!(json::read::<Holds>(r#"{"it":{"a":"[1]"}}"#).unwrap().it.to_json(), r#"{"a":"[1]"}"#);
        assert_eq!(json::read::<Value>(r#""[1]""#), Some(Value::Str("[1]".into())));
    }
}
