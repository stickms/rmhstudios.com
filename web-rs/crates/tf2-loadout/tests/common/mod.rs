//! Asks what `scripts/web-rs/compare.ts` asked the TypeScript, and holds the answers to its own.

use std::path::Path;

use serde::Serialize;
use serde_json::Value;

/// FNV-1a.
fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// As script writes it: a whole number has no point.
fn plain(value: Value) -> Value {
    match value {
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 9e15 => Value::from(f as i64),
            _ => Value::Number(n),
        },
        Value::Array(all) => all.into_iter().map(plain).collect(),
        Value::Object(all) => Value::Object(all.into_iter().map(|(key, value)| (key, plain(value))).collect()),
        other => other,
    }
}

#[allow(dead_code)]
pub fn json(value: impl Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

/// A number with the decimals `near` of `compare/base.ts` leaves it.
#[allow(dead_code)]
pub fn near(v: f64) -> Value {
    if !v.is_finite() {
        return Value::Null;
    }
    let mut scale = 1e4;
    while v.abs() * scale > 1e8 {
        scale /= 10.0;
    }
    json((v * scale + 0.3719).floor())
}

/// JSON that is a text in a question, so that the names in it keep their order.
#[allow(dead_code)]
pub fn read<T: serde::de::DeserializeOwned>(text: &Value) -> T {
    kit::json::read(text.as_str().unwrap()).unwrap()
}

pub fn compare(area: &str, answer: impl Fn(&Value) -> Value) {
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases").join(format!("{area}.jsonl"));
    let file = std::env::var("CASES").map_or(kept, Into::into);
    let why = std::env::var("WHY").ok().and_then(|at| at.parse::<usize>().ok());
    let text = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    let mut wrong = Vec::new();
    let mut count = 0;
    for (at, line) in text.lines().enumerate() {
        let case: Value = serde_json::from_str(line).unwrap();
        let got = plain(answer(&case["ask"])).to_string();
        if why == Some(at) {
            std::fs::write(std::env::var("WHY_OUT").unwrap(), &got).unwrap();
        }
        if case["got"] != hash(&got) {
            wrong.push(format!("{at}: {}", case["ask"].to_string().chars().take(200).collect::<String>()));
        }
        count += 1;
    }
    println!("{area}: {} of {count} answers are the TypeScript's", count - wrong.len());
    let first: Vec<_> = wrong.iter().take(12).cloned().collect();
    assert!(
        wrong.is_empty() && count > 0,
        "{} differ (see one with --why <number>):\n{}",
        wrong.len(),
        first.join("\n")
    );
}
