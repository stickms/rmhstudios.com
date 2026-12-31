//! `engine/spatial-hash.ts`, with the same order of results: by cx, then cy, then insertion, each item once.
//!
//! The TypeScript holds references; this holds copies. `T` is what a query gives back: `DestructibleProp` for the prop
//! hashes (props never move), a `u32` (an id or an index into `world.enemies`, the builder's choice) for others. Where
//! the items may move between insert and query (the TypeScript then tests the new position, in the old cells), use
//! [`SpatialHash::query_live`].

use std::collections::HashMap;

#[derive(Clone, Copy, Debug)]
struct Entry<T> {
    item: T,
    x: f64,
    y: f64,
    radius: f64,
    min_cx: i64,
    min_cy: i64,
}

#[derive(Clone, Debug)]
pub struct SpatialHash<T: Copy> {
    cell_size: f64,
    entries: Vec<Entry<T>>,
    cells: HashMap<(i64, i64), Vec<u32>>,
}

impl<T: Copy> SpatialHash<T> {
    pub fn new(cell_size: f64) -> Self {
        Self { cell_size, entries: Vec::new(), cells: HashMap::new() }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.cells.clear();
    }

    fn cell(&self, v: f64) -> i64 {
        (v / self.cell_size).floor() as i64
    }

    pub fn insert(&mut self, item: T, x: f64, y: f64, radius: f64) {
        let (min_cx, max_cx) = (self.cell(x - radius), self.cell(x + radius));
        let (min_cy, max_cy) = (self.cell(y - radius), self.cell(y + radius));
        let at = self.entries.len() as u32;
        self.entries.push(Entry { item, x, y, radius, min_cx, min_cy });
        for cx in min_cx..=max_cx {
            for cy in min_cy..=max_cy {
                self.cells.entry((cx, cy)).or_default().push(at);
            }
        }
    }

    pub fn query(&self, x: f64, y: f64, radius: f64) -> Vec<T> {
        let mut out = Vec::new();
        self.each(x, y, radius, |e| (e.x, e.y, e.radius), &mut out);
        out
    }

    /// As [`SpatialHash::query`], with each item's place as it is now: `now` gives x, y, radius.
    pub fn query_live(&self, x: f64, y: f64, radius: f64, now: impl Fn(T) -> (f64, f64, f64)) -> Vec<T> {
        let mut out = Vec::new();
        self.each(x, y, radius, |e| now(e.item), &mut out);
        out
    }

    fn each(&self, x: f64, y: f64, radius: f64, place: impl Fn(&Entry<T>) -> (f64, f64, f64), out: &mut Vec<T>) {
        let (min_cx, max_cx) = (self.cell(x - radius), self.cell(x + radius));
        let (min_cy, max_cy) = (self.cell(y - radius), self.cell(y + radius));
        for cx in min_cx..=max_cx {
            for cy in min_cy..=max_cy {
                let Some(cell) = self.cells.get(&(cx, cy)) else { continue };
                for &at in cell {
                    let e = &self.entries[at as usize];
                    if (cx != min_cx && cx != e.min_cx) || (cy != min_cy && cy != e.min_cy) {
                        continue;
                    }
                    let (ex, ey, er) = place(e);
                    let (dx, dy, r) = (ex - x, ey - y, er + radius);
                    if dx * dx + dy * dy <= r * r {
                        out.push(e.item);
                    }
                }
            }
        }
    }
}
