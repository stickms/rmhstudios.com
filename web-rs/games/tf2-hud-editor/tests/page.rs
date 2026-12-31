//! The editor's frame as a reader has it, without a browser.

use std::path::Path;

use kit::headless::cover;
use tf2_hud_editor::Editor;

#[test]
fn the_cover_is_the_empty_page() {
    cover::<Editor>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}
