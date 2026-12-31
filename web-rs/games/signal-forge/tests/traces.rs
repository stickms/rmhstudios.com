//! The engine is the TypeScript one: `pnpm games:traces signal-forge 4000` plays that many games in both.

use std::path::Path;

use signal_forge::engine::run::Action;
use signal_forge::engine::state::Run;

#[test]
fn every_state_is_the_typescript_engines() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |run: &Run, act: &Action| run.after(act));
}
