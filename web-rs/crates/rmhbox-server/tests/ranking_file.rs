//! Ranking File, played again as `traces/ranking_file.ts` recorded it.

#[test]
fn plays_as_the_typescript() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/rmhbox");
    let (steps, said) = rmhbox_server::replay::replay(include_str!("traces/ranking_file.jsonl"), &data);
    assert!(steps > 100 && said > 1000, "{steps} steps, {said} messages");
}
