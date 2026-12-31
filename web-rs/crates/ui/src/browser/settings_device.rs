//! /settings/device (`pages/settings_device.rs`): reading what this browser keeps of the site's and clearing it
//! (`lib/device-data/inspect.ts`, `clear.ts`). Nothing found here is sent anywhere. It is read once, and again after a
//! clear.

use js_sys::{Array, Function, Object, Promise, Reflect};
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, Event, IdbDatabase, IdbRequest, IdbTransactionMode, Storage};

use super::dom::{all, find, set_attr};
use super::{listen, storage};
use crate::i18n::use_t;
use crate::islands::dialogs::{Confirm, confirm};
use crate::islands::toast;

const SIGN_OUT: &str = "rmh-device-clear-on-sign-out";
/// The stores whose bytes are the point (`SIZED_IDS`).
const SIZED: [&str; 2] = ["studio", "library-reader"];

/// A store as its row says it.
#[derive(Clone)]
struct Store {
    row: Element,
    id: String,
    kind: String,
    names: Vec<String>,
}

#[derive(Default)]
struct Found {
    present: bool,
    count: usize,
    bytes: Option<f64>,
    /// Records by object store.
    parts: Vec<(String, usize)>,
}

impl Found {
    fn part(&self, name: &str) -> usize {
        self.parts.iter().filter(|(n, _)| n == name).map(|(_, c)| c).sum()
    }
}

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-device]") else { return };
    let held = root.clone();
    listen(&root, "click", false, move |event: Event| {
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Ok(Some(button)) = at.closest("[data-signout]") {
            let on = button.get_attribute("aria-checked").as_deref() != Some("true");
            super::settings::turn_switch(&button, on);
            if on { storage::write(SIGN_OUT, "1") } else { storage::remove(SIGN_OUT) }
        } else if let Ok(Some(button)) = at.closest("[data-clear]") {
            let Ok(Some(row)) = button.closest("[data-store]") else { return };
            clear_one(held.clone(), row);
        } else if at.closest("[data-clear-all]").ok().flatten().is_some() {
            clear_all(held.clone());
        }
    });
    if let Some(switch) = find::<Element>(&root, "[data-signout]") {
        super::settings::turn_switch(&switch, storage::read(SIGN_OUT).as_deref() == Some("1"));
    }
    spawn_local(async move {
        read(&root).await;
    });
}

fn stores(root: &Element) -> Vec<Store> {
    all::<Element>(root, "[data-store]")
        .into_iter()
        .map(|row| {
            let attr = |name: &str| row.get_attribute(name).unwrap_or_default();
            Store {
                id: attr("data-store"),
                kind: attr("data-kind"),
                names: attr("data-names").split(' ').map(str::to_owned).collect(),
                row,
            }
        })
        .collect()
}

/* ── Reading ─────────────────────────────────────────────────────────────── */

fn factory() -> Option<web_sys::IdbFactory> {
    window().indexed_db().ok().flatten()
}

/// The request's result. `None` if it failed, `Some(undefined)` if another tab holds it up.
async fn settled(request: &IdbRequest) -> Option<JsValue> {
    let promise = Promise::new(&mut |resolve, reject| {
        request.set_onsuccess(Some(&resolve));
        request.set_onerror(Some(&reject));
        if let Some(open) = request.dyn_ref::<web_sys::IdbOpenDbRequest>() {
            open.set_onblocked(Some(&resolve));
        }
    });
    JsFuture::from(promise).await.ok()?;
    request.result().ok().or(Some(JsValue::UNDEFINED))
}

async fn databases() -> Vec<String> {
    let Some(factory) = factory() else { return Vec::new() };
    let list = Reflect::get(&factory, &"databases".into()).ok().and_then(|f| f.dyn_into::<Function>().ok());
    let Some(Ok(promise)) = list.map(|f| f.call0(&factory)) else { return Vec::new() };
    let Ok(found) = JsFuture::from(promise.unchecked_into::<Promise>()).await else { return Vec::new() };
    found.unchecked_into::<Array>().iter().filter_map(|d| Reflect::get(&d, &"name".into()).ok()?.as_string()).collect()
}

/// A rough size of a stored value (`approxBytes`).
fn size(value: &JsValue, depth: u8) -> f64 {
    if value.is_null() || value.is_undefined() || depth > 4 {
        return 0.0;
    }
    if let Some(text) = value.as_string() {
        return text.encode_utf16().count() as f64;
    }
    if value.as_f64().is_some() {
        return 8.0;
    }
    if value.as_bool().is_some() {
        return 1.0;
    }
    let number = |name: &str| Reflect::get(value, &name.into()).ok().and_then(|n| n.as_f64());
    if let Some(bytes) = number("byteLength") {
        return bytes;
    }
    if value.dyn_ref::<web_sys::Blob>().is_some() {
        return number("size").unwrap_or_default();
    }
    if value.is_object() {
        return Object::values(value.unchecked_ref()).iter().map(|v| size(&v, depth + 1)).sum();
    }
    0.0
}

