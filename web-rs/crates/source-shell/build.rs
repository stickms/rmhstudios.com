//! The table as Rust (`kit::data`).

#[allow(dead_code)]
#[path = "src/tables.rs"]
mod tables;

fn main() {
    kit::data::build::<tables::Drawings>("shell");
}
