//! JSON for the browser, through serde's own derives. `serde_json` explains every mistake, prints floats its own way and
//! can read a struct from an array; none of that is asked for here, and it was 90 KB of a game. A text that is not what
//! a type wants is None.
//!
//! Numbers are read and written by script itself in the browser, so they are what `JSON.stringify` would write.

use std::fmt::{self, Display};

use serde::de::{self, DeserializeOwned, DeserializeSeed, IntoDeserializer, Visitor};
use serde::ser::{self, Serialize};
use serde::{Deserialize, Deserializer};

pub fn read<T: DeserializeOwned>(text: &str) -> Option<T> {
    let mut from = Reader { text, at: 0 };
    let value = T::deserialize(&mut from).ok()?;
    from.space();
    (from.at == text.len()).then_some(value)
}

/// None for what JSON has no way to say.
pub fn write(value: &(impl Serialize + ?Sized)) -> Option<String> {
    let mut out = Writer(String::new());
    value.serialize(&mut out).ok()?;
    Some(out.0)
}

/// A value as it is written, to be read later or not at all.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Raw(pub String);

const RAW: &str = "$kit::json::Raw";

impl<'de> Deserialize<'de> for Raw {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Text;
        impl<'v> Visitor<'v> for Text {
            type Value = Raw;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a value")
            }
            fn visit_str<E>(self, text: &str) -> Result<Raw, E> {
                Ok(Raw(text.to_owned()))
            }
            // Another reader than ours, as a test's `serde_json`: its value is written out again.
            #[cfg(not(target_arch = "wasm32"))]
            fn visit_newtype_struct<D: Deserializer<'v>>(self, from: D) -> Result<Raw, D::Error> {
                from.deserialize_any(Again).map(Raw)
            }
        }
        from.deserialize_newtype_struct(RAW, Text)
    }
}

/// Any value of a reader that describes itself, as JSON.
#[cfg(not(target_arch = "wasm32"))]
struct Again;

#[cfg(not(target_arch = "wasm32"))]
impl<'de> DeserializeSeed<'de> for Again {
    type Value = String;
    fn deserialize<D: Deserializer<'de>>(self, from: D) -> Result<String, D::Error> {
        from.deserialize_any(self)
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<'de> Visitor<'de> for Again {
    type Value = String;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a value")
    }
    fn visit_bool<E>(self, value: bool) -> Result<String, E> {
        Ok(value.to_string())
    }
    fn visit_i64<E>(self, value: i64) -> Result<String, E> {
        Ok(value.to_string())
    }
    fn visit_u64<E>(self, value: u64) -> Result<String, E> {
        Ok(value.to_string())
    }
    fn visit_f64<E>(self, value: f64) -> Result<String, E> {
        Ok(write(&value).unwrap_or_default())
    }
    fn visit_str<E>(self, value: &str) -> Result<String, E> {
        Ok(write(value).unwrap_or_default())
    }
    fn visit_unit<E>(self) -> Result<String, E> {
        Ok("null".to_owned())
    }
    fn visit_seq<A: de::SeqAccess<'de>>(self, mut items: A) -> Result<String, A::Error> {
        let mut all = Vec::new();
        while let Some(item) = items.next_element_seed(Again)? {
            all.push(item);
        }
        Ok(["[", &all.join(","), "]"].concat())
    }
    fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<String, A::Error> {
        let mut all = Vec::new();
        while let Some(name) = map.next_key::<String>()? {
            let value = map.next_value_seed(Again)?;
            all.push([&write(&name).unwrap_or_default(), ":", &value].concat());
        }
        Ok(["{", &all.join(","), "}"].concat())
    }
}

/// Written back as it was read, so that what a type does not know stays in a save.
impl Serialize for Raw {
    fn serialize<S: ser::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_newtype_struct(RAW, &self.0)
    }
}

/// A number or a flag where something else may stand, which then reads as neither.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Loose {
    pub number: Option<f64>,
    pub flag: Option<bool>,
}

impl<'de> Deserialize<'de> for Loose {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let raw = Raw::deserialize(from)?;
        Ok(Self { number: number(&raw.0), flag: read(&raw.0) })
    }
}

/// What went wrong is not said.
#[derive(Debug)]
pub struct Wrong;

