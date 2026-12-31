//! Asks what `scripts/web-rs/compare.ts` asked the TypeScript, and holds the answers to its own.

use std::path::Path;

use serde_json::Value;

/// FNV-1a.
fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// As script writes it: a whole number has no point. A very small or very large one is as `tiny` of
/// `compare/base.ts` leaves it.
fn plain(value: Value) -> Value {
    match value {
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 9e15 => Value::from(f as i64),
            Some(f) if f.abs() < 1e-4 || f.abs() >= 9e15 => {
                let bits = f.to_bits();
                Value::from(vec!["tiny".into(), Value::from(bits >> 32), Value::from(bits as u32)])
            }
            _ => Value::Number(n),
        },
        Value::Array(all) => all.into_iter().map(plain).collect(),
        Value::Object(all) => Value::Object(all.into_iter().map(|(key, value)| (key, plain(value))).collect()),
        other => other,
    }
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

const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Bytes as `b64` of `compare/base.ts` writes them.
#[allow(dead_code)]
pub fn bytes(text: &Value) -> Vec<u8> {
    let mut out = Vec::new();
    let (mut held, mut bits) = (0u32, 0);
    for b in text.as_str().unwrap().bytes().filter(|b| *b != b'=') {
        held = held << 6 | DIGITS.iter().position(|d| *d == b).unwrap() as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    out
}

#[allow(dead_code)]
pub fn b64(data: &[u8]) -> String {
    let mut out = String::new();
    for three in data.chunks(3) {
        let all = three.iter().fold(0u32, |all, b| all << 8 | u32::from(*b)) << (8 * (3 - three.len()));
        for i in 0..4 {
            let digit = DIGITS[(all >> (18 - 6 * i)) as usize & 63] as char;
            out.push(if i <= three.len() { digit } else { '=' });
        }
    }
    out
}

/// The same, and only the beginning of what is long.
#[allow(dead_code)]
pub fn shown(data: &[u8]) -> String {
    if data.len() > 3000 { format!("{}:{}", data.len(), b64(&data[..24])) } else { b64(data) }
}
