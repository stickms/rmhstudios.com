//! The tables as Rust (`kit::data`).

use kit::data::{List, Text, build};

#[allow(dead_code)]
#[path = "src/engine/tables.rs"]
mod tables;

fn main() {
    build::<List<(Text, List<tables::Lesson>)>>("courses");
    build::<List<Text>>("words");
    build::<List<(Text, List<Text>)>>("rows");
    build::<List<(Text, List<Text>)>>("heat");
    build::<List<(Text, List<(Text, u8, u8, bool)>)>>("places");
    build::<Text>("order");
    build::<List<Text>>("passages");
    build::<List<(Text, Text)>>("icons");
}
