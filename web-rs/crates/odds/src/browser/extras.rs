//! What the pages of `pages/extras.rs` do in the browser.
#![allow(unsafe_code)] // The macro's: it calls a function of another WebAssembly file.

mod bum;
mod reveal;
mod tracker;

use wasm_split_helpers::{SplitLoaderError, wasm_split};
use web_sys::Element;

fn marked(selector: &str) -> Option<Element> {
    web_sys::window()?.document()?.query_selector(selector).ok().flatten()
}

pub fn attach() {
    if let Some(root) = marked("[data-odds-reveal]") {
        leptos::task::spawn_local(async {
            let _ = start_reveal(root).await;
        });
    }
    if let Some(root) = marked("[data-odds-bum]") {
        leptos::task::spawn_local(async {
            let _ = start_bum(root).await;
        });
    }
    if let Some(root) = marked("[data-odds-tracker]") {
        leptos::task::spawn_local(async {
            let _ = start_tracker(root).await;
        });
    }
}

#[wasm_split(odds_reveal, fallible)]
fn start_reveal(root: Element) -> Result<(), SplitLoaderError> {
    reveal::attach(&root);
    Ok(())
}

#[wasm_split(odds_bum, fallible)]
fn start_bum(root: Element) -> Result<(), SplitLoaderError> {
    bum::attach(root);
    Ok(())
}

#[wasm_split(odds_tracker, fallible)]
fn start_tracker(root: Element) -> Result<(), SplitLoaderError> {
    tracker::attach(root);
    Ok(())
}
