//! `/design`: reveals `[data-spatial-reveal]` sections as they enter the viewport (`components/design/DesignPage.tsx`),
//! honoring Still motion and `prefers-reduced-motion`.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};

use super::motion;

pub fn attach() {
    if motion::motion_still() || motion::media("(prefers-reduced-motion: reduce)") {
        return;
    }
    let Ok(Some(page)) = document().query_selector(".spatial-design-page") else { return };
    let Ok(targets) = page.query_selector_all("[data-spatial-reveal]") else { return };
    if targets.length() == 0 {
        return;
    }

    let heard = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        |entries: js_sys::Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                if !entry.is_intersecting() {
                    continue;
                }
                let target = entry.target();
                let _ = target.set_attribute("data-visible", "");
                observer.unobserve(&target);
            }
        },
    );
    let options = IntersectionObserverInit::new();
    options.set_threshold(&wasm_bindgen::JsValue::from_f64(0.12));
    options.set_root_margin("0px 0px -7% 0px");
    let Ok(observer) = IntersectionObserver::new_with_options(heard.as_ref().unchecked_ref(), &options) else {
        return;
    };
    heard.forget();

    let _ = page.set_attribute("data-animate", "");
    for index in 0..targets.length() {
        if let Some(el) = targets.get(index).and_then(|node| node.dyn_into::<Element>().ok()) {
            observer.observe(&el);
        }
    }
}
