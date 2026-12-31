//! The tables as Rust (`kit::data`).

use kit::data::{List, Text, build};

#[allow(dead_code)]
#[path = "src/engine/tables.rs"]
mod tables;

fn main() {
    build::<List<tables::Level>>("levels");
    build::<List<(Text, tables::Template)>>("templates");
    build::<List<List<tables::Entry>>>("pools");
    build::<tables::Paints>("paints");
    build::<tables::Icons>("icons");
}
