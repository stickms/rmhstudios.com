//! Parts of the browser's code that are fetched when they are first wanted. Everything only they use is cut out of the
//! main file into one of its own (`scripts/web-rs/client.mjs`), so what is here must be reached through here alone:
//! one direct call from elsewhere puts it back in the main file.
#![allow(unsafe_code)] // The macro's: it calls a function of another WebAssembly file.

use std::pin::Pin;

use wasm_split_helpers::{SplitLoaderError, wasm_split};

use crate::islands::dialogs;

type Answer<T> = Pin<Box<dyn Future<Output = T>>>;
type Loaded<T> = Result<T, SplitLoaderError>;

/// What the shell lays over a page.
#[wasm_split(overlays, fallible)]
pub fn overlays() -> Loaded<()> {
    super::overlays::attach();
    Ok(())
}

#[wasm_split(dialogs, fallible)]
pub fn unsent_work(lines: Vec<String>) -> Loaded<Answer<Option<bool>>> {
    Ok(Box::pin(dialogs::unsent_work(lines)))
}
