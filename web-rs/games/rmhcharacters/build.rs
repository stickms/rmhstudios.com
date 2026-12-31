//! The rules data as Rust (`kit::data`).

use kit::data::build;

#[allow(dead_code, unused_imports)]
#[path = "src/engine/tables.rs"]
mod tables;

fn main() {
    build::<tables::Dnd5eData>("dnd5e");
    build::<tables::Pf2eData>("pf2e");
}
