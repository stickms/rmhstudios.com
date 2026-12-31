//! The front pages' behaviour (`pages/front.rs`): the board that re-reads itself and counts down to the next run, the
//! specimen that follows the reading, the marker on the topo, and the exam's tally.
#![allow(unsafe_code)] // `wasm_split`'s: it calls a function of another WebAssembly file.

use leptos::prelude::*;
use wasm_split_helpers::{SplitLoaderError, wasm_split};

mod page;

pub fn attach() {
    let marks = ".lxp-board, [data-specimen], [data-topo], [data-exam]";
    let Ok(Some(_)) = document().query_selector(marks) else { return };
    leptos::task::spawn_local(async move {
        // A part that cannot be fetched leaves the page as the server drew it.
        let _ = load().await;
    });
}

#[wasm_split(ladder_front, fallible)]
fn load() -> Result<(), SplitLoaderError> {
    page::attach();
    Ok(())
}
