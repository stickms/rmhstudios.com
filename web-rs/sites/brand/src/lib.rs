//! What the scripts of the brand sites share (web-rs/sites/, docs/web-rs.md). Each site's pages are whole documents
//! drawn on the server; its script only adds what moves or is chosen. A link loads the next document, so nothing here
//! is ever taken down again.

#![cfg(target_arch = "wasm32")]

use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{
    AddEventListenerOptions, Document, Element, Event, EventTarget, IntersectionObserver, IntersectionObserverEntry,
    IntersectionObserverInit, Window,
};

pub fn window() -> Window {
    web_sys::window().expect("a script runs in a window")
}

pub fn document() -> Document {
    window().document().expect("a window has a document")
}

/// `<html>`.
pub fn html() -> Element {
    document().document_element().expect("a document has a root")
}

pub fn one(selector: &str) -> Option<Element> {
    document().query_selector(selector).ok().flatten()
}

pub fn all(selector: &str) -> Vec<Element> {
    let Ok(found) = document().query_selector_all(selector) else { return Vec::new() };
    (0..found.length()).filter_map(|i| found.get(i)).map(JsCast::unchecked_into).collect()
}

pub fn within(element: &Element, selector: &str) -> Vec<Element> {
    let Ok(found) = element.query_selector_all(selector) else { return Vec::new() };
    (0..found.length()).filter_map(|i| found.get(i)).map(JsCast::unchecked_into).collect()
}

/// Sets an attribute, or takes it away.
pub fn set_attr(element: &Element, name: &str, value: Option<&str>) {
    let _ = match value {
        Some(value) => element.set_attribute(name, value),
        None => element.remove_attribute(name),
    };
}

/// Listens for as long as the document is here.
pub fn on(target: &EventTarget, name: &str, run: impl FnMut(Event) + 'static) {
    let run = Closure::<dyn FnMut(Event)>::new(run);
    let _ = target.add_event_listener_with_callback(name, run.as_ref().unchecked_ref());
    run.forget();
}

/// [`on`], for a listener that never calls `preventDefault`: scrolling does not wait for it.
pub fn passive(target: &EventTarget, name: &str, run: impl FnMut(Event) + 'static) {
    let run = Closure::<dyn FnMut(Event)>::new(run);
    let options = AddEventListenerOptions::new();
    options.set_passive(true);
    let _ = target.add_event_listener_with_callback_and_add_event_listener_options(
        name,
        run.as_ref().unchecked_ref(),
        &options,
    );
    run.forget();
}

/// Whether the reader chose Still (`lib/core/motion-still.ts`): nothing moves by itself.
pub fn still() -> bool {
    html().get_attribute("data-jelly-motion").as_deref() == Some("still")
}

pub fn matches(media: &str) -> bool {
    window().match_media(media).ok().flatten().is_some_and(|list| list.matches())
}

pub fn later(millis: i32, run: impl FnOnce() + 'static) -> i32 {
    let run = Closure::once_into_js(run);
    window().set_timeout_with_callback_and_timeout_and_arguments_0(run.unchecked_ref(), millis).unwrap_or_default()
}

pub fn every(millis: i32, run: impl FnMut() + 'static) {
    let run = Closure::<dyn FnMut()>::new(run);
    let _ = window().set_interval_with_callback_and_timeout_and_arguments_0(run.as_ref().unchecked_ref(), millis);
    run.forget();
}

pub fn frame(run: impl FnOnce(f64) + 'static) {
    let run = Closure::once_into_js(run);
    let _ = window().request_animation_frame(run.unchecked_ref());
}

/// Calls `seen` with each element and whether it is in (or within `margin` of) the window, at once and on each change.
pub fn observe(elements: &[Element], margin: &str, mut seen: impl FnMut(Element, bool) + 'static) {
    let run = Closure::<dyn FnMut(js_sys::Array)>::new(move |entries: js_sys::Array| {
        for entry in entries.iter() {
            let entry: IntersectionObserverEntry = entry.unchecked_into();
            seen(entry.target(), entry.is_intersecting());
        }
    });
    let options = IntersectionObserverInit::new();
    options.set_root_margin(margin);
    let Ok(observer) = IntersectionObserver::new_with_options(run.as_ref().unchecked_ref(), &options) else { return };
    for element in elements {
        observer.observe(element);
    }
    run.forget();
}
