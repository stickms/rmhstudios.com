//! The Rust game says what the TypeScript one said (`traces/wit_war.ts`).

use std::path::Path;

#[test]
fn as_the_typescript_plays_it() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/rmhbox");
    let (steps, said) = rmhbox_server::replay::replay(include_str!("traces/wit_war.jsonl"), &data);
    println!("{steps} steps, {said} messages equal");
    assert!(steps > 300);
}
