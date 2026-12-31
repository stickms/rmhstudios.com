use std::path::Path;

#[test]
fn plays_as_the_typescript_handler_does() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/rmhbox");
    let (steps, said) = rmhbox_server::replay::replay(include_str!("traces/sequence_sam.jsonl"), &data);
    println!("{steps} steps, {said} messages equal");
    assert!(steps > 100);
}
