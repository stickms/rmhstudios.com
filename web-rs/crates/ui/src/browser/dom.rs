//! Plain DOM: elements found, marked and made from text, and listeners that stop when dropped.

pub use crate::calc::html::esc;
use std::cell::RefCell;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{AddEventListenerOptions, Element, Event, EventTarget, HtmlElement};

/// A listener for as long as this is kept.
pub struct Listener {
    target: EventTarget,
    name: &'static str,
    capture: bool,
    run: Closure<dyn Fn(Event)>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        let run = self.run.as_ref().unchecked_ref();
        let _ = self.target.remove_event_listener_with_callback_and_bool(self.name, run, self.capture);
    }
}

pub fn on(target: &EventTarget, name: &'static str, run: impl FnMut(Event) + 'static) -> Listener {
    add(target, name, false, false, Box::new(run))
}

/// Before anything under the target hears it.
pub fn capture(target: &EventTarget, name: &'static str, run: impl FnMut(Event) + 'static) -> Listener {
    add(target, name, true, false, Box::new(run))
}

/// One that may not call `preventDefault`, so scrolling never waits for it.
pub fn passive(target: &EventTarget, name: &'static str, run: impl FnMut(Event) + 'static) -> Listener {
    add(target, name, false, true, Box::new(run))
}

fn add(target: &EventTarget, name: &'static str, capture: bool, passive: bool, run: Box<dyn FnMut(Event)>) -> Listener {
    // A listener that moves focus may hear itself; it does not answer twice.
    let run = RefCell::new(run);
    let run = Closure::<dyn Fn(Event)>::new(move |event| {
        if let Ok(mut run) = run.try_borrow_mut() {
            run(event);
        }
    });
    let options = AddEventListenerOptions::new();
    options.set_capture(capture);
    options.set_passive(passive);
    let _ = target.add_event_listener_with_callback_and_add_event_listener_options(
        name,
        run.as_ref().unchecked_ref(),
        &options,
    );
    Listener { target: target.clone(), name, capture, run }
}

pub fn find<T: JsCast>(within: &Element, selector: &str) -> Option<T> {
    within.query_selector(selector).ok().flatten().map(JsCast::unchecked_into)
}

pub fn all<T: JsCast>(within: &Element, selector: &str) -> Vec<T> {
    let Ok(found) = within.query_selector_all(selector) else { return Vec::new() };
    (0..found.length()).filter_map(|i| found.get(i)).map(JsCast::unchecked_into).collect()
}

/// Sets an attribute, or takes it away.
pub fn set_attr(element: &Element, name: &str, value: Option<&str>) {
    let _ = match value {
        Some(value) => element.set_attribute(name, value),
        None => element.remove_attribute(name),
    };
}

/// Marks a conversation while its reader leaves it.
pub fn leaving(yes: bool) {
    let pane = super::document().query_selector(".talk-pane").ok().flatten();
    if let Some(pane) = pane {
        set_attr(&pane, "data-leaving", yes.then_some("1"));
    }
}

/// Sets an inline style, or takes it away.
pub fn set_style(element: &Element, name: &str, value: Option<&str>) {
    let style = element.unchecked_ref::<HtmlElement>().style();
    let _ = match value {
        Some(value) => style.set_property(name, value),
        None => style.remove_property(name).map(drop),
    };
}

/// The element that `html` (one element) describes. It is in no document yet.
pub fn build(html: &str) -> Option<Element> {
    let holder = document().create_element("template").ok()?;
    holder.set_inner_html(html);
    holder.unchecked_into::<web_sys::HtmlTemplateElement>().content().first_element_child()
}

/// The page at `path` as the server draws it now. A template's content is parsed, and nothing in it runs or loads.
pub async fn served(path: &str) -> Option<web_sys::DocumentFragment> {
    let answer = wasm_bindgen_futures::JsFuture::from(window().fetch_with_str(path)).await.ok()?;
    let answer: web_sys::Response = answer.unchecked_into();
    if !answer.ok() {
        return None;
    }
    let text = wasm_bindgen_futures::JsFuture::from(answer.text().ok()?).await.ok()?.as_string()?;
    let holder = document().create_element("template").ok()?;
    holder.set_inner_html(&text);
    Some(holder.unchecked_into::<web_sys::HtmlTemplateElement>().content())
}

pub fn body() -> Option<HtmlElement> {
    document().body()
}

/// Puts the element `html` describes at the end of `<body>`.
pub fn append(html: &str) -> Option<Element> {
    let element = build(html)?;
    body()?.append_child(&element).ok()?;
    Some(element)
}

/// The `data-act` of what was pressed, or of what it sits in.
pub fn act(event: &Event) -> Option<String> {
    event.target()?.dyn_into::<Element>().ok()?.closest("[data-act]").ok()??.get_attribute("data-act")
}

pub fn focus(element: &Element) {
    if let Some(element) = element.dyn_ref::<HtmlElement>() {
        let _ = element.focus();
    }
}

/// A number as CSS text, formatted by the browser: Rust's own float formatting is 12 KB of the client.
pub fn number(value: f64) -> String {
    js_sys::Number::from(value).to_string_with_radix(10).map(String::from).unwrap_or_default()
}

pub fn px(value: f64) -> String {
    [&number(value), "px"].concat()
}

/// The number a CSS value begins with, or 0.
pub fn parsed(value: &str) -> f64 {
    let number = js_sys::parse_float(value);
    if number.is_nan() { 0.0 } else { number }
}
