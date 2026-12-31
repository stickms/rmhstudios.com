//! The sums are the TypeScript engine's: `pnpm games:traces rmexchange 4000` plays that many games in both.

use std::path::Path;

use rmexchange::engine::calc::{Act, Said, answer};

#[test]
fn every_answer_is_the_typescript_engines() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |_: &Said, act: &Act| Some(answer(act)));
}
