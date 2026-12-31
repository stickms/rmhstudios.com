//! /homes/compare and /homes/rent-split in the browser: each edit writes the sheet again (`pages/reckon/`).
#![allow(unsafe_code)] // The split macro's: it calls a function of another WebAssembly file.

#[path = "../pages/reckon/compare.rs"]
#[allow(dead_code)] // Part of it is for the server.
mod compare;
#[path = "../pages/reckon/say.rs"]
#[allow(dead_code)]
mod say;
#[path = "../pages/reckon/split.rs"]
#[allow(dead_code)]
mod split;

mod comparing;
mod splitting;

use leptos::prelude::*;
use wasm_split_helpers::{SplitLoaderError, wasm_split};
use web_sys::Element;

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-reckon]") else { return };
    leptos::task::spawn_local(async move {
        // A file that did not arrive leaves the server's page, which is whole.
        let _ = run(root).await;
    });
}

#[wasm_split(homes_reckon, fallible)]
fn run(root: Element) -> Result<(), SplitLoaderError> {
    let words =
        say::Words(root.get_attribute("data-words").and_then(|w| serde_json::from_str(&w).ok()).unwrap_or_default());
    let lang = root.get_attribute("data-lang").unwrap_or_else(|| "en".into());
    match root.get_attribute("data-reckon").as_deref() {
        Some("split") => splitting::start(root, words, lang),
        Some("compare") => comparing::start(root, words, lang),
        _ => {}
    }
    Ok(())
}

/// A day as the reader writes it, where the reader is (`dateStyle: medium`).
fn day(lang: &str, at: &js_sys::Date) -> String {
    if at.get_time().is_nan() {
        return String::new();
    }
    let options = js_sys::Object::new();
    for (key, value) in [("day", "numeric"), ("month", "short"), ("year", "numeric")] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::of1(&lang.into()), &options).format();
    format.call1(&wasm_bindgen::JsValue::NULL, at).ok().and_then(|v| v.as_string()).unwrap_or_default()
}
