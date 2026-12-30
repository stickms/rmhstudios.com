//! The med pages in the browser: the tree the server drew is mounted anew over it, from the answers it came with. All of
//! it is a part of its own (`scripts/web-rs/client.mjs`), which only these pages fetch.
#![allow(unsafe_code)] // The macro's: it calls a function of another WebAssembly file.

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use wasm_split_helpers::{SplitLoaderError, wasm_split};
use web_sys::HtmlElement;

use crate::app::{App, Med, Seed, matched};

/// Called once on every page; does nothing on one that is not `/med`.
pub fn attach() {
    let document = leptos::prelude::document();
    let Some(root) = document.get_element_by_id("med-root") else { return };
    site_ui::browser::fetch(start(root.unchecked_into()));
}

#[wasm_split(med, fallible)]
fn start(root: HtmlElement) -> Result<(), SplitLoaderError> {
    mount(root);
    Ok(())
}

fn mount(root: HtmlElement) {
    let data = leptos::prelude::document().get_element_by_id("med-data").and_then(|e| e.text_content());
    let Some(mut seed) = data.and_then(|data| serde_json::from_str::<Seed>(&data).ok()) else { return };
    // A tab may have been followed, or an address rewritten, while this was on its way.
    if let Some((path, query)) = crate::web::url() {
        (seed.path, seed.query) = (path, query);
    }
    // What a reader typed or pressed before this arrived stays theirs.
    let typed = site_ui::browser::dom::find::<web_sys::HtmlInputElement>(&root, "input[type=search]")
        .map(|field| (field.value(), leptos::prelude::document().active_element() == Some(field.clone().into())));
    root.set_inner_html("");
    let at = root.clone();
    leptos::mount::mount_to(root, move || view! { <App seed=seed /> }).forget();
    if let Some((typed, focused)) = typed
        && let Some(field) = site_ui::browser::dom::find::<web_sys::HtmlInputElement>(&at, "input[type=search]")
    {
        if focused {
            let _ = field.focus();
        }
        if typed != field.value() {
            field.set_value(&typed);
            if let Ok(input) = web_sys::Event::new("input") {
                let _ = field.dispatch_event(&input);
            }
        }
    }
}

/// Back and forward between the addresses a page wrote itself. Another page is loaded.
pub fn follow(med: Med) {
    let Some(window) = web_sys::window() else { return };
    let listener = site_ui::browser::dom::on(&window, "popstate", move |_| {
        let Some((path, query)) = crate::web::url() else { return };
        match matched(&path, Some(&query)) {
            Some((route, address)) if route == med.route => med.address.set(address),
            _ => crate::web::go(&[path.as_str(), query.as_str()].join("?")),
        }
    });
    std::mem::forget(listener);
}
