//! The tables as Rust (`kit::data`).

use kit::data::build;

#[allow(dead_code)]
#[path = "src/engine/tables.rs"]
mod tables;

#[allow(dead_code)]
#[path = "src/scene/tables.rs"]
mod scene;

fn main() {
    build::<tables::Tables>("tables");
    build::<scene::Scene>("scene");
}
