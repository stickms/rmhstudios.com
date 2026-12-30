//! What /homes, a listing, the post form and "your homes" do (`components/homes/`). The server draws; this changes
//! what it drew, and takes a redrawn part from the server where a change needs one.
#![allow(unsafe_code)] // The macro's: it calls a function of another WebAssembly file.

use leptos::prelude::*;
use serde_json::Value;
use site_ui::browser::{dom, field, lazy, listen};
use site_ui::islands::{dialogs, toast};
use wasm_bindgen::{JsCast, JsValue};
use wasm_split_helpers::wasm_split;
use web_sys::{DocumentFragment, Element, Event};

mod common;
mod index;
mod listing;
mod location;
mod manage;
mod sign;
mod split;
mod split_math;
mod submit;

const ROOTS: &str = "[data-homes-index],[data-homes-listing],[data-homes-submit],[data-homes-manage]";

pub fn attach() {
    let Ok(Some(root)) = document().query_selector(ROOTS) else { return };
    leptos::task::spawn_local(async move {
        let _ = load(root).await;
    });
}

#[wasm_split(homes_browse, fallible)]
fn load(root: Element) -> Result<(), wasm_split_helpers::SplitLoaderError> {
    if root.has_attribute("data-homes-index") {
        index::run(root);
    } else if root.has_attribute("data-homes-listing") {
        listing::run(root);
    } else if root.has_attribute("data-homes-submit") {
        submit::run(root);
    } else {
        manage::run(root);
    }
    Ok(())
}

/// What the event happened on, or what that sits in, matching `selector`.
fn pressed(event: &Event, selector: &str) -> Option<Element> {
    event.target()?.dyn_into::<Element>().ok()?.closest(selector).ok().flatten()
}

fn on(target: &Element, name: &str, run: impl FnMut(Event) + 'static) {
    listen(target, name, false, run);
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

/// The words the server wrote on an element.
fn words(element: &Element, name: &str) -> Value {
    serde_json::from_str(&attr(element, name)).unwrap_or_default()
}

fn word(words: &Value, key: &str) -> String {
    words[key].as_str().unwrap_or_default().to_owned()
}

fn value(element: &Element) -> String {
    field(element, "value").as_string().unwrap_or_default()
}

fn set_value(element: &Element, value: &str) {
    let _ = js_sys::Reflect::set(element, &"value".into(), &value.into());
}

fn checked(element: &Element) -> bool {
    field(element, "checked").as_bool().unwrap_or(false)
}

fn set_hidden(element: &Element, hidden: bool) {
    dom::set_attr(element, "hidden", hidden.then_some(""));
}

fn show(element: &Element, selector: &str, shown: bool) {
    for found in dom::all::<Element>(element, selector) {
        set_hidden(&found, !shown);
    }
}

fn set_text(element: &Element, selector: &str, text: &str) {
    for found in dom::all::<Element>(element, selector) {
        found.set_text_content(Some(text));
    }
}

fn failed(error: &site_ui::browser::api::ApiError, fallback: &str) {
    toast::error(error.message.clone().unwrap_or_else(|| fallback.to_owned()));
}

async fn confirmed(question: dialogs::Confirm) -> bool {
    match lazy::confirm(question).await {
        Ok(answer) => answer.await,
        Err(_) => false,
    }
}

/// [`confirmed`], asked from `at`. The question is part of the page, and a modal `<dialog>` lies over the page: one
/// that holds `at` goes down while it is asked. `data-asking` tells its owner that it is coming back.
async fn confirmed_over(at: &Element, question: dialogs::Confirm) -> bool {
    let held = at.closest("dialog[open]").ok().flatten().map(|d| d.unchecked_into::<web_sys::HtmlDialogElement>());
    if let Some(held) = &held {
        let _ = held.set_attribute("data-asking", "");
        held.close();
    }
    let agreed = confirmed(question).await;
    if let Some(held) = &held {
        let _ = held.show_modal();
        let _ = held.remove_attribute("data-asking");
    }
    agreed
}

/// Puts what `served` has in each `[data-swap=name]` where `root` has it.
fn swap(root: &Element, served: &DocumentFragment, names: &[&str]) {
    for name in names {
        let selector = format!("[data-swap=\"{name}\"]");
        if let (Some(here), Ok(Some(there))) = (dom::find::<Element>(root, &selector), served.query_selector(&selector))
        {
            here.set_inner_html(&there.inner_html());
        }
    }
}

fn here() -> String {
    let location = window().location();
    [location.pathname().unwrap_or_default(), location.search().unwrap_or_default()].concat()
}

fn encoded(text: &str) -> String {
    js_sys::encode_uri_component(text).into()
}

fn after(ms: u64, run: impl FnOnce() + 'static) -> Option<TimeoutHandle> {
    set_timeout_with_handle(run, std::time::Duration::from_millis(ms)).ok()
}

fn null() -> JsValue {
    JsValue::NULL
}
