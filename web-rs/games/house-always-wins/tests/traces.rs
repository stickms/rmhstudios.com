//! The engine is the TypeScript one: `pnpm games:traces house-always-wins 4000` plays that many games in both.

use std::path::Path;

use house_always_wins::engine::sim::{Act, Sim};

#[test]
fn every_state_is_the_typescript_engines() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |sim: &Sim, act: &Act| sim.after(act));
}
