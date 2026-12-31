//! `data-seen`: a message once an element comes near the window, for a list that grows as its end is reached.

use std::cell::RefCell;

use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};

/// How far below the window counts as near.
const AHEAD: &str = "600px";

/// Watches what `data-seen` names and has not been watched. Each is heard of once: an element that should ask again
/// needs a `data-key` that changes.
pub fn watch(root: &Element, kept: &RefCell<Option<IntersectionObserver>>, then: impl Fn(String) + 'static) {
    let Ok(found) = root.query_selector_all("[data-seen]:not([data-watched])") else { return };
    if found.length() == 0 {
        return;
    }
    let mut kept = kept.borrow_mut();
    if kept.is_none() {
        let near = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
            move |entries: js_sys::Array, observer: IntersectionObserver| {
                for entry in entries.iter() {
                    let entry: IntersectionObserverEntry = entry.unchecked_into();
                    if !entry.is_intersecting() {
                        continue;
                    }
                    let target = entry.target();
                    observer.unobserve(&target);
                    if let Some(msg) = target.get_attribute("data-seen") {
                        then(msg);
                    }
                }
            },
        );
        let options = IntersectionObserverInit::new();
        options.set_root_margin(AHEAD);
        let function: JsValue = near.into_js_value();
        *kept = IntersectionObserver::new_with_options(function.unchecked_ref(), &options).ok();
    }
    let Some(observer) = &*kept else { return };
    for at in 0..found.length() {
        let Some(node) = found.item(at) else { continue };
        let element: Element = node.unchecked_into();
        // Not in the view's markup, so the next one leaves it as it is.
        if element.set_attribute("data-watched", "").is_ok() {
            observer.observe(&element);
        }
    }
}
