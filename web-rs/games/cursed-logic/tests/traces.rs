//! The engine is the TypeScript one: `pnpm games:traces cursed-logic 4000` plays that many games in both.

use std::path::Path;

use cursed_logic::engine::run::{Act, Play};

#[test]
fn every_state_is_the_typescript_engines() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |play: &Play, act: &Act| play.after(act));
}
