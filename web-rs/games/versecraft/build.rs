//! The tables as Rust (`kit::data`).

use kit::data::{List, build};

#[allow(dead_code)]
#[path = "src/engine/tables.rs"]
mod tables;

fn main() {
    build::<List<tables::WordRow>>("words");
    build::<tables::Cast>("cast");
    build::<tables::Progress>("progress");
    build::<List<tables::Chapter>>("chapters");
    build::<tables::Sprites>("sprites");
    build::<tables::Banks>("banks");
    build::<tables::Lines>("lines");
    build::<tables::Craft>("craft");
    build::<tables::Scenery>("scenery");
}