async fn database(name: &str, sized: bool, found: &mut Found) {
    let Some(request) = factory().and_then(|f| f.open(name).ok()) else { return };
    let Some(db) = settled(&request).await.and_then(|db| db.dyn_into::<IdbDatabase>().ok()) else { return };
    let names = db.object_store_names();
    for store in (0..names.length()).filter_map(|i| names.get(i)) {
        let os = |store: &str| {
            db.transaction_with_str_and_mode(store, IdbTransactionMode::Readonly).and_then(|tx| tx.object_store(store))
        };
        let Ok(asked) = os(&store).and_then(|os| os.count()) else { continue };
        let count = settled(&asked).await.and_then(|n| n.as_f64()).unwrap_or_default() as usize;
        found.parts.push((store.clone(), count));
        found.count += count;
        if sized
            && count > 0
            && let Ok(asked) = os(&store).and_then(|os| os.get_all())
            && let Some(values) = settled(&asked).await
        {
            let bytes: f64 = values.unchecked_into::<Array>().iter().map(|v| size(&v, 0)).sum();
            *found.bytes.get_or_insert(0.0) += bytes;
        }
    }
    db.close();
}

fn areas() -> impl Iterator<Item = Storage> {
    let window = window();
    [window.local_storage(), window.session_storage()].into_iter().filter_map(|s| s.ok().flatten())
}

/// This line's keys in both stores. A longer name on another line owns a key.
fn keys(store: &Store, all: &[Store]) -> Vec<(Storage, String)> {
    let mut found = Vec::new();
    for area in areas() {
        for i in 0..area.length().unwrap_or_default() {
            let Ok(Some(key)) = area.key(i) else { continue };
            let Some(mine) = store.names.iter().filter(|p| key.starts_with(*p)).map(String::len).max() else {
                continue;
            };
            let owned = all.iter().any(|other| {
                other.id != store.id
                    && other.kind == "localstorage-prefix"
                    && other.names.iter().any(|n| key.starts_with(n) && n.len() > mine)
            });
            if !owned {
                found.push((area.clone(), key));
            }
        }
    }
    found
}

fn caches() -> Option<web_sys::CacheStorage> {
    Reflect::get(&window(), &"caches".into()).ok().filter(|c| c.is_object()).map(JsCast::unchecked_into)
}

async fn cache_names(prefixes: &[String]) -> Vec<String> {
    let Some(caches) = caches() else { return Vec::new() };
    let Ok(found) = JsFuture::from(caches.keys()).await else { return Vec::new() };
    let found: Array = found.unchecked_into();
    found.iter().filter_map(|n| n.as_string()).filter(|n| prefixes.iter().any(|p| n.starts_with(p))).collect()
}

async fn inspect(store: &Store, all: &[Store], dbs: &[String]) -> Found {
    let mut found = Found::default();
    match store.kind.as_str() {
        "indexeddb" => {
            let sized = SIZED.contains(&store.id.as_str());
            for name in store.names.iter().filter(|n| dbs.contains(n)) {
                found.present = true;
                database(name, sized, &mut found).await;
            }
            if sized && found.present {
                found.bytes.get_or_insert(0.0);
            }
        }
        "localstorage-prefix" => {
            found.count = keys(store, all).len();
            found.present = found.count > 0;
        }
        _ => {
            let names = cache_names(&store.names).await;
            found.present = !names.is_empty();
            let Some(caches) = caches() else { return found };
            for name in names {
                let Ok(cache) = JsFuture::from(caches.open(&name)).await else { continue };
                if let Ok(entries) = JsFuture::from(cache.unchecked_into::<web_sys::Cache>().keys()).await {
                    found.count += entries.unchecked_into::<Array>().length() as usize;
                }
            }
        }
    }
    found
}

/* ── What is said ────────────────────────────────────────────────────────── */

fn counted(key: &str, one: &'static str, other: &'static str, n: usize) -> String {
    let said = use_t("device-data").count(key, one, other, n);
    said.replace("{{count}}", &n.to_string())
}

fn size_text(bytes: f64) -> String {
    let (value, unit) = match bytes {
        b if b < 1e3 => (b, "byte"),
        b if b < 1e6 => (b / 1e3, "kilobyte"),
        b if b < 1e9 => (b / 1e6, "megabyte"),
        b => (b / 1e9, "gigabyte"),
    };
    let options = Object::new();
    for (key, value) in [("style", "unit"), ("unit", unit), ("unitDisplay", "short")] {
        let _ = Reflect::set(&options, &key.into(), &value.into());
    }
    let digits = if value < 10.0 { 1 } else { 0 };
    let _ = Reflect::set(&options, &"maximumFractionDigits".into(), &JsValue::from(digits));
    let lang = document().document_element().and_then(|e| e.get_attribute("lang")).unwrap_or_else(|| "en".into());
    let format = js_sys::Intl::NumberFormat::new(&Array::of1(&lang.into()), &options);
    format
        .format()
        .call1(&JsValue::UNDEFINED, &JsValue::from(value))
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_default()
}

