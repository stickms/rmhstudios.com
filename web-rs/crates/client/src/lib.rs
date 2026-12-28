//! What a page's islands run in the browser (docs/web-rs.md). `scripts/web-rs/client.mjs` builds it.

use wasm_bindgen::prelude::wasm_bindgen;

/// Called once, before the first island starts.
#[wasm_bindgen]
pub fn start() {
    site_ui::browser::start();
}
