//! The tables as Rust (`kit::data`): the play crate's, from the play crate's files.

use kit::data::{List, build};

#[allow(dead_code)]
#[path = "../slice-it/src/engine/tables.rs"]
mod tables;

fn main() {
    build::<List<tables::HitSound>>("hit_sounds");
}