fn summary(store: &Store, found: &Found) -> String {
    if store.id == "studio" {
        return [
            counted("unsent-projects", "{{count}} Studio project", "{{count}} Studio projects", found.part("projects")),
            counted("unsent-samples", "{{count}} Studio sample", "{{count}} Studio samples", found.part("samples")),
        ]
        .join(" · ");
    }
    match store.kind.as_str() {
        "indexeddb" => counted("summary-records", "{{count}} record", "{{count}} records", found.count),
        "cache-prefix" => counted("summary-cached", "{{count}} cached file", "{{count}} cached files", found.count),
        _ => counted("summary-keys", "{{count}} saved item", "{{count}} saved items", found.count),
    }
}

async fn estimate() -> Option<(f64, f64)> {
    let manager = Reflect::get(&window().navigator(), &"storage".into()).ok().filter(|m| m.is_object())?;
    let ask = Reflect::get(&manager, &"estimate".into()).ok()?.dyn_into::<Function>().ok()?;
    let said = JsFuture::from(ask.call0(&manager).ok()?.dyn_into::<Promise>().ok()?).await.ok()?;
    let number = |name: &str| Reflect::get(&said, &name.into()).ok()?.as_f64();
    Some((number("usage")?, number("quota")?))
}

/// Unsent work, and every store that is here, shown in its row.
async fn read(root: &Element) -> (usize, usize, usize) {
    let stores = stores(root);
    let dbs = databases().await;
    let mut any = false;
    let mut unsent = (0, 0, 0);
    for store in &stores {
        let found = inspect(store, &stores, &dbs).await;
        set_attr(&store.row, "hidden", (!found.present).then_some(""));
        any |= found.present;
        let kind = store.row.get_attribute("data-unsent");
        if store.id == "studio" {
            unsent.0 = found.part("projects");
            unsent.1 = found.part("samples");
        }
        if kind.as_deref() == Some("drafts") {
            unsent.2 += if store.kind == "indexeddb" { found.part("drafts") } else { found.count };
        }
        if let Some(line) = find::<Element>(&store.row, "[data-summary]") {
            let mut said = summary(store, &found);
            if let Some(bytes) = found.bytes {
                said = [said, " · ".to_owned(), size_text(bytes)].concat();
            }
            line.set_text_content(Some(&said));
        }
    }
    if let Some(wait) = find::<Element>(root, "[data-reading]") {
        wait.remove();
    }
    if let Some(none) = find::<Element>(root, "[data-nothing]") {
        set_attr(&none, "hidden", any.then_some(""));
    }
    if let Some(line) = find::<Element>(root, "[data-estimate]") {
        match estimate().await {
            Some((used, quota)) => {
                let words = use_t("device-data").with(
                    "estimate",
                    "This browser reports {{used}} used by this site, of {{quota}} available.",
                    &[("used", &size_text(used)), ("quota", &size_text(quota))],
                );
                line.set_text_content(Some(&words));
                set_attr(&line, "hidden", None);
            }
            None => set_attr(&line, "hidden", Some("")),
        }
    }
    if let Some(all) = find::<Element>(root, "[data-clear-all]") {
        set_attr(&all, "disabled", None);
    }
    unsent
}

/* ── Clearing ────────────────────────────────────────────────────────────── */

enum Cleared {
    Done,
    Blocked,
    Failed,
}

async fn remove(store: &Store, all: &[Store]) -> Cleared {
    match store.kind.as_str() {
        "indexeddb" => {
            let mut blocked = false;
            for name in &store.names {
                let Some(Ok(request)) = factory().map(|f| f.delete_database(name)) else { return Cleared::Failed };
                let promise = Promise::new(&mut |resolve, reject| {
                    request.set_onsuccess(Some(&resolve));
                    request.set_onerror(Some(&reject));
                    request.set_onblocked(Some(&resolve));
                });
                if JsFuture::from(promise).await.is_err() {
                    return Cleared::Failed;
                }
                // A blocked delete is still waiting.
                blocked |= Reflect::get(&request, &"readyState".into()).ok().and_then(|s| s.as_string()).as_deref()
                    == Some("pending");
            }
            if blocked { Cleared::Blocked } else { Cleared::Done }
        }
        "localstorage-prefix" => {
            let mut failed = false;
            for (area, key) in keys(store, all) {
                failed |= area.remove_item(&key).is_err();
            }
            if failed { Cleared::Failed } else { Cleared::Done }
        }
        _ => {
            let Some(caches) = caches() else { return Cleared::Done };
            for name in cache_names(&store.names).await {
                let gone = JsFuture::from(caches.delete(&name)).await.ok().and_then(|v| v.as_bool());
                if gone != Some(true) {
                    return Cleared::Failed;
                }
            }
            Cleared::Done
        }
    }
}

