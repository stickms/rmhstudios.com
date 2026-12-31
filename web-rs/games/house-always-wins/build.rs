//! The tables as Rust (`kit::data`).

use kit::data::{List, Map, build};

#[allow(dead_code)]
#[path = "src/engine/tables.rs"]
mod tables;

fn main() {
    build::<List<tables::Room>>("rooms");
    build::<tables::Words>("words");
    build::<tables::Art>("art");
    build::<Map<tables::Talk>>("dialogues");
}
