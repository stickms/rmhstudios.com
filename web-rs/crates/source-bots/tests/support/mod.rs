//! The reader of what `traces/*.ts` records, and a map from its file.

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;
use source_bots::path::PathWorld;
use source_formats::bsp::{BspFile, parse_bsp};
use source_sim::collision::map::{MapCollision, MapCollisionOptions};
use source_sim::collision::{CollisionWorld, MapWorld};

/// FNV-1a over the little-endian bytes of each number; -0 counts as 0 and every NaN as one NaN.
pub fn hash(values: &[f64]) -> f64 {
    let mut h = 0x811c_9dc5_u32;
    for &v in values {
        let v = if v.is_nan() { f64::from_bits(0x7ff8_0000_0000_0000) } else { v + 0.0 };
        for b in v.to_le_bytes() {
            h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
    }
    h.into()
}

pub fn hash_string(s: &str) -> f64 {
    hash(&s.encode_utf16().map(f64::from).collect::<Vec<_>>())
}

/// Where the recordings are: `FIXTURES` is a folder with others than those kept.
fn folder() -> PathBuf {
    let kept = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    std::env::var_os("FIXTURES").map_or(kept, PathBuf::from)
}

pub fn fixture(name: &str) -> Value {
    let path = folder().join(format!("{name}.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

pub fn read_map(name: &Value) -> (Arc<BspFile>, MapCollision) {
    let bytes = std::fs::read(folder().join(name.as_str().unwrap())).unwrap();
    let bsp = parse_bsp(&bytes).unwrap();
    let map = MapCollision::new(&bsp, MapCollisionOptions::default());
    (Arc::new(bsp), map)
}

pub fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
pub fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("a number: {v}"))
}
pub fn nums(v: &Value) -> Vec<f64> {
    list(v).iter().map(num).collect()
}

/// mulberry32, as `traces/record.ts` has it.
pub fn rng(seed: u32) -> impl FnMut() -> f64 {
    let mut a = seed;
    move || {
        a = a.wrapping_add(0x6d2b_79f5);
        let mut t = a;
        t = (t ^ t >> 15).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ t >> 7).wrapping_mul(t | 61));
        f64::from(t ^ t >> 14) / 4_294_967_296.0
    }
}

/// A map and a clock.
pub struct Still {
    pub map: MapCollision,
    pub curtime: f64,
}

impl PathWorld for Still {
    fn curtime(&self) -> f64 {
        self.curtime
    }
    fn tick_count(&self) -> i64 {
        0
    }
    fn map(&self) -> &dyn CollisionWorld {
        &self.map
    }
    fn brushes(&self) -> Option<&dyn MapWorld> {
        Some(&self.map)
    }
}
