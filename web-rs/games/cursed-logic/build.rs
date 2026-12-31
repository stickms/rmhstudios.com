//! The tables as Rust (`kit::data`).

use kit::data::{Map, Text, build};

#[allow(dead_code)]
#[path = "src/engine/tables.rs"]
mod tables;

fn main() {
    build::<tables::Rules>("rules");
    build::<tables::Art>("art");
    build::<Map<Text>>("words");
}