impl Display for Wrong {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not the JSON expected")
    }
}
impl std::error::Error for Wrong {}
impl de::Error for Wrong {
    fn custom<T: Display>(_: T) -> Self {
        Self
    }
    fn invalid_type(_: de::Unexpected, _: &dyn de::Expected) -> Self {
        Self
    }
    fn invalid_value(_: de::Unexpected, _: &dyn de::Expected) -> Self {
        Self
    }
    fn invalid_length(_: usize, _: &dyn de::Expected) -> Self {
        Self
    }
    fn unknown_variant(_: &str, _: &'static [&'static str]) -> Self {
        Self
    }
    fn unknown_field(_: &str, _: &'static [&'static str]) -> Self {
        Self
    }
    fn missing_field(_: &'static str) -> Self {
        Self
    }
    fn duplicate_field(_: &'static str) -> Self {
        Self
    }
}
impl ser::Error for Wrong {
    fn custom<T: Display>(_: T) -> Self {
        Self
    }
}

type Done<T> = Result<T, Wrong>;

// ── Numbers ─────────────────────────────────────────────────────────────────────────────────────────────────────────

/// A whole text that is one JSON number.
fn number(text: &str) -> Option<f64> {
    let first = text.as_bytes().first()?;
    if !(first.is_ascii_digit() || *first == b'-') {
        return None;
    }
    #[cfg(target_arch = "wasm32")]
    let value = js_sys::Number::parse_float(text);
    #[cfg(not(target_arch = "wasm32"))]
    let value = text.parse().ok()?;
    Some(value).filter(|value: &f64| value.is_finite())
}

// ── Reading ─────────────────────────────────────────────────────────────────────────────────────────────────────────

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Reader<'a> {
    fn space(&mut self) {
        while matches!(self.text.as_bytes().get(self.at), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.at += 1;
        }
    }

    /// The next byte that is no space.
    fn peek(&mut self) -> u8 {
        self.space();
        self.text.as_bytes().get(self.at).copied().unwrap_or(0)
    }

    /// Goes past `byte`, if it is next.
    fn eat(&mut self, byte: u8) -> bool {
        let is = self.peek() == byte;
        self.at += usize::from(is);
        is
    }

    fn must(&mut self, byte: u8) -> Done<()> {
        if self.eat(byte) { Ok(()) } else { Err(Wrong) }
    }

    fn word(&mut self, word: &str) -> bool {
        self.space();
        let is = self.text[self.at..].starts_with(word);
        self.at += if is { word.len() } else { 0 };
        is
    }

    fn number(&mut self) -> Done<f64> {
        self.space();
        let rest = &self.text[self.at..];
        let part = |c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E');
        let text = &rest[..rest.find(|c| !part(c)).unwrap_or(rest.len())];
        self.at += text.len();
        number(text).ok_or(Wrong)
    }

    fn string(&mut self) -> Done<String> {
        self.must(b'"')?;
        let mut out = String::new();
        loop {
            let rest = &self.text[self.at..];
            let end = rest.find(['"', '\\']).ok_or(Wrong)?;
            out.push_str(&rest[..end]);
            self.at += end + 1;
            if rest.as_bytes()[end] == b'"' {
                return Ok(out);
            }
            let escape = *rest.as_bytes().get(end + 1).ok_or(Wrong)?;
            self.at += 1;
            out.push(match escape {
                b'"' | b'\\' | b'/' => escape as char,
                b'b' => '\u{8}',
                b'f' => '\u{c}',
                b'n' => '\n',
                b'r' => '\r',
                b't' => '\t',
                b'u' => self.unicode()?,
                _ => return Err(Wrong),
            });
        }
    }

    /// The four digits after `\u`, and the second half of a pair. Half a pair alone is no character.
    fn unicode(&mut self) -> Done<char> {
        let mut half = || {
            let digits = self.text.get(self.at..self.at + 4).ok_or(Wrong)?;
            self.at += 4;
            u32::from_str_radix(digits, 16).map_err(|_| Wrong)
        };
        let first = half()?;
        if !(0xd800..0xdc00).contains(&first) {
            return Ok(char::from_u32(first).unwrap_or(char::REPLACEMENT_CHARACTER));
        }
        if !self.text[self.at..].starts_with("\\u") {
            return Ok(char::REPLACEMENT_CHARACTER);
        }
        self.at += 2;
        let digits = self.text.get(self.at..self.at + 4).ok_or(Wrong)?;
        self.at += 4;
        let second = u32::from_str_radix(digits, 16).map_err(|_| Wrong)?;
        let code = 0x10000 + ((first - 0xd800) << 10) + (second.wrapping_sub(0xdc00) & 0x3ff);
        Ok(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER))
    }

    /// Goes past a whole value and gives its text.
    fn skip(&mut self) -> Done<&'a str> {
        let next = self.peek();
        let from = self.at;
        match next {
            b'"' => drop(self.string()?),
            b'{' | b'[' => {
                let mut open = 0;
                loop {
                    match self.peek() {
                        0 => return Err(Wrong),
                        b'"' => {
                            self.string()?;
                            continue;
                        }
                        b'{' | b'[' => open += 1,
                        b'}' | b']' => open -= 1,
                        _ => {}
                    }
                    // A byte of a longer character is only ever inside a string.
                    self.at += 1;
                    if open == 0 {
                        break;
                    }
                }
            }
            b't' | b'f' | b'n' => {
                if !(self.word("true") || self.word("false") || self.word("null")) {
                    return Err(Wrong);
                }
            }
            _ => drop(self.number()?),
        }
        self.text.get(from..self.at).ok_or(Wrong)
    }
}

