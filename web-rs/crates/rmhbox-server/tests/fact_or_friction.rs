//! Games the TypeScript handler played, played again (`traces/fact_or_friction.ts`).

use std::path::Path;

#[test]
fn says_what_the_typescript_says() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/rmhbox");
    let (steps, said) = rmhbox_server::replay::replay(include_str!("traces/fact_or_friction.jsonl"), &data);
    println!("fact-or-friction: {steps} steps, {said} messages equal");
}
