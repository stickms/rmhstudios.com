//! This device's presets, in the database the React page keeps them in (`mjify`, store `presets`, the same records).
//! Nothing here fails aloud: storage that is not there reads as empty, and a write is lost.

use js_sys::Promise;
use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{IdbDatabase, IdbObjectStore, IdbRequest, IdbTransaction, IdbTransactionMode};

use super::Preset;
use super::js;
use crate::calc::mjify::{IDB_STORE, SIDE_MAX, SIDE_MIN, decode_assignments, encode_assignments, is_permutation};

async fn answered(request: &IdbRequest) -> Option<JsValue> {
    let promise = Promise::new(&mut |resolve, reject| {
        request.set_onsuccess(Some(&resolve));
        request.set_onerror(Some(&reject));
    });
    JsFuture::from(promise).await.ok()?;
    request.result().ok()
}

async fn open() -> Option<IdbDatabase> {
    let request = window().indexed_db().ok()??.open_with_u32("mjify", 1).ok()?;
    let held = request.clone();
    let upgrade = Closure::once_into_js(move || {
        if let Ok(db) = held.result() {
            let options = js::object(&[("keyPath", "id".into())]);
            js::call(&db, "createObjectStore", &[&IDB_STORE.into(), &options]);
        }
    });
    request.set_onupgradeneeded(Some(upgrade.unchecked_ref()));
    let promise = Promise::new(&mut |resolve, reject| {
        request.set_onsuccess(Some(&resolve));
        request.set_onerror(Some(&reject));
        request.set_onblocked(Some(&reject));
    });
    JsFuture::from(promise).await.ok()?;
    request.result().ok()?.dyn_into().ok()
}

fn store(db: &IdbDatabase, mode: IdbTransactionMode) -> Option<(IdbTransaction, IdbObjectStore)> {
    let transaction = db.transaction_with_str_and_mode(IDB_STORE, mode).ok()?;
    let store = transaction.object_store(IDB_STORE).ok()?;
    Some((transaction, store))
}

/// A record is checked before it becomes a preset: a damaged one is skipped.
fn preset(record: &JsValue) -> Option<Preset> {
    let id = js::get(record, "id").as_string()?;
    let name = js::get(record, "name").as_string()?;
    let side = js::get(record, "side").as_f64()?;
    if side.fract() != 0.0 || side < SIDE_MIN as f64 || side > SIDE_MAX as f64 {
        return None;
    }
    let side = side as usize;
    let source = js::to_bytes(&js::get(record, "source"));
    let assignments = js::to_bytes(&js::get(record, "assignments"));
    if source.len() != side * side * 3 || assignments.len() != side * side * 2 {
        return None;
    }
    let assignments = decode_assignments(&assignments);
    is_permutation(&assignments).then_some(Preset { id, name, side, source, assignments, builtin: false })
}

/// Oldest first.
pub async fn list() -> Vec<Preset> {
    let Some(db) = open().await else { return Vec::new() };
    let asked = store(&db, IdbTransactionMode::Readonly).and_then(|(_, store)| store.get_all().ok());
    let rows = match asked {
        Some(request) => answered(&request).await,
        None => None,
    };
    db.close();
    let mut found: Vec<(f64, Preset)> = rows
        .map(|rows| js_sys::Array::from(&rows))
        .into_iter()
        .flat_map(|rows| rows.iter().collect::<Vec<_>>())
        .filter_map(|row| Some((js::get(&row, "createdAt").as_f64().unwrap_or(0.0), preset(&row)?)))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, preset)| preset).collect()
}

async fn write(act: impl FnOnce(&IdbObjectStore) -> bool) {
    let Some(db) = open().await else { return };
    if let Some((transaction, store)) = store(&db, IdbTransactionMode::Readwrite)
        && act(&store)
    {
        let done = Promise::new(&mut |resolve, reject| {
            transaction.set_oncomplete(Some(&resolve));
            transaction.set_onerror(Some(&reject));
            transaction.set_onabort(Some(&reject));
        });
        let _ = JsFuture::from(done).await;
    }
    db.close();
}

pub async fn save(preset: &Preset, created: f64) {
    let record = js::object(&[
        ("id", preset.id.as_str().into()),
        ("name", preset.name.as_str().into()),
        ("side", (preset.side as f64).into()),
        ("source", js::bytes(&preset.source)),
        ("assignments", js::bytes(&encode_assignments(&preset.assignments))),
        ("createdAt", created.into()),
    ]);
    write(move |store| store.put(&record).is_ok()).await;
}

pub async fn remove(id: &str) {
    let id = JsValue::from_str(id);
    write(move |store| store.delete(&id).is_ok()).await;
}
