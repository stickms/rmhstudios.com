//! The tables as Rust (`kit::data`).

use kit::data::{List, Map, Text, build};

#[allow(dead_code)]
#[path = "src/engine/tables.rs"]
mod tables;

fn main() {
    build::<List<tables::Template>>("pool");
    build::<Map<List<Text>>>("words");
}
