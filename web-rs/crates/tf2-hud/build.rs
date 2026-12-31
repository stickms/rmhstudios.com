//! The tables as Rust (`kit::data`).

use kit::data::{List, build};

#[allow(dead_code)]
#[path = "src/tables.rs"]
mod tables;

fn main() {
    build::<tables::Play>("play");
    build::<tables::Pages>("pages");
    build::<List<tables::Language>>("languages");
    build::<tables::Words>("words");
    build::<List<u32>>("shaped");
}
