//! Adaptive Intelligence (RMH Tech): behaviour on the server's markup (`pages/brand_rmhtech/`). A part of its own (`lazy.rs`).
//!
//! `shell` is the bar, the menu and what every page does; each other file is one page's, run when its `data-ai-page` is
//! on the page.

mod careers;
mod contact;
mod ledger;
mod method;
mod model;
mod models;
mod open_problems;
mod shell;

use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};

use super::dom::find;
use crate::i18n::{T, use_t};

pub(super) fn attach() {
    let Ok(Some(root)) = document().query_selector(".tmc-root") else { return };
    shell::attach(&root);
    let Some(page) = find::<Element>(&root, ".ai-page[data-ai-page]") else { return };
    match page.get_attribute("data-ai-page").as_deref() {
        Some("careers") => careers::attach(&page),
        Some("contact") => contact::attach(&page),
        Some("ledger") => ledger::attach(&page),
        Some("method") => method::attach(&page),
        Some("model") => model::attach(&page),
        Some("models") => models::attach(&page),
        Some("open") => open_problems::attach(&page),
        _ => {}
    }
}

fn words() -> T {
    use_t("c-rmhtech")
}

/// An `IntersectionObserver` for as long as the page lasts, with its root margin and thresholds.
fn observer(
    margin: &str,
    thresholds: &[f64],
    seen: impl Fn(IntersectionObserverEntry, &IntersectionObserver) + 'static,
) -> Option<Rc<IntersectionObserver>> {
    let seen = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        move |entries: js_sys::Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                seen(entry.unchecked_into(), &observer);
            }
        },
    );
    let options = IntersectionObserverInit::new();
    options.set_root_margin(margin);
    if !thresholds.is_empty() {
        let list: js_sys::Array = thresholds.iter().map(|t| wasm_bindgen::JsValue::from_f64(*t)).collect();
        options.set_threshold(&list);
    }
    let made = IntersectionObserver::new_with_options(seen.into_js_value().unchecked_ref(), &options).ok()?;
    Some(Rc::new(made))
}
