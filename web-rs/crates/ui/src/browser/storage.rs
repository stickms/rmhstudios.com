//! What this browser keeps for the site. Storage can be missing, full or forbidden: a read is then empty, and a write is
//! lost (`lib/storage/local.ts` treats it the same way).

use leptos::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use web_sys::Storage;

fn local() -> Option<Storage> {
    window().local_storage().ok().flatten()
}

pub fn read(key: &str) -> Option<String> {
    local()?.get_item(key).ok().flatten()
}

pub fn write(key: &str, value: &str) {
    if let Some(storage) = local() {
        let _ = storage.set_item(key, value);
    }
}

pub fn remove(key: &str) {
    if let Some(storage) = local() {
        let _ = storage.remove_item(key);
    }
}

/// A stored value that is not of this shape reads as none.
pub fn read_json<T: DeserializeOwned>(key: &str) -> Option<T> {
    serde_json::from_str(&read(key)?).ok()
}

pub fn write_json(key: &str, value: &impl Serialize) {
    if let Ok(text) = serde_json::to_string(value) {
        write(key, &text);
    }
}
