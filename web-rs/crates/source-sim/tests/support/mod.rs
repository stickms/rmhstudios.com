//! The reader of what `traces/*.ts` records.

#![allow(dead_code)]

use serde_json::Value;

/// FNV-1a over the little-endian bytes of each number; -0 counts as 0 and every NaN as one NaN.
pub fn hash_from(values: &[f64], mut h: u32) -> u32 {
    for &v in values {
        let v = if v.is_nan() { f64::from_bits(0x7ff8_0000_0000_0000) } else { v + 0.0 };
        for b in v.to_le_bytes() {
            h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
    }
    h
}

pub fn hash(values: &[f64]) -> u32 {
    hash_from(values, 0x811c_9dc5)
}

pub fn hash_string(s: &str) -> f64 {
    let codes: Vec<f64> = s.encode_utf16().map(f64::from).collect();
    f64::from(hash(&codes))
}

pub fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap()
}

pub fn list(v: &Value) -> &[Value] {
    v.as_array().expect("a list")
}

pub fn num(v: &Value) -> f64 {
    v.as_f64().expect("a number")
}

pub fn nums(v: &Value) -> Vec<f64> {
    list(v).iter().map(num).collect()
}
