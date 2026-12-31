//! The tables as Rust (`kit::data`).

use kit::data::{List, Text, build};

#[allow(dead_code)]
#[path = "src/engine/tables.rs"]
mod tables;

fn main() {
    build::<tables::Keypad>("keys");
    build::<List<tables::Unit>>("units");
    build::<List<Text>>("examples");
    build::<List<tables::Icon>>("icons");
}
