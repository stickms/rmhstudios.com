//! The tables as Rust (`kit::data`).

use kit::data::{List, Map, Text, build};

#[allow(dead_code)]
#[path = "src/engine/ids.rs"]
mod ids;
#[allow(dead_code)]
#[path = "src/engine/tables.rs"]
mod tables;

fn main() {
    build::<Map<[Text; 2]>>("icons");
    build::<Map<Text>>("art");
    build::<Map<Text>>("palette");
    build::<Map<List<tables::Part>>>("models");
    build::<List<tables::Look>>("looks");
    build::<List<tables::Building>>("buildings");
    build::<List<tables::Crop>>("crops");
    build::<List<tables::Item>>("items");
    build::<List<tables::Recipe>>("recipes");
    build::<List<tables::Weapon>>("weapons");
    build::<List<tables::Officer>>("officers");
    build::<List<tables::Zone>>("zones");
    build::<List<tables::Utility>>("utilities");
    build::<List<tables::CityEvent>>("events");
    build::<List<tables::Milestone>>("milestones");
    build::<List<tables::Skin>>("skins");
}
