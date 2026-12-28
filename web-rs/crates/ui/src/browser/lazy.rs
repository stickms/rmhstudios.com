//! Parts of the browser's code that are fetched when they are first wanted. Everything only they use is cut out of the
//! main file into one of its own (`scripts/web-rs/client.mjs`), so what is here must be reached through here alone:
//! one direct call from elsewhere puts it back in the main file.
#![allow(unsafe_code)] // The macro's: it calls a function of another WebAssembly file.

use std::pin::Pin;

use wasm_split_helpers::{SplitLoaderError, wasm_split};

use crate::islands::dialogs;

type Answer<T> = Pin<Box<dyn Future<Output = T>>>;
type Loaded<T> = Result<T, SplitLoaderError>;

/// What works on the posts of a page.
#[wasm_split(posts, fallible)]
pub fn posts() -> Loaded<()> {
    super::post::attach();
    Ok(())
}

/// The controls of a news article and of the stories.
#[wasm_split(reading, fallible)]
pub fn reading() -> Loaded<()> {
    super::reading::attach();
    Ok(())
}

/// The games library's search, filters, folds and favourites.
#[wasm_split(games, fallible)]
pub fn games() -> Loaded<()> {
    super::games::attach();
    Ok(())
}

/// The toolbox's filter and pins.
#[wasm_split(tools, fallible)]
pub fn tools() -> Loaded<()> {
    super::tools::attach();
    Ok(())
}

/// The credits' search and filters.
#[wasm_split(credits, fallible)]
pub fn credits() -> Loaded<()> {
    super::credits::attach();
    Ok(())
}

/// The drawer of ventures, turned by key, wheel, touch and tab.
#[wasm_split(drawer, fallible)]
pub fn drawer() -> Loaded<()> {
    super::drawer::attach();
    Ok(())
}

/// The page a link to another site passes through.
#[wasm_split(out, fallible)]
pub fn out() -> Loaded<()> {
    super::out::attach();
    Ok(())
}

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
