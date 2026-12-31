//! The engine is the TypeScript one: `pnpm games:traces gabriels-horn 4000` does that many games in both.

use std::path::Path;

use gabriels_horn::engine::play::{Act, Play};

#[test]
fn every_state_is_the_typescript_engines() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |play: &Play, act: &Act| play.after(act));
}
