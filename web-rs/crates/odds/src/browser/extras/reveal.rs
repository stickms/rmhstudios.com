//! The scroll reveal of /black-lives-matter and /design. Without it everything is already there.

use js_sys::Array;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};

use site_ui::browser::dom::{all, find};

pub fn attach(root: &Element) {
    let security = find::<Element>(root, ".sec-page");
    let design = security.is_none();
    let page = security.unwrap_or_else(|| root.clone());
    let seen =
        Closure::<dyn Fn(Array, IntersectionObserver)>::new(move |entries: Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                if entry.is_intersecting() {
                    let target = entry.target();
                    let _ = if design {
                        target.set_attribute("data-visible", "")
                    } else {
                        target.class_list().add_1("is-visible")
                    };
                    observer.unobserve(&target);
                }
            }
        });
    let options = IntersectionObserverInit::new();
    let (margin, threshold) = if design { ("0px 0px -7% 0px", 0.12) } else { ("0px 0px -8% 0px", 0.08) };
    options.set_root_margin(margin);
    options.set_threshold(&threshold.into());
    let Ok(observer) = IntersectionObserver::new_with_options(seen.as_ref().unchecked_ref(), &options) else {
        return;
    };
    seen.forget();
    let _ = page.set_attribute("data-animate", "");
    for element in all::<Element>(&page, if design { "[data-spatial-reveal]" } else { ".sec-reveal" }) {
        observer.observe(&element);
    }
}
