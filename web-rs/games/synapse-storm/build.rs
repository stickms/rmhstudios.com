//! The tables as Rust (`kit::data`).

use kit::data::build;

#[allow(dead_code)]
#[path = "src/engine/tables.rs"]
mod tables;

fn main() {
    build::<tables::Words>("words");
    build::<tables::Texts>("texts");
    build::<tables::Art>("art");
}
