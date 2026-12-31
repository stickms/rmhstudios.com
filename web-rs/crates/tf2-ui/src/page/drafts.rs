//! The HUD drafts this browser keeps, where the React editor keeps them (`lib/tf2-hud/local-drafts.ts`): either opens
//! what the other wrote. Where nothing can be kept, nothing is, and the editor goes on.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Array, Uint8Array};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{IdbDatabase, IdbObjectStore, IdbOpenDbRequest, IdbRequest, IdbTransactionMode};

use tf2_hud::drafts::{DATABASE, DATABASE_VERSION, DRAFTS, Draft, GAME_FILES, Summary, newest_first, summary};

use super::window;

#[derive(Clone, Copy)]
enum Store {
    Drafts,
    /// Files of the game the reader gave: fonts, textures, languages.
    Assets,
}

impl Store {
    fn name(self) -> &'static str {
        match self {
            Self::Drafts => DRAFTS,
            Self::Assets => GAME_FILES,
        }
    }
}

/// Waits for what is asked. An error is none.
async fn answer(request: &IdbRequest) -> Option<JsValue> {
    let waiting = js_sys::Promise::new(&mut |done, failed| {
        request.set_onsuccess(Some(&done));
        request.set_onerror(Some(&failed));
    });
    JsFuture::from(waiting).await.ok()?;
    request.result().ok()
}

async fn open() -> Option<IdbDatabase> {
    let request: IdbOpenDbRequest = window().indexed_db().ok()??.open_with_u32(DATABASE, DATABASE_VERSION).ok()?;
    let made = request.clone();
    let make = Closure::once(move || {
        let Some(base) = made.result().ok().and_then(|base| base.dyn_into::<IdbDatabase>().ok()) else { return };
        let had = base.object_store_names();
        if !had.contains(Store::Drafts.name()) {
            let options = web_sys::IdbObjectStoreParameters::new();
            options.set_key_path(&"id".into());
            let _ = base.create_object_store_with_optional_parameters(Store::Drafts.name(), &options);
        }
        if !had.contains(Store::Assets.name()) {
            let _ = base.create_object_store(Store::Assets.name());
        }
    });
    request.set_onupgradeneeded(Some(make.as_ref().unchecked_ref()));
    answer(&request).await?.dyn_into().ok()
}

/// Asks the store something and waits until it is done for good.
async fn ask(store: Store, writes: bool, what: impl FnOnce(&IdbObjectStore) -> Option<IdbRequest>) -> Option<JsValue> {
    let base = open().await?;
    let mode = if writes { IdbTransactionMode::Readwrite } else { IdbTransactionMode::Readonly };
    let found = async {
        let whole = base.transaction_with_str_and_mode(store.name(), mode).ok()?;
        let request = what(&whole.object_store(store.name()).ok()?)?;
        let done = js_sys::Promise::new(&mut |done, failed| {
            whole.set_oncomplete(Some(&done));
            whole.set_onerror(Some(&failed));
            whole.set_onabort(Some(&failed));
        });
        JsFuture::from(done).await.ok()?;
        request.result().ok()
    }
    .await;
    base.close();
    found
}

/// The newest first.
pub async fn list() -> Vec<Summary> {
    let Some(all) = ask(Store::Drafts, false, |store| store.get_all().ok()).await else { return Vec::new() };
    let Ok(all) = all.dyn_into::<Array>() else { return Vec::new() };
    let mut kept: Vec<Summary> = all.iter().filter_map(|draft| summary(&draft)).collect();
    kit::js::sort_by(&mut kept, newest_first);
    kept
}

pub async fn delete(id: &str) {
    ask(Store::Drafts, true, |store| store.delete(&id.into()).ok()).await;
}

pub async fn save(draft: &Draft) -> bool {
    ask(Store::Drafts, true, |store| store.put(&draft.to_record()).ok()).await.is_some()
}

pub async fn load(id: &str) -> Option<Draft> {
    Draft::from_record(&ask(Store::Drafts, false, |store| store.get(&id.into()).ok()).await?)
}

/// The files of the game the reader gave.
pub async fn assets() -> Vec<(String, Vec<u8>)> {
    let names = Rc::new(RefCell::new(None));
    let asked = names.clone();
    let all = ask(Store::Assets, false, move |store| {
        asked.replace(store.get_all_keys().ok());
        store.get_all().ok()
    })
    .await;
    let names = names.take().and_then(|names| names.result().ok()).and_then(|names| names.dyn_into::<Array>().ok());
    let (Some(all), Some(names)) = (all.and_then(|all| all.dyn_into::<Array>().ok()), names) else { return Vec::new() };
    names
        .iter()
        .zip(all.iter())
        .filter_map(|(name, bytes)| Some((name.as_string()?, bytes.dyn_ref::<Uint8Array>()?.to_vec())))
        .collect()
}

/// Puts other files in the place of those kept.
pub async fn save_assets(files: &[(String, Vec<u8>)]) -> bool {
    ask(Store::Assets, true, |store| {
        let mut last = store.clear().ok()?;
        for (path, bytes) in files {
            last = store.put_with_key(&Uint8Array::from(bytes.as_slice()), &path.into()).ok()?;
        }
        Some(last)
    })
    .await
    .is_some()
}
