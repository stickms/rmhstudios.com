//! The world is the TypeScript one: `pnpm games:traces keelsong 400` plays that many expeditions in both.

use std::path::Path;

use keelsong::engine::world::{Act, World};

#[test]
fn every_state_is_the_typescript_worlds() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |world: &World, act: &Act| world.after(act));
}
