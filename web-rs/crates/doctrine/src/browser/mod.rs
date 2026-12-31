//! What /strategies does in the browser (`pages/`): the Sahur window watched, a puzzle played, reactions, the
//! leaderboard's modes, the recruiting link, and what is written where the reader is (days, numbers, the zone).
#![allow(unsafe_code)] // `wasm_split`'s: it calls a function of another WebAssembly file.

use leptos::prelude::*;
use wasm_split_helpers::{SplitLoaderError, wasm_split};

mod play;
mod run;
mod sound;

pub fn attach() {
    let Ok(Some(_)) = document().query_selector(".doctrine-layout[data-doctrine]") else { return };
    leptos::task::spawn_local(async move {
        // A part that cannot be fetched leaves the page as the server drew it.
        let _ = load().await;
    });
}

#[wasm_split(doctrine, fallible)]
fn load() -> Result<(), SplitLoaderError> {
    run::start();
    Ok(())
}
