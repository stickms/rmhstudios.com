//! Deeplink: behaviour on the server's markup (`pages/brand_deeplink/`). A part of its own (`lazy.rs`).

mod chrome;
mod clinic;
mod instrument;
mod overview;
mod pages;

use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{
    Element, Event, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit, ResizeObserver,
};

use super::dom::{find, set_attr};

/// The words the server left for what is written after the page was drawn (`pages/brand_deeplink`).
struct Said(serde_json::Value);

impl Said {
    fn read() -> Self {
        let words = document().get_element_by_id("dl-words").and_then(|at| at.get_attribute("data-words"));
        Self(words.and_then(|w| serde_json::from_str(&w).ok()).unwrap_or_default())
    }

    fn get(&self, key: &str) -> &str {
        self.0.get(key).and_then(|v| v.as_str()).unwrap_or_default()
    }

    /// The word with each `{{name}}` filled.
    fn with(&self, key: &str, values: &[(&str, &str)]) -> String {
        values
            .iter()
            .fold(self.get(key).to_owned(), |out, (name, value)| out.replace(&["{{", name, "}}"].concat(), value))
    }
}

/// Text put in an element; nothing when it is not there.
fn write(within: &Element, selector: &str, text: &str) {
    if let Some(element) = find::<Element>(within, selector) {
        element.set_text_content(Some(text));
    }
}

/// An attribute that is `"true"` or not there, as React writes a flag.
fn flag(element: &Element, name: &str, on: bool) {
    set_attr(element, name, on.then_some("true"));
}

fn pressed(element: &Element, on: bool) {
    set_attr(element, "aria-pressed", Some(if on { "true" } else { "false" }));
}

/// Calls `seen` for each of `targets` as it comes into or goes out of the root shrunk by `margin`.
fn watch(targets: &[Element], margin: &str, seen: impl Fn(Vec<(Element, bool)>) + 'static) {
    let heard = Closure::<dyn Fn(js_sys::Array)>::new(move |entries: js_sys::Array| {
        seen(
            entries
                .iter()
                .map(JsCast::unchecked_into::<IntersectionObserverEntry>)
                .map(|entry| (entry.target(), entry.is_intersecting()))
                .collect(),
        );
    });
    let options = IntersectionObserverInit::new();
    if !margin.is_empty() {
        options.set_root_margin(margin);
    }
    let run = heard.into_js_value();
    let Ok(observer) = IntersectionObserver::new_with_options(run.unchecked_ref(), &options) else { return };
    for target in targets {
        observer.observe(target);
    }
}

/// Calls `changed` whenever `target` changes size, and once when watching starts.
fn sized(target: &Element, changed: impl Fn() + 'static) {
    let run = Closure::<dyn Fn()>::new(changed).into_js_value();
    if let Ok(observer) = ResizeObserver::new(run.unchecked_ref()) {
        observer.observe(target);
    }
}

fn frame(then: impl FnOnce() + 'static) {
    let run = Closure::once_into_js(then);
    let _ = window().request_animation_frame(run.unchecked_ref());
}

fn target(event: &Event) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()
}

pub(super) fn attach() {
    let Ok(Some(root)) = document().query_selector(".dl-root") else { return };
    let said = Rc::new(Said::read());
    chrome::attach(&root, &said);
    match root.get_attribute("data-dl-page").as_deref() {
        Some("clinic") => clinic::attach(&root, &said),
        Some("index") => overview::attach(&root, said),
        Some("instrument") => instrument::attach(&root, said),
        Some("caps") => pages::capabilities(&root, said),
        Some("atlas") => pages::atlas(&root),
        Some("charter") => pages::charter(&root),
        Some("methods") => pages::methods(&root),
        Some("gloss") => pages::glossary(&root),
        Some("bib") => pages::bibliography(&root, said),
        Some("ethics") => pages::ethics(&root, said),
        _ => {}
    }
}
