//! The tables as Rust (`kit::data`).

use kit::data::build;

#[allow(dead_code)]
#[path = "src/engine/tables.rs"]
mod tables;

fn main() {
    build::<tables::Rules>("rules");
    build::<tables::Looks>("looks");
    build::<tables::Art>("art");
}
