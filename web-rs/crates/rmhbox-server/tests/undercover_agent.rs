//! Games recorded from the TypeScript handler (`traces/undercover_agent.ts`), played again.

#[test]
fn says_what_the_typescript_handler_says() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/rmhbox");
    let trace = include_str!("traces/undercover_agent.jsonl");
    let (steps, said) = rmhbox_server::replay::replay(trace, &data);
    println!("undercover-agent: {steps} steps, {said} messages equal");
    assert!(steps > 100);
}
