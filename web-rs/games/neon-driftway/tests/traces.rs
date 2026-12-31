//! The engine is the TypeScript one: `pnpm games:traces neon-driftway 4000` plays that many runs in both.

use std::path::Path;

use neon_driftway::engine::game::{Act, Engine};

#[test]
fn every_state_is_the_typescript_engines() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |engine: &Engine, act: &Act| engine.after(act));
}
