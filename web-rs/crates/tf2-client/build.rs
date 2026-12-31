//! The tables as Rust (`kit::data`).

use kit::data::build;

#[allow(dead_code)]
#[path = "src/tables.rs"]
mod tables;

fn main() {
    build::<tables::Options>("options");
    build::<tables::Feed>("feed");
}
