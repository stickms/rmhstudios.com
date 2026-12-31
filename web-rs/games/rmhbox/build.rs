//! The drawings as Rust (`kit::data`).

use kit::data::{Map, Text, build};

fn main() {
    build::<Map<Text>>("icons");
}
