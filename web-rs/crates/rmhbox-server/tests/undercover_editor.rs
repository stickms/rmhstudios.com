//! Undercover Editor, played again as `traces/undercover_editor.ts` recorded it.

#[test]
fn plays_as_the_typescript() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/rmhbox");
    let (steps, said) = rmhbox_server::replay::replay(include_str!("traces/undercover_editor.jsonl"), &data);
    assert!(steps > 300 && said > 2000, "{steps} steps, {said} messages");
}
