//! The script the site's pages load: behaviour on the server's markup, nothing drawn anew.

mod album;
mod appointments;
mod atelier;
mod beam;
mod flythrough;
mod frame;
mod lookbook;
mod maison;
mod momentum;
mod plan;
mod studio;

use std::cell::Cell;
use std::rc::Rc;

use brand::{document, window};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use web_sys::{Element, HtmlElement};

#[wasm_bindgen(start)]
pub fn start() {
    frame::start();
    beam::start();
    plan::start();
    flythrough::start();
    album::start();
    maison::start();
    atelier::start();
    momentum::start();
    lookbook::start();
    appointments::start();
    studio::start();
}

fn child(element: &Element, selector: &str) -> Option<Element> {
    element.query_selector(selector).ok().flatten()
}

fn attr(element: &Element, name: &str) -> String {
    element.get_attribute(name).unwrap_or_default()
}

fn set_style(element: &Element, name: &str, value: &str) {
    if let Some(element) = element.dyn_ref::<web_sys::SvgElement>() {
        let _ = element.style().set_property(name, value);
    } else if let Some(element) = element.dyn_ref::<HtmlElement>() {
        let _ = element.style().set_property(name, value);
    }
}

fn focus(element: &Element) {
    if let Some(element) = element.dyn_ref::<HtmlElement>() {
        let _ = element.focus();
    }
}

fn computed(element: &Element, property: &str) -> String {
    let style = window().get_computed_style(element).ok().flatten();
    style.and_then(|s| s.get_property_value(property).ok()).unwrap_or_default()
}

fn viewport() -> (f64, f64) {
    let size = |v: Result<JsValue, JsValue>| v.ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
    (size(window().inner_width()), size(window().inner_height()))
}

fn now() -> f64 {
    window().performance().map_or(0.0, |p| p.now())
}

fn create(tag: &str, class: &str) -> Option<Element> {
    let element = document().create_element(tag).ok()?;
    if !class.is_empty() {
        element.set_class_name(class);
    }
    Some(element)
}

/// Runs `run` at the next frame, once however often it is asked for before then.
fn coalesced(run: impl Fn() + 'static) -> impl Fn() + Clone + 'static {
    let waiting = Rc::new(Cell::new(false));
    let run = Rc::new(run);
    move || {
        if !waiting.replace(true) {
            let (waiting, run) = (waiting.clone(), run.clone());
            brand::frame(move |_| {
                waiting.set(false);
                run();
            });
        }
    }
}

/// Hides what a reader has not reached, until it first comes into view (`margin` inside the window): CSS then plays its
/// entrance once.
fn enter(element: &Element, below: f64, margin: &str) {
    if brand::still() || element.get_bounding_client_rect().top() < viewport().1 * below {
        return;
    }
    let _ = element.set_attribute("data-pending", "true");
    brand::observe(std::slice::from_ref(element), margin, |element, seen| {
        if seen {
            let _ = element.remove_attribute("data-pending");
        }
    });
}