macro_rules! numbers {
    ($($name:ident $visit:ident $kind:ty),*) => {$(
        fn $name<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
            let value = self.number()?;
            let whole = value as $kind;
            // A part of one, or more than there is room for, is no such number.
            if whole as f64 == value { visitor.$visit(whole) } else { Err(Wrong) }
        }
    )*};
}

impl<'de> Deserializer<'de> for &mut Reader<'_> {
    type Error = Wrong;

    /// Only what a type can say it wants is read: there is no type for anything.
    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Done<V::Value> {
        Err(Wrong)
    }

    numbers! {
        deserialize_i8 visit_i8 i8, deserialize_i16 visit_i16 i16, deserialize_i32 visit_i32 i32,
        deserialize_i64 visit_i64 i64, deserialize_u8 visit_u8 u8, deserialize_u16 visit_u16 u16,
        deserialize_u32 visit_u32 u32, deserialize_u64 visit_u64 u64
    }

    fn deserialize_f64<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        let value = self.number()?;
        visitor.visit_f64(value)
    }
    fn deserialize_f32<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        self.deserialize_f64(visitor)
    }
    fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        let yes = self.word("true");
        if yes || self.word("false") { visitor.visit_bool(yes) } else { Err(Wrong) }
    }
    fn deserialize_str<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        visitor.visit_string(self.string()?)
    }
    fn deserialize_string<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        visitor.visit_string(self.string()?)
    }
    fn deserialize_identifier<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        let name = self.string()?;
        visitor.visit_str(&name)
    }
    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        if self.word("null") { visitor.visit_none() } else { visitor.visit_some(self) }
    }
    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        if self.word("null") { visitor.visit_unit() } else { Err(Wrong) }
    }
    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        self.skip()?;
        visitor.visit_unit()
    }
    fn deserialize_newtype_struct<V: Visitor<'de>>(self, name: &'static str, visitor: V) -> Done<V::Value> {
        if name == RAW { visitor.visit_str(self.skip()?) } else { visitor.visit_newtype_struct(self) }
    }
    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        self.must(b'[')?;
        let value = visitor.visit_seq(Items { from: self, first: true, end: b']' })?;
        self.must(b']')?;
        Ok(value)
    }
    fn deserialize_tuple<V: Visitor<'de>>(self, _: usize, visitor: V) -> Done<V::Value> {
        self.deserialize_seq(visitor)
    }
    fn deserialize_tuple_struct<V: Visitor<'de>>(self, _: &'static str, _: usize, visitor: V) -> Done<V::Value> {
        self.deserialize_seq(visitor)
    }
    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Done<V::Value> {
        self.must(b'{')?;
        let value = visitor.visit_map(Items { from: self, first: true, end: b'}' })?;
        self.must(b'}')?;
        Ok(value)
    }
    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Done<V::Value> {
        self.deserialize_map(visitor)
    }
    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Done<V::Value> {
        // `"Name"`, or `{ "Name": what it holds }`.
        if self.peek() == b'"' {
            let name = self.string()?;
            return visitor.visit_enum(name.as_str().into_deserializer());
        }
        self.must(b'{')?;
        let value = visitor.visit_enum(Variant(self))?;
        self.must(b'}')?;
        Ok(value)
    }
    serde::forward_to_deserialize_any! { char bytes byte_buf unit_struct }
}

struct Items<'r, 'a> {
    from: &'r mut Reader<'a>,
    first: bool,
    end: u8,
}

impl Items<'_, '_> {
    fn more(&mut self) -> Done<bool> {
        if self.from.peek() == self.end {
            return Ok(false);
        }
        if !std::mem::take(&mut self.first) {
            self.from.must(b',')?;
        }
        Ok(true)
    }
}

