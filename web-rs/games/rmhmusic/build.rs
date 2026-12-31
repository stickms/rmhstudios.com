//! The tables as Rust (`kit::data`).

use kit::data::build;

#[allow(dead_code)]
#[path = "src/engine/content/tables.rs"]
mod tables;

fn main() {
    build::<tables::Paths>("path");
}
