//! What the desk pages (`pages/desk.rs`) do in the browser. Everything is fetched only where a page is marked
//! `data-lx-desk`: the job page draws the controls of a member's own job, which carry the mark.
#![allow(unsafe_code)] // The macro's: it calls a function of another WebAssembly file.

mod act;
mod body;
mod forms;
mod words;

use leptos::prelude::*;
use wasm_split_helpers::{SplitLoaderError, wasm_split};

pub fn attach() {
    if let Ok(Some(_)) = document().query_selector("[data-lx-desk]") {
        leptos::task::spawn_local(async {
            let _ = part().await;
        });
    }
}

#[wasm_split(ladder_desk, fallible)]
fn part() -> Result<(), SplitLoaderError> {
    act::start();
    Ok(())
}
