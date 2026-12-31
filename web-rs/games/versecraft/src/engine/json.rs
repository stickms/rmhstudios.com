//! How the state is read and written. A save is a member's: whatever a type here does not know, or cannot read, is kept
//! as it came and written back ([`record!`]), and names keep the order they had ([`Ordered`]).

use std::fmt;
use std::marker::PhantomData;

use kit::json::{self, Raw};
use serde::de::{DeserializeOwned, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An object whose names keep their order, as script's do. Numbers are in their own order, as script has them.
#[derive(Clone, Debug, PartialEq)]
pub struct Ordered<V>(pub Vec<(String, V)>);

impl<V> Default for Ordered<V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<V> Ordered<V> {
    pub fn get(&self, name: &str) -> Option<&V> {
        self.0.iter().find(|(had, _)| had == name).map(|(_, value)| value)
    }
    pub fn get_mut(&mut self, name: &str) -> Option<&mut V> {
        self.0.iter_mut().find(|(had, _)| had == name).map(|(_, value)| value)
    }
    pub fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }
    /// A name that is there keeps its place.
    pub fn insert(&mut self, name: &str, value: V) {
        if let Some(had) = self.get_mut(name) {
            *had = value;
            return;
        }
        let number = name.parse::<u32>().ok();
        let at = number.and_then(|n| self.0.iter().position(|(had, _)| had.parse::<u32>().map_or(true, |had| had > n)));
        match at {
            Some(at) => self.0.insert(at, (name.to_owned(), value)),
            None => self.0.push((name.to_owned(), value)),
        }
    }
    pub fn remove(&mut self, name: &str) {
        self.0.retain(|(had, _)| had != name);
    }
    pub fn iter(&self) -> std::slice::Iter<'_, (String, V)> {
        self.0.iter()
    }
}

impl<V: Serialize> Serialize for Ordered<V> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = to.serialize_map(Some(self.0.len()))?;
        for (name, value) in &self.0 {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

impl<'de, V: Deserialize<'de>> Deserialize<'de> for Ordered<V> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All<V>(PhantomData<V>);
        impl<'de, V: Deserialize<'de>> Visitor<'de> for All<V> {
            type Value = Ordered<V>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Ordered<V>, M::Error> {
                let mut all = Ordered::default();
                while let Some((name, value)) = map.next_entry::<String, V>()? {
                    all.insert(&name, value);
                }
                Ok(all)
            }
        }
        from.deserialize_map(All(PhantomData))
    }
}

/// A raw value as a `T`, if it is one.
pub fn read<T: DeserializeOwned>(raw: &Raw) -> Option<T> {
    json::read(&raw.0)
}

/// A value as a raw one.
pub fn raw(value: &(impl Serialize + ?Sized)) -> Raw {
    Raw(json::write(value).unwrap_or_else(|| "null".to_owned()))
}

/// A number as script says it. `{}` of an `f64` is 20 KB of code.
pub fn number(value: f64) -> String {
    json::write(&value).unwrap_or_default()
}

/// A struct that is read field by field: a field that is not there has its default, one that cannot be read and one
/// that is not known are kept in `rest` and written back. `[Option::is_none]` leaves a field out when it says so.
macro_rules! record {
    ($(#[$doc:meta])* $name:ident {
        $($(#[$about:meta])* $key:literal $field:ident: $kind:ty $([$skip:path])?),+ $(,)?
    }) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Default, PartialEq)]
        pub struct $name {
            $($(#[$about])* pub $field: $kind,)+
            /// What is not known here, as it came.
            pub rest: $crate::engine::json::Ordered<kit::json::Raw>,
        }

        impl $name {
            /// The names a save has for these fields.
            #[allow(dead_code)]
            pub const FIELDS: &[&str] = &[$($key),+];

            /// Takes one field as it stands in a save.
            pub fn put(&mut self, key: &str, value: kit::json::Raw) {
                match key {
                    $($key => match $crate::engine::json::read::<$kind>(&value) {
                        Some(read) => {
                            self.$field = read;
                            self.rest.remove(key);
                        }
                        // A `null` where a number or a word should be (`NaN` is written so) is no data.
                        None if value.0 == "null" => {
                            self.$field = Default::default();
                            self.rest.remove(key);
                        }
                        None => self.rest.insert(key, value),
                    },)+
                    _ => self.rest.insert(key, value),
                }
            }

            /// Takes every field of an object, over what is there: `{ ...this, ...object }`.
            pub fn merge(&mut self, object: &$crate::engine::json::Ordered<kit::json::Raw>) {
                for (key, value) in object.iter() {
                    self.put(key, value.clone());
                }
            }

            /// Writes the object but for some of its fields.
            pub fn write<S: serde::Serializer>(&self, to: S, but: &[&str]) -> Result<S::Ok, S::Error> {
                                use serde::ser::SerializeMap as _;
                                let mut map = to.serialize_map(None)?;
                $(if !self.rest.has($key) && !but.contains(&$key) $(&& !$skip(&self.$field))? {
                    map.serialize_entry($key, &self.$field)?;
                })+
                for (key, value) in self.rest.iter() {
                    if !but.contains(&key.as_str()) {
                        map.serialize_entry(key, value)?;
                    }
                }
                map.end()
            }
        }

        impl serde::Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
                self.write(to, &[])
            }
        }

        impl<'de> serde::Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
                let object = $crate::engine::json::Ordered::<kit::json::Raw>::deserialize(from)?;
                let mut read = Self::default();
                read.merge(&object);
                Ok(read)
            }
        }
    };
}
pub(crate) use record;
