//! The ruleset tables as Rust (`kit::data`).

use kit::data::build;

#[allow(dead_code)]
#[path = "src/mp/rulesets/tables.rs"]
mod tables;

fn main() {
    build::<tables::Rules>("rules");
}
