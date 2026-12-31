//! The tables as Rust (`kit::data`).

use kit::data::{List, build};

#[allow(dead_code)]
#[path = "src/engine/tables.rs"]
mod tables;

fn main() {
    build::<List<tables::Source>>("sources");
    build::<List<tables::Blessing>>("blessings");
    build::<List<tables::Legacy>>("legacy");
    build::<List<tables::Trophy>>("trophies");
    build::<tables::World>("world");
}
