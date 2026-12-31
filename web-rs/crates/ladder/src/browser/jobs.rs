//! The job board's and the job page's behaviour (`pages/jobs.rs`). A filter, "Load more" and an action draw the page
//! again on the server and swap it in, so its counts, weeks and plurals are the server's own.
#![allow(unsafe_code)] // `wasm_split`'s: it calls a function of another WebAssembly file.

use leptos::prelude::*;
use wasm_split_helpers::{SplitLoaderError, wasm_split};

mod page;

pub fn attach() {
    let Ok(Some(_)) = document().query_selector("[data-ledger], [data-doc]") else { return };
    leptos::task::spawn_local(async move {
        // A part that cannot be fetched leaves the page as the server drew it.
        let _ = load().await;
    });
}

#[wasm_split(ladder_jobs, fallible)]
fn load() -> Result<(), SplitLoaderError> {
    page::attach();
    Ok(())
}
