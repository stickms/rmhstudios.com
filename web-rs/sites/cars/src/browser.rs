//! The script the site's pages load: behaviour on the server's markup, nothing drawn anew.

mod controls;
mod fares;
mod frame;
mod heritage;
mod ownership;
mod rideshare;
mod safety;
mod showroom;
mod turntable;
mod wall;

use std::cell::RefCell;
use std::rc::Rc;

use brand::{all, document, html, one};
use wasm_bindgen::prelude::{Closure, wasm_bindgen};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, MutationObserver, MutationObserverInit};

#[wasm_bindgen(start)]
pub fn start() {
    frame::start();
    let page = one("[data-pg]").and_then(|page| page.get_attribute("data-pg")).unwrap_or_default();
    // The showroom mounts its own turntable, which it then changes.
    if page == "model" {
        for stage in all("[data-stage]") {
            turntable::mount(stage);
        }
    }
    match page.as_str() {
        "index" => wall::start(),
        "models" => showroom::start(),
        "rideshare" => rideshare::start(),
        "fares" => fares::start(),
        "safety" => safety::start(),
        "ownership" => ownership::start(),
        "heritage" => heritage::start(),
        _ => {}
    }
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn first(element: &Element, selector: &str) -> Option<Element> {
    element.query_selector(selector).ok().flatten()
}

fn text(element: &Element, words: &str) {
    if element.text_content().as_deref() != Some(words) {
        element.set_text_content(Some(words));
    }
}

/// Writes the element's last piece of text, leaving the marks before it.
fn last_text(element: &Element, words: &str) {
    let nodes = element.child_nodes();
    let found = (0..nodes.length()).rev().filter_map(|i| nodes.get(i)).find(|node| node.node_type() == 3);
    match found {
        Some(node) => node.set_text_content(Some(words)),
        None => {
            let _ = element.append_with_str_1(words);
        }
    }
}

fn set_style(element: &Element, name: &str, value: &str) {
    if let Some(element) = element.dyn_ref::<HtmlElement>() {
        let _ = element.style().set_property(name, value);
    }
}

fn unset_style(element: &Element, name: &str) {
    if let Some(element) = element.dyn_ref::<HtmlElement>() {
        let _ = element.style().remove_property(name);
    }
}

fn make(tag: &str, class: &str) -> Option<Element> {
    let element = document().create_element(tag).ok()?;
    if !class.is_empty() {
        element.set_class_name(class);
    }
    Some(element)
}

/// What a `<template>` holds, copied.
fn copy_of(selector: &str) -> Option<web_sys::Node> {
    let template: web_sys::HtmlTemplateElement = one(selector)?.dyn_into().ok()?;
    template.content().clone_node_with_deep(true).ok()
}

/// The element an event happened in that `selector` names.
fn closest(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok().flatten()
}

fn still_changed(run: impl FnMut() + 'static) {
    let run = Rc::new(RefCell::new(run));
    let changed = Closure::<dyn FnMut(JsValue)>::new(move |_| {
        if let Ok(mut run) = run.try_borrow_mut() {
            run();
        }
    });
    let Ok(observer) = MutationObserver::new(changed.as_ref().unchecked_ref()) else { return };
    let options = MutationObserverInit::new();
    options.set_attributes(true);
    options.set_attribute_filter(&js_sys::Array::of1(&"data-jelly-motion".into()));
    let _ = observer.observe_with_options(&html(), &options);
    changed.forget();
}

/// `{{name}}` in words the server sent.
fn fill(words: &str, values: &[(&str, &str)]) -> String {
    values.iter().fold(words.to_owned(), |words, (name, value)| words.replace(&format!("{{{{{name}}}}}"), value))
}

/// The page's language.
fn language() -> String {
    attr(&html(), "lang")
}
