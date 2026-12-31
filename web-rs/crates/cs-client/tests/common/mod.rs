//! The made-up map of the recordings: a room with two bomb sites, and its mesh.

#![allow(dead_code)]

use serde_json::Value as Json;
use source_bots::nav::{NavMesh, decode_nav_mesh};
use source_cs::data::WeaponTable;
use source_formats::keyvalues::BspEntity;
use source_sim::Vec3;
use source_sim::game::testworld::{BoxWorld, Brush, box_brush};
use source_sim::game::world::Map;
use std::sync::Arc;

pub fn list(v: &Json) -> &[Json] {
    v.as_array().unwrap()
}
pub fn num(v: &Json) -> f64 {
    v.as_f64().unwrap()
}
fn text(v: &Json) -> String {
    v.as_str().unwrap().to_owned()
}
pub fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

pub struct Room {
    pub doc: Json,
    brushes: Vec<Brush>,
    pub entities: Vec<BspEntity>,
    pub nav: Arc<NavMesh>,
    pub items: Arc<WeaponTable>,
}

impl Room {
    /// `FIXTURES=<dir>` reads a longer recording.
    pub fn read() -> Self {
        let here = env!("CARGO_MANIFEST_DIR");
        let from = std::env::var("FIXTURES").unwrap_or(format!("{here}/tests/fixtures"));
        let doc: Json = serde_json::from_str(&read(&format!("{from}/bots.json"))).unwrap();
        let items = read(&format!("{here}/../source-cs/tests/fixtures/weapons.json"));
        let brush = |b: &Json| {
            let n: Vec<f64> = list(b)[..6].iter().map(num).collect();
            let walls = box_brush(Vec3::new(n[0], n[1], n[2]), Vec3::new(n[3], n[4], n[5]));
            Brush { surface_name: text(&b[6]).as_str().into(), ..walls }
        };
        let pairs = |e: &Json| list(e).iter().map(|p| (text(&p[0]), text(&p[1]))).collect();
        let nav = text(&doc["nav"]);
        let byte = |at: usize| u8::from_str_radix(&nav[at * 2..at * 2 + 2], 16).unwrap();
        let nav: Vec<u8> = (0..nav.len() / 2).map(byte).collect();
        Self {
            brushes: list(&doc["brushes"]).iter().map(brush).collect(),
            entities: list(&doc["entities"]).iter().map(|e| BspEntity { props: pairs(e) }).collect(),
            nav: Arc::new(decode_nav_mesh(&nav).unwrap()),
            items: Arc::new(WeaponTable::from_json(&items).unwrap()),
            doc,
        }
    }

    pub fn map(&self) -> Map {
        Map::Still(Box::new(BoxWorld::new(self.brushes.clone())))
    }
}
