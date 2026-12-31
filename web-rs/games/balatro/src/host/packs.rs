//! A pack's bytes: from IndexedDB (`rmh-balatro`, store `packs`), else downloaded, checked against its sha-256 and
//! kept. The files stay in script's memory: they go from here into Emscripten's filesystem.

use js_sys::{Array, Function, Promise, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};

use super::js::{self, call, get, object};
use crate::engine::pack::{CACHE_DB, CACHE_STORE, PACK_BASE, PackInfo};
use crate::engine::zip;

/// What failed, with the answer's status when it was an answer (`PackError`; 0 for bytes that are wrong).
#[derive(Debug)]
pub struct PackError {
    pub status: u16,
}

impl From<JsValue> for PackError {
    fn from(_: JsValue) -> Self {
        Self { status: 0 }
    }
}

/// A request of IndexedDB as a promise of its result.
fn request(request: &JsValue) -> Promise {
    let request = request.clone();
    Promise::new(&mut |done: Function, failed: Function| {
        let of = request.clone();
        js::set(&request, "onsuccess", &js::func1(move |_| drop(done.call1(&JsValue::NULL, &get(&of, "result")))));
        js::set(&request, "onerror", &js::func1(move |_| drop(failed.call0(&JsValue::NULL))));
    })
}

async fn open_cache() -> Result<JsValue, JsValue> {
    let asked = call(&js::path(&["indexedDB"]), "open", &[&CACHE_DB.into(), &2.into()])?;
    let upgrade = asked.clone();
    js::set(
        &asked,
        "onupgradeneeded",
        &js::func1(move |_| {
            let db = get(&upgrade, "result");
            let has = |name: &str| {
                call(&get(&db, "objectStoreNames"), "contains", &[&name.into()]).is_ok_and(|v| v.is_truthy())
            };
            // v1 held a player-supplied copy of the game; superseded by the packs.
            if has("source") {
                let _ = call(&db, "deleteObjectStore", &[&"source".into()]);
            }
            if !has(CACHE_STORE) {
                let _ = call(&db, "createObjectStore", &[&CACHE_STORE.into()]);
            }
        }),
    );
    js::wait(request(&asked).into()).await
}

async fn cache_get(key: &str) -> Option<Uint8Array> {
    let db = open_cache().await.ok()?;
    let got = async {
        let tx = call(&db, "transaction", &[&CACHE_STORE.into()])?;
        let store = call(&tx, "objectStore", &[&CACHE_STORE.into()])?;
        let asked = call(&store, "get", &[&key.into()])?;
        js::wait(request(&asked).into()).await
    }
    .await;
    let _ = call(&db, "close", &[]);
    got.ok()?.dyn_into().ok()
}

/// Stores one pack and drops any other version of the same kind.
async fn cache_put(kind: &'static str, key: String, bytes: Uint8Array) {
    let storage = js::path(&["navigator", "storage"]);
    if storage.is_object() {
        let _ = call(&storage, "persist", &[]);
    }
    let Ok(db) = open_cache().await else { return };
    let put = async {
        let tx = call(&db, "transaction", &[&CACHE_STORE.into(), &"readwrite".into()])?;
        let store = call(&tx, "objectStore", &[&CACHE_STORE.into()])?;
        let keys = call(&store, "getAllKeys", &[])?;
        let (of, asked, key) = (store.clone(), keys.clone(), key.clone());
        js::set(
            &keys,
            "onsuccess",
            &js::func1(move |_| {
                let prefix = [kind, "-"].concat();
                for old in Array::from(&get(&asked, "result")).iter() {
                    if old.as_string().is_some_and(|k| k.starts_with(&prefix) && k != key) {
                        let _ = call(&of, "delete", &[&old]);
                    }
                }
                let _ = call(&of, "put", &[&bytes, &key.as_str().into()]);
            }),
        );
        let done = Promise::new(&mut |done: Function, _| {
            js::set(&tx, "oncomplete", &done);
            js::set(&tx, "onerror", &done);
        });
        js::wait(done.into()).await
    }
    .await;
    // Private mode or quota: the HTTP cache still has it.
    drop(put);
    let _ = call(&db, "close", &[]);
}

async fn sha256_hex(bytes: &Uint8Array) -> Result<String, JsValue> {
    let subtle = js::path(&["crypto", "subtle"]);
    let digest = js::wait(call(&subtle, "digest", &[&"SHA-256".into(), bytes])?).await?;
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for b in Uint8Array::new(&digest).to_vec() {
        out.push(char::from(HEX[usize::from(b >> 4)]));
        out.push(char::from(HEX[usize::from(b & 15)]));
    }
    Ok(out)
}

