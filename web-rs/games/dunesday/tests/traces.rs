//! The plan engine is the TypeScript one: `pnpm games:traces dunesday 2000` reads and plans that many stored values in
//! both.

use std::path::Path;

use dunesday::engine::schedule::{self, Plan};
use dunesday::engine::state::{Progress, State};
use dunesday::engine::value::Object;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Followed {
    state: State,
    plan: Plan,
    progress: Progress,
}

#[derive(Debug, Deserialize)]
struct Act {
    raw: String,
    today: String,
}

#[test]
fn every_plan_is_the_typescripts() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |_: &Followed, act: &Act| {
        let state = State::hydrate(&Object::read(&act.raw), &act.today);
        let plan = schedule::build(&state.remaining(), &state.effective(&act.today));
        let progress = state.progress(&act.today);
        Some(Followed { state, plan, progress })
    });
}
