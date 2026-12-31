//! The two databases of the reader, as the `idb` calls of the TypeScript open them.

use wasm_bindgen::{JsCast, JsValue};

use super::js::{self, Res};

/// An `IDBRequest`'s answer.
async fn done(request: &JsValue) -> Res {
    let (promise, resolve) = js::gate();
    let answer = |ok: bool| {
        let (request, resolve) = (request.clone(), resolve.clone());
        js::function(move |_| {
            let _ = resolve.call1(&JsValue::NULL, &JsValue::from_bool(ok && !request.is_undefined()));
            JsValue::UNDEFINED
        })
    };
    js::set(request, "onsuccess", answer(true));
    js::set(request, "onerror", answer(false));
    if js::wait(promise.into()).await?.is_truthy() {
        Ok(js::get(request, "result"))
    } else {
        Err(js::get(request, "error"))
    }
}

/// Opens version 1 of `name`, making `store` (keyed by `slug`) and its indexes the first time.
pub async fn open(name: &str, store: &'static str, index: Option<&'static str>) -> Res {
    let factory = js::get(leptos::prelude::window().unchecked_ref(), "indexedDB");
    let request = js::call(&factory, "open", &[name.into(), 1.into()])?;
    let upgrading = request.clone();
    js::set(
        &request,
        "onupgradeneeded",
        js::function(move |_| {
            let db = js::get(&upgrading, "result");
            let names = js::get(&db, "objectStoreNames");
            if !js::call(&names, "contains", &[store.into()]).is_ok_and(|has| has.is_truthy()) {
                let keyed = js::object(&[("keyPath", "slug".into())]);
                if let Ok(made) = js::call(&db, "createObjectStore", &[store.into(), keyed])
                    && let Some(index) = index
                {
                    let _ = js::call(&made, "createIndex", &[index.into(), index.into()]);
                }
            }
            JsValue::UNDEFINED
        }),
    );
    let db = done(&request).await?;
    // Clearing this device deletes the database: let it go instead of holding the delete.
    let held = db.clone();
    js::set(
        &db,
        "onversionchange",
        js::function(move |_| {
            let _ = js::call(&held, "close", &[]);
            JsValue::UNDEFINED
        }),
    );
    Ok(db)
}

fn table(db: &JsValue, store: &str, mode: &str) -> Res {
    let transaction = js::call(db, "transaction", &[store.into(), mode.into()])?;
    js::call(&transaction, "objectStore", &[store.into()])
}

pub async fn read(db: &JsValue, store: &str, key: &str) -> Res {
    done(&js::call(&table(db, store, "readonly")?, "get", &[key.into()])?).await
}

pub async fn put(db: &JsValue, store: &str, value: &JsValue) -> Res {
    done(&js::call(&table(db, store, "readwrite")?, "put", std::slice::from_ref(value))?).await
}

/// Deletes all but the newest `keep` rows by `index`.
pub async fn trim(db: &JsValue, store: &str, index: &str, keep: u32) -> Res<()> {
    let by = js::call(&table(db, store, "readonly")?, "index", &[index.into()])?;
    let keys = js_sys::Array::from(&done(&js::call(&by, "getAllKeys", &[])?).await?);
    for at in 0..keys.length().saturating_sub(keep) {
        done(&js::call(&table(db, store, "readwrite")?, "delete", &[keys.get(at)])?).await?;
    }
    Ok(())
}
