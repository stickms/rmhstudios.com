//! A stored value of unknown shape, read field by field: what is not of the wanted type is none, as the TypeScript's
//! `typeof` checks have it.

use std::collections::BTreeMap;

use kit::json::{self, Raw};
use serde::de::DeserializeOwned;

#[derive(Default)]
pub struct Object(BTreeMap<String, Raw>);

impl Object {
    /// Empty when the text is no object.
    pub fn read(text: &str) -> Self {
        Self(json::read(text).unwrap_or_default())
    }
    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        json::read(&self.0.get(key)?.0)
    }
    pub fn object(&self, key: &str) -> Self {
        self.0.get(key).map(|raw| Self::read(&raw.0)).unwrap_or_default()
    }
    pub fn has(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }
    /// The entries of the object under `key` whose values are of this type.
    pub fn record<T: DeserializeOwned>(&self, key: &str) -> BTreeMap<String, T> {
        self.object(key).0.iter().filter_map(|(k, v)| Some((k.clone(), json::read(&v.0)?))).collect()
    }
    /// The items of the array under `key` that are of this type. None when there is no array.
    pub fn list<T: DeserializeOwned>(&self, key: &str) -> Option<Vec<T>> {
        let all: Vec<Raw> = self.get(key)?;
        Some(all.iter().filter_map(|raw| json::read(&raw.0)).collect())
    }
    pub fn objects(&self, key: &str) -> Vec<Self> {
        let all: Vec<Raw> = self.get(key).unwrap_or_default();
        all.iter().map(|raw| Self::read(&raw.0)).collect()
    }
    /// These fields over those, as `{...a, ...b}`.
    pub fn over(mut self, other: Self) -> Self {
        self.0.extend(other.0);
        self
    }
    pub fn set(&mut self, key: &str, value: &impl serde::Serialize) {
        match json::write(value) {
            Some(text) => drop(self.0.insert(key.into(), Raw(text))),
            None => drop(self.0.remove(key)),
        }
    }
    pub fn put(&mut self, key: &str, object: &Self) {
        self.0.insert(key.into(), Raw(object.text()));
    }
    pub fn remove(&mut self, key: &str) {
        self.0.remove(key);
    }
    pub fn text(&self) -> String {
        let mut out = String::from("{");
        for (i, (key, value)) in self.0.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&json::write(key).unwrap_or_default());
            out.push(':');
            out.push_str(&value.0);
        }
        out.push('}');
        out
    }
}
