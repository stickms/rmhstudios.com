//! The merge rules are `cloud.ts`'s: `data/cases.json` is what it makes of 240 pairs of copies (`tables.ts`).

use house_always_wins::engine::cloud::{Choice, Save, choose, figures, monotonic, parse_save};
use serde_json::Value;

fn read(side: &Value) -> Option<Save> {
    let text = side["raw"].to_string();
    let parsed = parse_save(&text);
    let script = &side["parsed"];
    assert_eq!(parsed.is_some(), !script.is_null(), "{text}");
    if let Some(save) = &parsed {
        let up: Vec<f64> = serde_json::from_value(side["up"].clone()).unwrap();
        assert_eq!(monotonic(save).to_vec(), up, "{text}");
        let f = figures(save);
        let said = &side["figures"];
        assert_eq!(f.slot.word(), said["slot"].as_str().unwrap(), "{text}");
        let numbers = [
            (f.rooms, "rooms"),
            (f.chips, "chips"),
            (f.debt, "debt"),
            (f.keys, "keys"),
            (f.abilities, "abilities"),
            (f.cycles, "cycles"),
            (f.saved_at, "savedAt"),
        ];
        for (ours, name) in numbers {
            assert_eq!(ours, said[name].as_f64().unwrap(), "{name} of {text}");
        }
        assert_eq!(save.resets, script["resets"].as_f64().unwrap(), "{text}");
    }
    parsed
}

#[test]
fn every_pair_is_judged_as_the_typescript_judges_it() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("../data/cases.json")).unwrap();
    let mut seen = [0; 4];
    let mut broken = 0;
    for case in &cases {
        let (a, b) = (read(&case["a"]), read(&case["b"]));
        broken += usize::from(a.is_none()) + usize::from(b.is_none());
        let choice = choose(a.as_ref(), b.as_ref());
        let word = match choice {
            Choice::None => "none",
            Choice::Local => "local",
            Choice::Cloud => "cloud",
            Choice::Conflict => "conflict",
        };
        assert_eq!(word, case["choice"].as_str().unwrap(), "{} / {}", case["a"]["raw"], case["b"]["raw"]);
        seen[choice as usize] += 1;
    }
    println!("{} pairs, {broken} broken copies; none/local/cloud/conflict {seen:?}", cases.len());
    assert!(broken > 50 && seen.iter().all(|&n| n > 0));
}
