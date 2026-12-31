//! Tables that are in the program as they are, with nothing to read when a game starts.
//!
//! The types of a table are written with [`Text`], [`List`], [`Map`] and [`Ref`]. The game's `build.rs` reads the JSON
//! into them ([`build`]) and writes them out as Rust, which the game includes as a `static`. Reading the JSON in the
//! browser instead cost Signal Forge 100 KB of code.

use std::borrow::Borrow;
use std::fmt;
use std::ops::Deref;

use serde::de::{Error, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Words that are there as long as the page is. Those of a save are read into this too: it is read once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Text(pub &'static str);

#[derive(PartialEq)]
pub struct List<T: 'static>(pub &'static [T]);

/// By name, in the names' order.
pub struct Map<T: 'static>(pub &'static [(Text, T)]);

/// For a type that has itself inside.
pub struct Ref<T: 'static>(pub &'static T);

// As it is written in Rust.
impl<T: fmt::Debug> fmt::Debug for List<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "List(&{:?})", self.0)
    }
}
impl<T: fmt::Debug> fmt::Debug for Map<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Map(&{:?})", self.0)
    }
}
impl<T: fmt::Debug> fmt::Debug for Ref<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Ref(&{:?})", self.0)
    }
}

// Not derived: they are copied whatever is inside.
impl<T> Clone for List<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for List<T> {}
impl<T> Default for List<T> {
    fn default() -> Self {
        Self(&[])
    }
}

impl Deref for Text {
    type Target = str;
    fn deref(&self) -> &'static str {
        self.0
    }
}
impl Borrow<str> for Text {
    fn borrow(&self) -> &str {
        self.0
    }
}
impl Serialize for Text {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.0)
    }
}
impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
impl maud::ToHtml for Text {
    fn append_html_to(&self, out: &mut maud::Output) {
        self.0.append_html_to(out);
    }
}
impl<T> Deref for List<T> {
    type Target = [T];
    fn deref(&self) -> &'static [T] {
        self.0
    }
}
impl<T> Deref for Ref<T> {
    type Target = T;
    fn deref(&self) -> &'static T {
        self.0
    }
}
impl<T> IntoIterator for List<T> {
    type Item = &'static T;
    type IntoIter = std::slice::Iter<'static, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}
impl<T> IntoIterator for &List<T> {
    type Item = &'static T;
    type IntoIter = std::slice::Iter<'static, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}
impl PartialEq<str> for Text {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}
impl<T> Map<T> {
    pub fn get(&self, name: &str) -> Option<&'static T> {
        self.0.binary_search_by(|(had, _)| had.0.cmp(name)).ok().map(|at| &self.0[at].1)
    }
}

// What is read is never given back: the tables while the game is built, and one save.
impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Ok(Self(Box::leak(String::deserialize(from)?.into_boxed_str())))
    }
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for List<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Ok(Self(Vec::deserialize(from)?.leak()))
    }
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Ref<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Ok(Self(Box::leak(Box::new(T::deserialize(from)?))))
    }
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Map<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de> + 'static> Visitor<'de> for All<T> {
            type Value = Vec<(Text, T)>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut all = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    all.push(entry);
                }
                all.sort_by(|(a, _): &(Text, T), (b, _)| a.0.cmp(b.0));
                if all.windows(2).any(|two| two[0].0 == two[1].0) {
                    return Err(M::Error::custom("a name twice"));
                }
                Ok(all)
            }
        }
        Ok(Self(from.deserialize_map(All(std::marker::PhantomData))?.leak()))
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// For a game's `build.rs`: `data/<name>.json` as the Rust of a `T`, in `$OUT_DIR/<name>.rs`.
pub fn build<T: serde::de::DeserializeOwned + fmt::Debug>(name: &str) {
    let json = format!("data/{name}.json");
    println!("cargo::rerun-if-changed={json}");
    let text = std::fs::read_to_string(&json).unwrap_or_else(|error| panic!("{json}: {error}"));
    let table: T =
        serde_json::from_str(&text).unwrap_or_else(|error| panic!("{json} is not what the game expects: {error}"));
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap_or_default()).join(format!("{name}.rs"));
    // What `Debug` writes of these types is Rust.
    std::fs::write(&out, format!("{table:?}")).unwrap_or_else(|error| panic!("{}: {error}", out.display()));
}

/// Copies a crate's shaders (`<folder>/*.glsl`) to where `shader!` reads them, without what only a reader of them needs.
/// For `build.rs`.
#[cfg(not(target_arch = "wasm32"))]
pub fn shaders(folder: &str) {
    println!("cargo:rerun-if-changed={folder}");
    let out = std::env::var("OUT_DIR").unwrap_or_else(|_| panic!("shaders are copied by a build script"));
    let files = std::fs::read_dir(folder).unwrap_or_else(|error| panic!("{folder}: {error}"));
    for file in
        files.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|end| end == "glsl"))
    {
        let text = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
        let name = file.file_name().unwrap_or_default();
        std::fs::write(std::path::Path::new(&out).join(name), bare(&text)).unwrap_or_else(|error| panic!("{error}"));
    }
}

/// GLSL without comments, indents and empty lines.
#[cfg(not(target_arch = "wasm32"))]
fn bare(text: &str) -> String {
    let mut rest = text;
    let mut said = String::new();
    while let Some((before, after)) = rest.split_once("/*") {
        said += before;
        rest = after.split_once("*/").map_or("", |(_, after)| after);
    }
    said += rest;
    let lines = said.lines().map(|line| line.split_once("//").map_or(line, |(code, _)| code).trim());
    lines.filter(|line| !line.is_empty()).flat_map(|line| [line, "\n"]).collect()
}

/// The text of a shader that [`shaders`] copied.
#[macro_export]
macro_rules! shader {
    ($file:literal) => {
        include_str!(concat!(env!("OUT_DIR"), "/", $file))
    };
}

/// The table `build` made, for a `static`.
#[macro_export]
macro_rules! table {
    ($name:literal) => {
        include!(concat!(env!("OUT_DIR"), "/", $name, ".rs"))
    };
}

/// A fixed set of words, each with the text the tables and the saves have for it.
#[macro_export]
macro_rules! names {
    ($(#[$doc:meta])* $name:ident { $($(#[$about:meta])* $one:ident = $word:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
        pub enum $name { $($(#[$about])* #[serde(rename = $word)] $one),+ }
        impl $name {
            pub fn word(self) -> &'static str {
                match self { $(Self::$one => $word),+ }
            }
        }
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(match self { $(Self::$one => concat!(stringify!($name), "::", stringify!($one))),+ })
            }
        }
    };
}
