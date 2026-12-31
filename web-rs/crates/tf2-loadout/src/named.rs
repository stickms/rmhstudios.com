//! What JSON has as an object with any names.

use std::fmt;
use std::marker::PhantomData;

use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde::ser::{Serialize, Serializer};

/// Values by name, in the order they came. The objects here are small, so a name is looked for from the start.
#[derive(Clone, Debug, PartialEq)]
pub struct Named<V, K = String>(pub Vec<(K, V)>);

impl<V, K> Default for Named<V, K> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<V, K> Named<V, K> {
    pub fn get<Q: ?Sized>(&self, name: &Q) -> Option<&V>
    where
        K: PartialEq<Q>,
    {
        self.0.iter().find(|(had, _)| had == name).map(|(_, value)| value)
    }

    /// Puts it in the place it had, or last.
    pub fn set(&mut self, name: impl Into<K>, value: V)
    where
        K: PartialEq,
    {
        let name = name.into();
        match self.0.iter_mut().find(|(had, _)| *had == name) {
            Some((_, had)) => *had = value,
            None => self.0.push((name, value)),
        }
    }

    pub fn remove<Q: ?Sized>(&mut self, name: &Q)
    where
        K: PartialEq<Q>,
    {
        self.0.retain(|(had, _)| had != name);
    }

    pub fn iter(&self) -> std::slice::Iter<'_, (K, V)> {
        self.0.iter()
    }
}

impl<V, K> FromIterator<(K, V)> for Named<V, K> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(from: I) -> Self {
        Self(from.into_iter().collect())
    }
}

impl<'de, K: Deserialize<'de>, V: Deserialize<'de>> Deserialize<'de> for Named<V, K> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All<K, V>(PhantomData<(K, V)>);
        impl<'de, K: Deserialize<'de>, V: Deserialize<'de>> Visitor<'de> for All<K, V> {
            type Value = Vec<(K, V)>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut all = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    all.push(entry);
                }
                Ok(all)
            }
        }
        from.deserialize_map(All(PhantomData)).map(Self)
    }
}

impl<K: Serialize, V: Serialize> Serialize for Named<V, K> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_map(self.0.iter().map(|(name, value)| (name, value)))
    }
}
