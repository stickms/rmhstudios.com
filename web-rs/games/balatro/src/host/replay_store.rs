//! My Replays in IndexedDB (`idbReplayStore` in `replay/store.ts`): the same database, store, key path and record
//! shapes, so each client opens the other's replays. Every failure degrades to "no replays".

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Array, Function, Promise};
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::spawn_local;

use super::js::{self, call, get, object};
use crate::mp::replay::log::replay_limits::KEEP_MATCHES;
use crate::mp::replay::store::*;
use crate::mp::value::Value;

/// The connection, opened once; cleared when opening failed so that a later call tries again.
type Db = Rc<RefCell<Option<Promise>>>;

pub struct IdbReplayStore {
    db: Db,
}

/// None where IndexedDB is unavailable.
pub fn idb_replay_store() -> Option<IdbReplayStore> {
    js::path(&["indexedDB"]).is_object().then(|| IdbReplayStore { db: Db::default() })
}

fn open(db: &Db) -> Promise {
    if let Some(open) = db.borrow().as_ref() {
        return open.clone();
    }
    let db_of = db.clone();
    let promise = Promise::new(&mut |done: Function, failed: Function| {
        let asked = call(&js::path(&["indexedDB"]), "open", &[&REPLAY_DB.into(), &1.into()]);
        let Ok(asked) = asked else {
            drop(failed.call0(&JsValue::NULL));
            return;
        };
        let of = asked.clone();
        js::set(
            &asked,
            "onupgradeneeded",
            &js::func1(move |_| {
                let db = get(&of, "result");
                let has = call(&get(&db, "objectStoreNames"), "contains", &[&REPLAY_STORE.into()]);
                if !has.is_ok_and(|v| v.is_truthy()) {
                    let options = object(&[("keyPath", "id".into())]);
                    let _ = call(&db, "createObjectStore", &[&REPLAY_STORE.into(), &options]);
                }
            }),
        );
        let of = asked.clone();
        js::set(&asked, "onsuccess", &js::func1(move |_| drop(done.call1(&JsValue::NULL, &get(&of, "result")))));
        let db_of = db_of.clone();
        js::set(
            &asked,
            "onerror",
            &js::func1(move |_| {
                db_of.borrow_mut().take();
                drop(failed.call0(&JsValue::NULL));
            }),
        );
    });
    db.borrow_mut().replace(promise.clone());
    promise
}

async fn store(db: &Db, mode: &str) -> Result<JsValue, JsValue> {
    let db = js::wait(open(db).into()).await?;
    let tx = call(&db, "transaction", &[&REPLAY_STORE.into(), &mode.into()])?;
    call(&tx, "objectStore", &[&REPLAY_STORE.into()])
}

/// A request of IndexedDB as a promise of its result.
fn request(asked: JsValue) -> Promise {
    Promise::new(&mut |done: Function, failed: Function| {
        let of = asked.clone();
        js::set(&asked, "onsuccess", &js::func1(move |_| drop(done.call1(&JsValue::NULL, &get(&of, "result")))));
        js::set(&asked, "onerror", &js::func1(move |_| drop(failed.call0(&JsValue::NULL))));
    })
}

fn record_of(row: &JsValue) -> Option<ReplayRecord> {
    let text = call(&js::path(&["JSON"]), "stringify", &[row]).ok()?.as_string()?;
    record_from_value(&Value::parse(&text)?)
}

/// Drops the rows past retention and the damaged ones. Run inside the request's own event, while the transaction lives.
fn prune(store: &JsValue, rows: &JsValue) {
    let mut valid = Vec::new();
    let delete = |id: &JsValue| {
        let _ = call(store, "delete", &[id]);
    };
    for row in Array::from(rows).iter() {
        match record_of(&row) {
            Some(mut r) => {
                // Only what retention sorts by is kept.
                r.logs.clear();
                valid.push(r);
            }
            None => {
                let id = get(&row, "id");
                if id.is_string() {
                    delete(&id);
                }
            }
        }
    }
    for id in over_retention(&valid, KEEP_MATCHES) {
        delete(&id.into());
    }
}

async fn put(db: Db, text: String) -> Result<(), JsValue> {
    let store = store(&db, "readwrite").await?;
    let value = call(&js::path(&["JSON"]), "parse", &[&text.into()])?;
    call(&store, "put", &[&value])?;
    let all = call(&store, "getAll", &[])?;
    let (of, asked) = (store.clone(), all.clone());
    js::set(&all, "onsuccess", &js::func1(move |_| prune(&of, &get(&asked, "result"))));
    Ok(())
}

impl ReplayStore for IdbReplayStore {
    fn put(&self, rec: ReplayRecord) {
        let (db, text) = (self.db.clone(), record_to_value(&rec).to_json());
        spawn_local(async move {
            // Storage full or blocked: the replay is simply not kept.
            let _ = put(db, text).await;
        });
    }

    fn get(&self, id: &str, done: Box<dyn FnOnce(Option<ReplayRecord>)>) {
        let (db, id) = (self.db.clone(), id.to_owned());
        spawn_local(async move {
            let row = async {
                let store = store(&db, "readonly").await?;
                js::wait(request(call(&store, "get", &[&id.into()])?).into()).await
            }
            .await;
            done(row.ok().and_then(|row| record_of(&row)));
        });
    }

    fn list(&self, done: Box<dyn FnOnce(Vec<ReplayListEntry>)>) {
        let db = self.db.clone();
        spawn_local(async move {
            let rows = async {
                let store = store(&db, "readonly").await?;
                js::wait(request(call(&store, "getAll", &[])?).into()).await
            }
            .await;
            let mut all: Vec<ReplayRecord> =
                rows.map(|rows| Array::from(&rows).iter().filter_map(|r| record_of(&r)).collect()).unwrap_or_default();
            sort_newest(&mut all);
            done(all.iter().take(KEEP_MATCHES).map(list_entry).collect());
        });
    }

    fn delete(&self, id: &str) {
        let (db, id) = (self.db.clone(), id.to_owned());
        spawn_local(async move {
            let Ok(store) = store(&db, "readwrite").await else { return };
            let _ = call(&store, "delete", &[&id.into()]);
        });
    }
}
