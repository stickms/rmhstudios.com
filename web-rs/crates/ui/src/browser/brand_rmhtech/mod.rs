//! Adaptive Intelligence (RMH Tech): behaviour on the server's markup (`pages/brand_rmhtech/`). A part of its own (`lazy.rs`).
//!
//! `shell` is the bar, the menu and what every page does; each other file is one page's, run when its `data-ai-page` is
//! on the page.

mod careers;
mod compute;
mod contact;
mod emulator;
mod hall;
mod home;
mod ledger;
mod method;
mod model;
mod models;
mod neuromorphic;
mod open_problems;
mod portrait;
mod shell;

use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};

use super::dom::find;

pub(super) fn attach() {
    let Ok(Some(root)) = document().query_selector(".tmc-root") else { return };
    shell::attach(&root);
    let Some(page) = find::<Element>(&root, ".ai-page[data-ai-page]") else { return };
    match page.get_attribute("data-ai-page").as_deref() {
        Some("careers") => careers::attach(&page),
        Some("compute") => compute::attach(&page),
        Some("contact") => contact::attach(&page),
        Some("emulator") => emulator::attach(&page),
        Some("index") => {
            home::attach(&page);
            // The memorial and the hall stand before and after the page proper.
            portrait::attach(&root);
            hall::attach(&root);
        }
        Some("ledger") => ledger::attach(&page),
        Some("method") => method::attach(&page),
        Some("model") => model::attach(&page),
        Some("models") => models::attach(&page),
        Some("neuro") => neuromorphic::attach(&page),
        Some("open") => open_problems::attach(&page),
        _ => {}
    }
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

/// Runs `then` whenever the reader turns the Still motion setting on or off.
fn on_still_change(then: impl FnMut() + 'static) {
    let changed = Closure::<dyn FnMut()>::new(then);
    let Ok(watch) = web_sys::MutationObserver::new(changed.into_js_value().unchecked_ref()) else { return };
    let options = web_sys::MutationObserverInit::new();
    options.set_attributes(true);
    options.set_attribute_filter(&js_sys::Array::of1(&"data-jelly-motion".into()));
    if let Some(html) = document().document_element() {
        let _ = watch.observe_with_options(&html, &options);
    }
}