impl<'de> de::SeqAccess<'de> for Items<'_, '_> {
    type Error = Wrong;
    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Done<Option<T::Value>> {
        if self.more()? { seed.deserialize(&mut *self.from).map(Some) } else { Ok(None) }
    }
}

impl<'de> de::MapAccess<'de> for Items<'_, '_> {
    type Error = Wrong;
    fn next_key_seed<K: DeserializeSeed<'de>>(&mut self, seed: K) -> Done<Option<K::Value>> {
        if self.more()? { seed.deserialize(&mut *self.from).map(Some) } else { Ok(None) }
    }
    fn next_value_seed<V: DeserializeSeed<'de>>(&mut self, seed: V) -> Done<V::Value> {
        self.from.must(b':')?;
        seed.deserialize(&mut *self.from)
    }
}

struct Variant<'r, 'a>(&'r mut Reader<'a>);

impl<'de> de::EnumAccess<'de> for Variant<'_, '_> {
    type Error = Wrong;
    type Variant = Self;
    fn variant_seed<V: DeserializeSeed<'de>>(self, seed: V) -> Done<(V::Value, Self)> {
        let name = seed.deserialize(&mut *self.0)?;
        self.0.must(b':')?;
        Ok((name, self))
    }
}

impl<'de> de::VariantAccess<'de> for Variant<'_, '_> {
    type Error = Wrong;
    fn unit_variant(self) -> Done<()> {
        Err(Wrong)
    }
    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Done<T::Value> {
        seed.deserialize(self.0)
    }
    fn tuple_variant<V: Visitor<'de>>(self, _: usize, visitor: V) -> Done<V::Value> {
        self.0.deserialize_seq(visitor)
    }
    fn struct_variant<V: Visitor<'de>>(self, _: &'static [&'static str], visitor: V) -> Done<V::Value> {
        self.0.deserialize_map(visitor)
    }
}

// ── Writing ─────────────────────────────────────────────────────────────────────────────────────────────────────────

struct Writer(String);

impl Writer {
    fn string(&mut self, text: &str) {
        self.0.push('"');
        for c in text.chars() {
            match c {
                '"' => self.0.push_str("\\\""),
                '\\' => self.0.push_str("\\\\"),
                '\n' => self.0.push_str("\\n"),
                c if c < ' ' => {
                    let hex = b"0123456789abcdef";
                    self.0.push_str("\\u00");
                    self.0.push(hex[c as usize >> 4] as char);
                    self.0.push(hex[c as usize & 15] as char);
                }
                c => self.0.push(c),
            }
        }
        self.0.push('"');
    }

    /// A comma, but for the first of a group.
    fn next(&mut self) {
        if !self.0.ends_with(['{', '[']) {
            self.0.push(',');
        }
    }

    fn named(&mut self, name: &str) {
        self.next();
        self.string(name);
        self.0.push(':');
    }
}

macro_rules! whole {
    ($($name:ident $kind:ty),*) => {$(
        fn $name(self, value: $kind) -> Done<()> {
            self.serialize_i64(i64::from(value))
        }
    )*};
}

impl<'w> ser::Serializer for &'w mut Writer {
    type Ok = ();
    type Error = Wrong;
    type SerializeSeq = Group<'w>;
    type SerializeTuple = Group<'w>;
    type SerializeTupleStruct = Group<'w>;
    type SerializeTupleVariant = Group<'w>;
    type SerializeMap = Group<'w>;
    type SerializeStruct = Group<'w>;
    type SerializeStructVariant = Group<'w>;

    whole! { serialize_i8 i8, serialize_i16 i16, serialize_i32 i32, serialize_u8 u8, serialize_u16 u16, serialize_u32 u32 }

