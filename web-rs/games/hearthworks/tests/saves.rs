//! The save reader is the TypeScript one: `saves.ts` writes saves, sound and spoiled, with what it makes of each.
//! `SAVES` names another file of them.

use std::path::Path;

use hearthworks::engine::save::{decode_world, encode_world};
use serde_json::Value;

/// As serde_json prints both sides, so that 3 and 3.0 are one number.
fn plain(v: Value) -> Value {
    match v {
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() <= 9e15 => Value::from(f as i64),
            _ => Value::Number(n),
        },
        Value::Array(a) => a.into_iter().map(plain).collect(),
        Value::Object(o) => o.into_iter().map(|(k, v)| (k, plain(v))).collect(),
        other => other,
    }
}

#[test]
fn every_save_opens_as_the_typescript_opens_it() {
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/saves.jsonl");
    let file = std::env::var("SAVES").unwrap_or_else(|_| kept.display().to_string());
    let text = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{file}: {error}"));
    let (mut opened, mut refused) = (0, 0);
    let mut wrong = Vec::new();
    for (line, case) in text.lines().enumerate() {
        let (version, body, expected): (u8, String, Value) =
            serde_json::from_str(case).unwrap_or_else(|error| panic!("line {line}: {error}"));
        let bytes = [b"HWLD".as_slice(), &[version], body.as_bytes()].concat();
        let got = match decode_world(&bytes) {
            Ok(world) => {
                opened += 1;
                let written = encode_world(&world).expect("a world is JSON");
                assert_eq!(decode_world(&written), Ok(world), "line {line}: not read back as written");
                serde_json::from_slice(&written[5..]).expect("JSON")
            }
            Err(error) => {
                refused += 1;
                Value::String(error.message())
            }
        };
        if plain(got.clone()) != plain(expected.clone()) {
            let cut = |v: &Value| v.to_string().chars().take(200).collect::<String>();
            wrong.push(format!("line {line} (version {version}): Rust {}, TypeScript {}", cut(&got), cut(&expected)));
        }
    }
    println!("{opened} saves opened alike, {refused} refused alike");
    assert!(wrong.is_empty(), "{} differ:\n{}", wrong.len(), wrong[..wrong.len().min(8)].join("\n"));
}
