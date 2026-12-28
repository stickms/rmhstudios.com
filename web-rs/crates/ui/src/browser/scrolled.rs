//! "Back to top" and what else waits for a scroll (`MarginActions.tsx`, `FabLane.tsx`, `ui/back-to-top.tsx`). No scroll
//! listener: a 1px sentinel sits where the page counts as scrolled, and an observer says when it has left.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, IntersectionObserver, IntersectionObserverEntry, ScrollBehavior, ScrollToOptions};

use super::listen;

pub fn attach() {
    let page = document();
    for class in [".site-margin__to-top", ".fab-lane__top"] {
        if let Ok(Some(button)) = page.query_selector(class) {
            listen(&button, "click", false, |_| {
                let top = ScrollToOptions::new();
                top.set_top(0.0);
                top.set_behavior(ScrollBehavior::Smooth);
                window().scroll_to_with_scroll_to_options(&top);
            });
        }
    }
    let seen = Closure::<dyn FnMut(js_sys::Array)>::new(|entries: js_sys::Array| {
        for entry in entries.iter() {
            let entry: IntersectionObserverEntry = entry.unchecked_into();
            // Gone off the top, not merely out of view: in a short window it starts below the fold.
            let past = !entry.is_intersecting() && entry.bounding_client_rect().top() < 0.0;
            // The head's sentinel is 4px down the page: under the head there is then something for it to blur.
            if entry.target().get_attribute("style").is_some_and(|s| s.contains("top:4px")) {
                if let Ok(Some(head)) = document().query_selector(".site-margin__pin") {
                    flag(&head, "data-under", past);
                }
            } else {
                scrolled(past);
            }
        }
    });
    let Ok(observer) = IntersectionObserver::new(seen.into_js_value().unchecked_ref()) else { return };
    if let Ok(sentinels) = page.query_selector_all(".back-to-top-sentinel") {
        for at in 0..sentinels.length() {
            if let Some(sentinel) = sentinels.get(at).and_then(|n| n.dyn_into::<Element>().ok()) {
                observer.observe(&sentinel);
            }
        }
    }
}

fn flag(element: &Element, name: &str, on: bool) {
    let _ = element.toggle_attribute_with_force(name, on);
}

fn scrolled(past: bool) {
    let page = document();
    for class in [".site-margin__to-top", ".fab-lane__top"] {
        if let Ok(Some(button)) = page.query_selector(class) {
            shown(&button, past);
        }
    }
    // The pill goes with its button, unless it holds "Write a post" too.
    if let Ok(Some(pill)) = page.query_selector(".fab-lane") {
        let written = pill.query_selector("a").ok().flatten().is_some();
        shown(&pill, past || written);
    }
}

fn shown(element: &Element, on: bool) {
    let _ = if on { element.set_attribute("data-shown", "true") } else { element.remove_attribute("data-shown") };
    flag(element, "inert", !on);
}
