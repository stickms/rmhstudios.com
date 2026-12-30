//! /share (`pages/share.rs`): what was shared, from the address or from the store the service worker staged it in
//! (`lib/share/share-target.ts`, `public/sw-share-target.js`), put into the composer.

use js_sys::{Array, Date, Object, Reflect};
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Cache, CacheStorage, File, Response, Url};

use super::{listen, stay};

const CACHE: &str = "share-target-v1";
const PREFIX: &str = "/__share-target/";
const TTL_MS: f64 = 5.0 * 60.0 * 1000.0;
const MAX_FILES: u32 = 4;

pub fn attach() {
    if document().query_selector("[data-share]").ok().flatten().is_none() {
        return;
    }
    listen(&document(), "rmh:composed-closed", false, |_| stay::go("/"));
    spawn_local(async {
        let address = window().location().href().ok().and_then(|at| Url::new(&at).ok());
        let Some(params) = address.map(|at| at.search_params()) else { return };
        let get = |name: &str| params.get(name).unwrap_or_default();
        let (mut title, mut text, mut url, mut files) = (get("title"), get("text"), get("url"), Array::new());
        let pending = get("pending");
        if !pending.is_empty()
            && let Some(shared) = consume(&pending).await
        {
            title = shared.title;
            text = shared.text;
            url = shared.url;
            files = shared.files;
        }
        let detail = Object::new();
        let _ = Reflect::set(&detail, &"content".into(), &draft(&title, &text, &url).into());
        let _ = Reflect::set(&detail, &"files".into(), &files);
        let init = web_sys::CustomEventInit::new();
        init.set_detail(&detail);
        if let Ok(event) = web_sys::CustomEvent::new_with_event_init_dict("rmh:compose", &init) {
            let _ = document().dispatch_event(&event);
        }
    });
}

/// `buildShareDraft`: the three fields as one post, a link given twice kept once, at most 500 UTF-16 units.
fn draft(title: &str, text: &str, url: &str) -> String {
    let (t, x, u) = (title.trim(), text.trim(), url.trim());
    let mut parts = Vec::new();
    if !t.is_empty() && t != x {
        parts.push(t);
    }
    if !x.is_empty() {
        parts.push(x);
    }
    if !u.is_empty() && !x.contains(u) {
        parts.push(u);
    }
    let whole = parts.join("\n\n");
    let mut units = 0;
    whole
        .trim()
        .chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= 500
        })
        .collect()
}

struct Shared {
    title: String,
    text: String,
    url: String,
    files: Array,
}

fn storage() -> Option<CacheStorage> {
    Reflect::get(&window(), &"caches".into()).ok().filter(|c| c.is_object()).map(JsCast::unchecked_into)
}

async fn matched(cache: &Cache, key: &str) -> Option<Response> {
    let found = JsFuture::from(cache.match_with_str(key)).await.ok()?;
    found.dyn_into::<Response>().ok()
}

/// Reads a staged share once: it is deleted as it is read.
async fn consume(id: &str) -> Option<Shared> {
    let cache: Cache = JsFuture::from(storage()?.open(CACHE)).await.ok()?.unchecked_into();
    let key = [PREFIX, &String::from(js_sys::encode_uri_component(id))].concat();
    let manifest = matched(&cache, &key).await?;
    let manifest = JsFuture::from(manifest.json().ok()?).await.ok()?;
    let field = |of: &JsValue, name: &str| Reflect::get(of, &name.into()).unwrap_or(JsValue::UNDEFINED);
    let string = |name: &str| field(&manifest, name).as_string().unwrap_or_default();
    let metas: Array = field(&manifest, "files").dyn_into().unwrap_or_default();
    let count = metas.length().min(MAX_FILES);
    let fresh = field(&manifest, "stagedAt").as_f64().is_some_and(|at| (Date::now() - at).abs() < TTL_MS);
    let files = Array::new();
    if fresh {
        for at in 0..count {
            let meta = metas.get(at);
            let kind = field(&meta, "type").as_string().unwrap_or_default();
            if !kind.starts_with("image/") && !kind.starts_with("video/") {
                continue;
            }
            let Some(found) = matched(&cache, &format!("{key}/f/{at}")).await else { continue };
            let Some(blob) = found.blob().ok() else { continue };
            let Ok(blob) = JsFuture::from(blob).await else { continue };
            let name = field(&meta, "name").as_string().filter(|n| !n.is_empty()).unwrap_or(format!("shared-{at}"));
            let options = web_sys::FilePropertyBag::new();
            options.set_type(&kind);
            if let Ok(file) = File::new_with_blob_sequence_and_options(&Array::of1(&blob), &name, &options) {
                files.push(&file);
            }
        }
    }
    let _ = cache.delete_with_str(&key);
    for at in 0..count {
        let _ = cache.delete_with_str(&format!("{key}/f/{at}"));
    }
    fresh.then(|| Shared { title: string("title"), text: string("text"), url: string("url"), files })
}
