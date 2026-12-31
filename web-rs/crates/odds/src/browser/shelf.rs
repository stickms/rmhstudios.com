//! What the pages of `pages/shelf.rs` do in the browser.
#![allow(unsafe_code)] // `wasm_split`'s: it calls a function of another WebAssembly file.

use leptos::prelude::*;
use wasm_split_helpers::{SplitLoaderError, wasm_split};

#[path = "../player.rs"]
mod player;
mod referral;
mod replay;
mod rmhcode;

pub fn attach() {
    let found = |marks: &str| matches!(document().query_selector(marks), Ok(Some(_)));
    // A part that cannot be fetched leaves the page as the server drew it.
    if found("[data-odds-code], [data-odds-auth]") {
        leptos::task::spawn_local(async {
            let _ = code().await;
        });
    }
    if found("[data-odds-player], [data-odds-owner]") {
        leptos::task::spawn_local(async {
            let _ = watch().await;
        });
    }
    if found("[data-odds-ref]") {
        leptos::task::spawn_local(async {
            let _ = invited().await;
        });
    }
}

#[wasm_split(odds_shelf_code, fallible)]
fn code() -> Result<(), SplitLoaderError> {
    rmhcode::attach();
    Ok(())
}

#[wasm_split(odds_shelf_replay, fallible)]
fn watch() -> Result<(), SplitLoaderError> {
    replay::attach();
    Ok(())
}

#[wasm_split(odds_shelf_ref, fallible)]
fn invited() -> Result<(), SplitLoaderError> {
    referral::attach();
    Ok(())
}
