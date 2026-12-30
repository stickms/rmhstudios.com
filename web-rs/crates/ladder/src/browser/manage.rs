//! What the member's and the staff's pages of the ladder do (`pages/manage.rs`): settings, alerts, resume, companies,
//! health and the review queue.
#![allow(unsafe_code)] // `wasm_split`'s: it calls a function of another WebAssembly file.

use leptos::prelude::*;
use wasm_split_helpers::{SplitLoaderError, wasm_split};

mod page;

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-ladder-manage]") else { return };
    leptos::task::spawn_local(async move {
        // A part that cannot be fetched leaves the page as the server drew it.
        let _ = load(root).await;
    });
}

#[wasm_split(ladder_manage, fallible)]
fn load(root: web_sys::Element) -> Result<(), SplitLoaderError> {
    page::attach(root);
    Ok(())
}
