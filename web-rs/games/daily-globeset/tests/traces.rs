//! The rules are the TypeScript ones: `pnpm games:traces daily-globeset 4000` plays that many runs in both.

use std::path::Path;

use daily_globeset::engine::play::{Act, Play};

#[test]
fn every_state_is_the_typescript_engines() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |play: &Play, act: &Act| play.after(act));
}