    fn serialize_i64(self, value: i64) -> Done<()> {
        self.0.push_str(&value.to_string());
        Ok(())
    }
    fn serialize_u64(self, value: u64) -> Done<()> {
        self.serialize_i64(i64::try_from(value).map_err(|_| Wrong)?)
    }
    fn serialize_f64(self, value: f64) -> Done<()> {
        if !value.is_finite() {
            return self.serialize_unit();
        }
        #[cfg(target_arch = "wasm32")]
        self.0.push_str(&String::from(js_sys::Number::from(value).to_string_with_radix(10).unwrap_or_default()));
        #[cfg(not(target_arch = "wasm32"))]
        self.0.push_str(&(value + 0.0).to_string());
        Ok(())
    }
    fn serialize_f32(self, value: f32) -> Done<()> {
        self.serialize_f64(value.into())
    }
    fn serialize_bool(self, value: bool) -> Done<()> {
        self.0.push_str(if value { "true" } else { "false" });
        Ok(())
    }
    fn serialize_char(self, value: char) -> Done<()> {
        self.string(value.encode_utf8(&mut [0; 4]));
        Ok(())
    }
    fn serialize_str(self, value: &str) -> Done<()> {
        self.string(value);
        Ok(())
    }
    fn serialize_bytes(self, _: &[u8]) -> Done<()> {
        Err(Wrong)
    }
    fn serialize_none(self) -> Done<()> {
        self.serialize_unit()
    }
    fn serialize_some<T: Serialize + ?Sized>(self, value: &T) -> Done<()> {
        value.serialize(self)
    }
    fn serialize_unit(self) -> Done<()> {
        self.0.push_str("null");
        Ok(())
    }
    fn serialize_unit_struct(self, _: &'static str) -> Done<()> {
        self.serialize_unit()
    }
    fn serialize_unit_variant(self, _: &'static str, _: u32, variant: &'static str) -> Done<()> {
        self.serialize_str(variant)
    }
    fn serialize_newtype_struct<T: Serialize + ?Sized>(self, name: &'static str, value: &T) -> Done<()> {
        if name != RAW {
            return value.serialize(self);
        }
        // A `Raw` comes as its text in quotes, which are taken off again.
        let mut quoted = Writer(String::new());
        value.serialize(&mut quoted)?;
        let text: String = read(&quoted.0).ok_or(Wrong)?;
        self.0.push_str(&text);
        Ok(())
    }
    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        value: &T,
    ) -> Done<()> {
        self.0.push('{');
        self.named(variant);
        value.serialize(&mut *self)?;
        self.0.push('}');
        Ok(())
    }
    fn serialize_seq(self, _: Option<usize>) -> Done<Group<'w>> {
        self.0.push('[');
        Ok(Group { to: self, end: "]" })
    }
    fn serialize_tuple(self, _: usize) -> Done<Group<'w>> {
        self.serialize_seq(None)
    }
    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Done<Group<'w>> {
        self.serialize_seq(None)
    }
    fn serialize_tuple_variant(self, _: &'static str, _: u32, variant: &'static str, _: usize) -> Done<Group<'w>> {
        self.0.push('{');
        self.named(variant);
        self.0.push('[');
        Ok(Group { to: self, end: "]}" })
    }
    fn serialize_map(self, _: Option<usize>) -> Done<Group<'w>> {
        self.0.push('{');
        Ok(Group { to: self, end: "}" })
    }
    fn serialize_struct(self, _: &'static str, _: usize) -> Done<Group<'w>> {
        self.serialize_map(None)
    }
    fn serialize_struct_variant(self, _: &'static str, _: u32, variant: &'static str, _: usize) -> Done<Group<'w>> {
        self.0.push('{');
        self.named(variant);
        self.0.push('{');
        Ok(Group { to: self, end: "}}" })
    }
}

pub struct Group<'w> {
    to: &'w mut Writer,
    end: &'static str,
}

impl Group<'_> {
    fn close(self) -> Done<()> {
        self.to.0.push_str(self.end);
        Ok(())
    }
}

macro_rules! lists {
    ($($kind:ident $add:ident),*) => {$(
        impl ser::$kind for Group<'_> {
            type Ok = ();
            type Error = Wrong;
            fn $add<T: Serialize + ?Sized>(&mut self, value: &T) -> Done<()> {
                self.to.next();
                value.serialize(&mut *self.to)
            }
            fn end(self) -> Done<()> {
                self.close()
            }
        }
    )*};
}
lists! { SerializeSeq serialize_element, SerializeTuple serialize_element, SerializeTupleStruct serialize_field,
SerializeTupleVariant serialize_field }

macro_rules! structs {
    ($($kind:ident),*) => {$(
        impl ser::$kind for Group<'_> {
            type Ok = ();
            type Error = Wrong;
            fn serialize_field<T: Serialize + ?Sized>(&mut self, name: &'static str, value: &T) -> Done<()> {
                self.to.named(name);
                value.serialize(&mut *self.to)
            }
            fn end(self) -> Done<()> {
                self.close()
            }
        }
    )*};
}
structs! { SerializeStruct, SerializeStructVariant }

