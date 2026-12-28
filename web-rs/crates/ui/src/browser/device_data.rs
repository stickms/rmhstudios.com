//! Clearing what this browser keeps of a member's (`lib/device-data/clear.ts`, `inspect.ts`), for one who asked for
//! that on sign-out. The lists are `pure::device_data`.

use js_sys::{Array, Promise};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{IdbDatabase, IdbRequest, IdbTransactionMode, Storage};

use crate::calc::device_data::{DATABASES, DRAFTS, STUDIO, is_draft_key, is_personal_key};

/// Work that exists only on this device.
#[derive(Clone, Copy, Default)]
pub struct Unsent {
    pub projects: usize,
    pub samples: usize,
    pub drafts: usize,
}

impl Unsent {
    pub fn any(self) -> bool {
        self.projects + self.samples + self.drafts > 0
    }
}

pub fn clears_on_sign_out() -> bool {
    super::storage::read("rmh-device-clear-on-sign-out").as_deref() == Some("1")
}

/// The request's result, once it has one. `None` if it failed. Listens from the moment of the call, so several can be
/// asked before any is waited for.
fn settled(request: &IdbRequest) -> impl Future<Output = Option<JsValue>> + use<> {
    let promise = Promise::new(&mut |resolve, reject| {
        request.set_onsuccess(Some(&resolve));
        request.set_onerror(Some(&reject));
        // A delete another tab holds up is finished by the browser later: do not wait for it.
        if let Some(open) = request.dyn_ref::<web_sys::IdbOpenDbRequest>() {
            open.set_onblocked(Some(&resolve));
        }
    });
    let (waited, request) = (JsFuture::from(promise), request.clone());
    async move {
        waited.await.ok()?;
        request.result().ok().or(Some(JsValue::UNDEFINED))
    }
}

fn factory() -> Option<web_sys::IdbFactory> {
    window().indexed_db().ok().flatten()
}

/// The names of the databases there are, so that counting does not create one.
async fn existing() -> Vec<String> {
    let Some(factory) = factory() else { return Vec::new() };
    let list = js_sys::Reflect::get(&factory, &"databases".into()).ok();
    let Some(list) = list.and_then(|f| f.dyn_into::<js_sys::Function>().ok()) else { return Vec::new() };
    let Ok(promise) = list.call0(&factory) else { return Vec::new() };
    let Ok(found) = JsFuture::from(promise.unchecked_into::<Promise>()).await else { return Vec::new() };
    found
        .unchecked_into::<Array>()
        .iter()
        .filter_map(|d| js_sys::Reflect::get(&d, &"name".into()).ok()?.as_string())
        .collect()
}

/// How many records each of `stores` holds in the database.
async fn count<const N: usize>(name: &str, stores: [&str; N]) -> [usize; N] {
    let mut counts = [0; N];
    if !existing().await.iter().any(|n| n == name) {
        return counts;
    }
    let Some(request) = factory().and_then(|f| f.open(name).ok()) else { return counts };
    let Some(db) = settled(&request).await.and_then(|db| db.dyn_into::<IdbDatabase>().ok()) else { return counts };
    for (store, counted) in stores.iter().zip(&mut counts) {
        if !db.object_store_names().contains(store) {
            continue;
        }
        let asked = db
            .transaction_with_str_and_mode(store, IdbTransactionMode::Readonly)
            .and_then(|tx| tx.object_store(store))
            .and_then(|os| os.count());
        if let Ok(asked) = asked {
            *counted = settled(&asked).await.and_then(|n| n.as_f64()).unwrap_or_default() as usize;
        }
    }
    db.close();
    counts
}

fn areas() -> impl Iterator<Item = Storage> {
    let window = window();
    [window.local_storage(), window.session_storage()].into_iter().filter_map(|s| s.ok().flatten())
}

fn keys(storage: &Storage, wanted: fn(&str) -> bool) -> Vec<String> {
    let length = storage.length().unwrap_or_default();
    (0..length).filter_map(|i| storage.key(i).ok().flatten()).filter(|key| wanted(key)).collect()
}

pub async fn unsent() -> Unsent {
    let [projects, samples] = count(STUDIO.0, STUDIO.1).await;
    let [drafts] = count(DRAFTS.0, DRAFTS.1).await;
    let written: usize = areas().map(|storage| keys(&storage, is_draft_key).len()).sum();
    Unsent { projects, samples, drafts: drafts + written }
}

/// Clears everything personal; the work that exists only here too if the member said to delete it.
pub async fn clear(include_unsent: bool) {
    for storage in areas() {
        let mut gone = keys(&storage, is_personal_key);
        if include_unsent {
            gone.extend(keys(&storage, is_draft_key));
        }
        for key in gone {
            let _ = storage.remove_item(&key);
        }
    }
    let Some(factory) = factory() else { return };
    let unsent = [STUDIO.0, DRAFTS.0];
    let names = DATABASES.iter().chain(include_unsent.then_some(&unsent).into_iter().flatten());
    // Asked for all at once, then waited for.
    let asked: Vec<_> = names.filter_map(|name| Some(settled(&factory.delete_database(name).ok()?.into()))).collect();
    for done in asked {
        done.await;
    }
}
