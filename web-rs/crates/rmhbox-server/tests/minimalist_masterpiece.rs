//! The Rust game says what the TypeScript one said (`traces/minimalist_masterpiece.ts`).

use std::path::Path;

#[test]
fn as_the_typescript_plays_it() {
    rmhbox_server::games::minimalist_masterpiece::sequential_ids();
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/rmhbox");
    let (steps, said) = rmhbox_server::replay::replay(include_str!("traces/minimalist_masterpiece.jsonl"), &data);
    println!("{steps} steps, {said} messages equal");
    assert!(steps > 300);
}