impl ser::SerializeMap for Group<'_> {
    type Ok = ();
    type Error = Wrong;
    fn serialize_key<T: Serialize + ?Sized>(&mut self, key: &T) -> Done<()> {
        self.to.next();
        let from = self.to.0.len();
        key.serialize(&mut *self.to)?;
        // A number is a name in quotes.
        if !self.to.0[from..].starts_with('"') {
            self.to.0.insert(from, '"');
            self.to.0.push('"');
        }
        Ok(())
    }
    fn serialize_value<T: Serialize + ?Sized>(&mut self, value: &T) -> Done<()> {
        self.to.0.push(':');
        value.serialize(&mut *self.to)
    }
    fn end(self) -> Done<()> {
        self.close()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};
    use serde_json::json;

    use super::*;

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase", default)]
    struct All {
        some_text: String,
        whole: i32,
        part: f64,
        maybe: Option<bool>,
        list: Vec<Kind>,
        names: BTreeMap<String, u8>,
        pair: (i64, String),
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    enum Kind {
        Plain,
        One(i32),
        Two(i32, bool),
        Named { a: Option<String> },
    }

    fn all() -> All {
        All {
            some_text: "\"é\\ \n\u{1}\u{1F600}</b>".into(),
            whole: -12,
            part: 0.1 + 0.2,
            maybe: Some(true),
            list: vec![Kind::Plain, Kind::One(3), Kind::Two(4, false), Kind::Named { a: None }],
            names: [("x".into(), 1), ("y".into(), 255)].into(),
            pair: (1 << 50, String::new()),
        }
    }

    #[test]
    fn it_writes_and_reads_what_serde_json_does() {
        let text = write(&all()).unwrap();
        assert_eq!(serde_json::from_str::<All>(&text).unwrap(), all());
        assert_eq!(serde_json::from_str::<serde_json::Value>(&text).unwrap(), serde_json::to_value(all()).unwrap());
        assert_eq!(read::<All>(&text).unwrap(), all());
        assert_eq!(read::<All>(&serde_json::to_string_pretty(&all()).unwrap()).unwrap(), all());
    }

    #[test]
    fn a_raw_value_is_read_by_another_reader_too() {
        let text = r#"[{"a":[1,"x",true,null,2.5]},-3]"#;
        assert_eq!(write(&serde_json::from_str::<Vec<Raw>>(text).unwrap()).unwrap(), text);
    }

    #[test]
    fn a_raw_value_is_written_as_it_was_read() {
        let text = r#"[{"a":[1,"\n\""]},2.50,null]"#;
        assert_eq!(write(&read::<Vec<Raw>>(text).unwrap()).unwrap(), text);
    }

    #[test]
    fn what_a_type_does_not_know_is_passed_over() {
        let text =
            json!({ "whole": 4, "new": { "a": [1, "}]\"", null], "b": {} }, "more": [[]], "part": 2 }).to_string();
        let read = read::<All>(&text).unwrap();
        assert_eq!((read.whole, read.part), (4, 2.0));
    }

    #[test]
    fn nonsense_is_nothing() {
        for text in [
            "",
            "{",
            "{}}",
            "[]",
            "null",
            "{\"whole\":1.5}",
            "{\"whole\":\"1\"}",
            "{\"whole\":3000000000}",
            "{\"whole\" 1}",
            "{\"whole\":1 \"part\":2}",
            "{\"someText\":\"a}",
            "{\"someText\":\"\\u12\"}",
            "{\"someText\":\"\\ud800\\u\"}",
            "{\"list\":[\"None\"]}",
            "{\"list\":[{\"Plain\":1}]}",
            "{\"new\":[}",
            "{\"new\":tru}",
            "{\"new\":é}",
            "{\"part\":-}",
        ] {
            assert_eq!(read::<All>(text), None, "{text}");
        }
        assert_eq!(read::<All>("{}"), Some(All::default()));
        assert_eq!(read::<String>(r#""\ud83d\ude00\u00e9""#).unwrap(), "\u{1F600}é");
    }

    #[test]
    fn a_loose_value_is_what_it_can_be() {
        let of = |text: &str| read::<Loose>(text).unwrap();
        assert_eq!((of("2.9").number, of("true").flag), (Some(2.9), Some(true)));
        for text in ["\"2\"", "null", "[1]", "{\"a\":1}"] {
            assert_eq!(of(text), Loose::default(), "{text}");
        }
        assert_eq!(read::<Vec<Raw>>("[ {\"a\": 1}, 2]").unwrap(), [Raw("{\"a\": 1}".into()), Raw("2".into())]);
    }
}
