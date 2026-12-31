//! What a page's islands run in the browser (docs/web-rs.md). `scripts/web-rs/client.mjs` builds it.

use wasm_bindgen::prelude::wasm_bindgen;

/// Called once, before the first island starts.
#[wasm_bindgen]
pub fn start() {
    site_ui::browser::start();
}

/// Called once, after every island has started.
#[wasm_bindgen]
pub fn attach() {
    site_ui::browser::attach();
    site_ladder::browser::attach();
    site_homes::browser::attach();
    site_cars::browser::attach();
    site_odds::browser::attach();
    site_doctrine::browser::attach();
    site_dunesday::browser::attach();
    site_med::browser::attach();
}
