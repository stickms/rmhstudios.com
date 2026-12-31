//! The tables as Rust (`kit::data`).

use kit::data::{List, build};

#[allow(dead_code)]
#[path = "src/engine/tables.rs"]
mod tables;

fn main() {
    build::<tables::Cards>("cards");
    build::<List<tables::Relic>>("relics");
    build::<tables::Enemies>("enemies");
    build::<List<tables::Event>>("events");
    build::<tables::Texts>("texts");
    build::<tables::Art>("art");
}
