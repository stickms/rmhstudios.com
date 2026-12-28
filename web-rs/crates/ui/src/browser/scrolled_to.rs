//! Without a pointer there is no hover, so a thing on /services does its trick when it is scrolled to the reading
//! height: the band from a quarter to half of the way down the screen (`components/hubs/ServicesPage.tsx`).

use js_sys::Array;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};

use super::dom::{all, set_attr};
use super::motion::media;

pub fn attach() {
    let Ok(Some(table)) = document().query_selector(".hs-table") else { return };
    if !media("(hover: none)") {
        return;
    }
    let seen = Closure::<dyn FnMut(Array)>::new(|entries: Array| {
        for entry in entries.iter() {
            let entry: IntersectionObserverEntry = entry.unchecked_into();
            if let Some(item) = entry.target().parent_element() {
                set_attr(&item, "data-live", entry.is_intersecting().then_some(""));
            }
        }
    });
    let options = IntersectionObserverInit::new();
    options.set_root_margin("-25% 0px -50% 0px");
    let Ok(observer) = IntersectionObserver::new_with_options(seen.into_js_value().unchecked_ref(), &options) else {
        return;
    };
    for thing in all::<Element>(&table, ".hs-thing") {
        observer.observe(&thing);
    }
}