/// Says what a clear did, on the row and out loud.
fn told(root: &Element, what: &str, blocked: bool, failed: bool) {
    let t = use_t("device-data");
    let name: &[(&str, &dyn std::fmt::Display)] = &[("name", &what)];
    let message = if blocked {
        t.with(
            "announce-blocked",
            "Could not finish clearing {{name}}. Close other tabs of this site and try again.",
            name,
        )
    } else if failed {
        t.with("announce-failed", "Could not clear {{name}}.", name)
    } else {
        t.with("announce-cleared", "Cleared {{name}}.", name)
    };
    if let Some(live) = find::<Element>(root, "[data-announce]") {
        live.set_text_content(Some(&message));
    }
    if blocked || failed {
        toast::error(message.into_owned());
    } else {
        toast::success(message.into_owned());
    }
}

fn disable(root: &Element, off: bool) {
    for button in all::<Element>(root, "[data-clear], [data-clear-all]") {
        set_attr(&button, "disabled", off.then_some(""));
    }
}

fn stuck(store: &Store, blocked: bool) {
    if let Some(line) = find::<Element>(&store.row, "[data-said]") {
        let words = use_t("device-data").s("blocked-row", "Close other tabs of this site and try again.");
        line.set_text_content(Some(if blocked { words } else { "" }));
    }
}

fn clear_one(root: Element, row: Element) {
    spawn_local(async move {
        let t = use_t("device-data");
        let stores = stores(&root);
        let Some(store) = stores.iter().find(|s| s.row == row) else { return };
        let name = store.row.get_attribute("data-name").unwrap_or_default();
        let said = find::<Element>(&store.row, "[data-summary]").and_then(|e| e.text_content()).unwrap_or_default();
        let said = said.split(" · ").collect::<Vec<_>>();
        // The size is no part of what is removed.
        let kept = if store.id == "studio" { 2 } else { 1 };
        let said = said[..said.len().min(kept)].join(" · ");
        let agreed = confirm(Confirm {
            title: t.with("confirm-row-title", "Clear {{name}}?", &[("name", &name)]).into_owned(),
            description: Some(
                t.with(
                    "confirm-row-description",
                    "This removes {{summary}} from this browser. It cannot be undone.",
                    &[("summary", &said)],
                )
                .into_owned(),
            ),
            confirm_label: Some(t.s("clear", "Clear").to_owned()),
            cancel_label: None,
            danger: true,
        })
        .await;
        if !agreed {
            return;
        }
        disable(&root, true);
        let done = remove(store, &stores).await;
        stuck(store, matches!(done, Cleared::Blocked));
        told(&root, &name, matches!(done, Cleared::Blocked), matches!(done, Cleared::Failed));
        read(&root).await;
        disable(&root, false);
    });
}

fn clear_all(root: Element) {
    spawn_local(async move {
        let t = use_t("device-data");
        let (projects, samples, drafts) = read(&root).await;
        let description = if projects + samples + drafts > 0 {
            t.with(
                "confirm-all-description-unsent",
                "This removes everything listed here, your settings included, and reloads the page. Studio projects: {{projects}}, samples: {{samples}}, unsent drafts: {{drafts}} exist only on this device. It cannot be undone.",
                &[("projects", &projects), ("samples", &samples), ("drafts", &drafts)],
            )
            .into_owned()
        } else {
            t.s(
                "confirm-all-description",
                "This removes everything listed here, your settings included, and reloads the page. It cannot be undone.",
            )
            .to_owned()
        };
        let label = t.s("clear-all", "Clear everything on this device").to_owned();
        let agreed = confirm(Confirm {
            title: t.s("confirm-all-title", "Clear everything on this device?").to_owned(),
            description: Some(description),
            confirm_label: Some(label),
            cancel_label: None,
            danger: true,
        })
        .await;
        if !agreed {
            return;
        }
        disable(&root, true);
        let stores = stores(&root);
        let (mut blocked, mut failed) = (false, false);
        for store in &stores {
            let done = remove(store, &stores).await;
            stuck(store, matches!(done, Cleared::Blocked));
            blocked |= matches!(done, Cleared::Blocked);
            failed |= matches!(done, Cleared::Failed);
        }
        told(&root, t.s("everything", "everything on this device"), blocked, failed);
        if !blocked && !failed {
            let _ = window().location().reload();
            return;
        }
        read(&root).await;
        disable(&root, false);
    });
}
