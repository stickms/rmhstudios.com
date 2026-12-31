//! The tables as Rust (`kit::data`).

use kit::data::{List, build};

#[allow(dead_code)]
#[path = "src/engine/tables.rs"]
mod tables;

fn main() {
    build::<List<tables::HitSound>>("hit_sounds");
}
