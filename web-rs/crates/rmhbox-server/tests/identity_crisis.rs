//! The TypeScript's recorded games, played again (`traces/identity_crisis.ts`).

use std::path::Path;

#[test]
fn says_what_the_typescript_says() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/rmhbox");
    let (steps, said) = rmhbox_server::replay::replay(include_str!("traces/identity_crisis.jsonl"), &data);
    println!("identity_crisis: {steps} steps, {said} messages");
}
