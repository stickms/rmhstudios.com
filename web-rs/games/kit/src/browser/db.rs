//! The device's database (IndexedDB), as much of it as a game's saves want: one store, read or written in one
//! transaction. It is opened for each and closed after, as the React games do, so both can have it open.

use js_sys::{JSON, Promise, Uint8Array};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{IdbDatabase, IdbTransaction, IdbTransactionMode};

use super::dom::window;
use crate::cx::{Kept, Query, Store};

pub(crate) fn run<M: 'static>(at: Store, query: Query<M>, send: Box<dyn FnOnce(M)>) {
    spawn_local(async move {
        match query {
            Query::Read { keys, then } => send(then(read(at, &keys).await.ok())),
            Query::Write { entries, then } => {
                let written = write(at, &entries).await.is_ok();
                if let Some(then) = then {
                    send(then(written));
                }
            }
        }
    });
}

async fn open(at: Store) -> Result<IdbDatabase, JsValue> {
    let factory = window().indexed_db()?.ok_or(JsValue::NULL)?;
    let request = factory.open_with_u32(at.database, 1)?;
    let making = request.clone();
    let upgrade = Closure::once_into_js(move || {
        if let Ok(made) = making.result() {
            let _ = made.unchecked_into::<IdbDatabase>().create_object_store(at.store);
        }
    });
    request.set_onupgradeneeded(Some(upgrade.unchecked_ref()));
    let done = Promise::new(&mut |resolve, reject| {
        request.set_onsuccess(Some(&resolve));
        request.set_onerror(Some(&reject));
    });
    JsFuture::from(done).await?;
    Ok(request.result()?.unchecked_into())
}

async fn finished(transaction: &IdbTransaction) -> Result<(), JsValue> {
    let done = Promise::new(&mut |resolve, reject| {
        transaction.set_oncomplete(Some(&resolve));
        transaction.set_onerror(Some(&reject));
        transaction.set_onabort(Some(&reject));
    });
    JsFuture::from(done).await.map(drop)
}

async fn read(at: Store, keys: &[String]) -> Result<Vec<Option<Kept>>, JsValue> {
    let database = open(at).await?;
    let transaction = database.transaction_with_str(at.store)?;
    let store = transaction.object_store(at.store)?;
    let asked = keys.iter().map(|key| store.get(&JsValue::from_str(key))).collect::<Result<Vec<_>, _>>()?;
    finished(&transaction).await?;
    let found = asked.iter().map(|request| Ok(kept(&request.result()?))).collect();
    database.close();
    found
}

fn kept(value: &JsValue) -> Option<Kept> {
    if value.is_undefined() {
        return None;
    }
    if let Some(bytes) = value.dyn_ref::<Uint8Array>() {
        return Some(Kept::Bytes(bytes.to_vec()));
    }
    JSON::stringify(value).ok().map(|text| Kept::Json(text.into()))
}

async fn write(at: Store, entries: &[(String, Kept)]) -> Result<(), JsValue> {
    let database = open(at).await?;
    let transaction = database.transaction_with_str_and_mode(at.store, IdbTransactionMode::Readwrite)?;
    let store = transaction.object_store(at.store)?;
    for (key, value) in entries {
        let value = match value {
            Kept::Bytes(bytes) => Uint8Array::from(bytes.as_slice()).into(),
            Kept::Json(text) => JSON::parse(text)?,
        };
        store.put_with_key(&value, &JsValue::from_str(key))?;
    }
    finished(&transaction).await?;
    database.close();
    Ok(())
}