/// One pack's bytes. `kind` is `core`, `audio`, `mp` or `release`.
pub async fn load_pack(kind: &'static str, info: &PackInfo, progress: &dyn Fn(f64)) -> Result<Uint8Array, PackError> {
    if let Some(cached) = cache_get(&info.file).await
        && f64::from(cached.length()) == info.bytes
    {
        progress(1.0);
        return Ok(cached);
    }
    let address = [PACK_BASE, &info.file].concat();
    let options = object(&[("credentials", "same-origin".into())]);
    let res = js::wait(call(&js::window(), "fetch", &[&address.into(), &options])?).await?;
    let status = get(&res, "status").as_f64().unwrap_or(0.0) as u16;
    let body = get(&res, "body");
    if !get(&res, "ok").is_truthy() || !body.is_object() {
        return Err(PackError { status });
    }
    let total = info.bytes as u32;
    let out = Uint8Array::new_with_length(total);
    let reader = call(&body, "getReader", &[])?;
    let mut at = 0_u32;
    loop {
        let part = js::wait(call(&reader, "read", &[])?).await?;
        if get(&part, "done").is_truthy() {
            break;
        }
        let value: Uint8Array = get(&part, "value").dyn_into()?;
        let end = at.checked_add(value.length()).filter(|&end| end <= total).ok_or(PackError { status: 0 })?;
        out.set(&value, at);
        at = end;
        progress(f64::from(at) / info.bytes);
    }
    if at != total || sha256_hex(&out).await? != info.sha256 {
        return Err(PackError { status: 0 });
    }
    wasm_bindgen_futures::spawn_local(cache_put(kind, info.file.clone(), out.clone()));
    Ok(out)
}

async fn inflate_raw(data: &Uint8Array) -> Result<Uint8Array, JsValue> {
    let parts = Array::of1(data);
    let blob = js::make("Blob", &[&parts])?;
    let inflate = js::make("DecompressionStream", &[&"deflate-raw".into()])?;
    let stream = call(&call(&blob, "stream", &[])?, "pipeThrough", &[&inflate])?;
    let response = js::make("Response", &[&stream])?;
    let buffer = js::wait(call(&response, "arrayBuffer", &[])?).await?;
    Ok(Uint8Array::new(&buffer))
}

/// The uncompressed contents of one entry. `bytes` and `all` are the same zip, in Rust's memory and script's.
pub async fn extract(bytes: &[u8], all: &Uint8Array, entry: &zip::Entry) -> Result<Uint8Array, JsValue> {
    let range = zip::data_range(bytes, entry).map_err(|_| JsValue::from_str("corrupt-zip"))?;
    let data = all.subarray(range.start as u32, range.end as u32);
    match entry.method {
        0 => Ok(data),
        8 => inflate_raw(&data).await,
        _ => Err("unsupported-zip-method".into()),
    }
}

pub type Files = Vec<(String, Uint8Array)>;

/// Every file of a pack, inflated 32 at a time off the main thread.
pub async fn unpack(all: &Uint8Array, progress: &dyn Fn(f64)) -> Result<Files, PackError> {
    let bytes = all.to_vec();
    let archive = zip::read_zip(&bytes).map_err(|_| PackError { status: 0 })?;
    let entries: Vec<&zip::Entry> = archive.entries.iter().filter(|e| !e.name.ends_with('/')).collect();
    let mut files = Vec::with_capacity(entries.len());
    let mut done = 0;
    for batch in entries.chunks(32) {
        // All begun at once, then waited for in order.
        let begun: Vec<_> = batch.iter().map(|entry| begin(&bytes, all, entry)).collect();
        for (entry, one) in batch.iter().zip(begun) {
            files.push((entry.name.clone(), Uint8Array::new(&js::wait(one?.into()).await?)));
        }
        done += batch.len();
        progress(f64::min(1.0, done as f64 / entries.len() as f64));
    }
    Ok(files)
}

fn begin(bytes: &[u8], all: &Uint8Array, entry: &zip::Entry) -> Result<Promise, PackError> {
    let range = zip::data_range(bytes, entry).map_err(|_| PackError { status: 0 })?;
    let data = all.subarray(range.start as u32, range.end as u32);
    match entry.method {
        0 => Ok(Promise::resolve(&JsValue::from(data))),
        8 => Ok(wasm_bindgen_futures::future_to_promise(async move { inflate_raw(&data).await.map(Into::into) })),
        _ => Err(PackError { status: 0 }),
    }
}
