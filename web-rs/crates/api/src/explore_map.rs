//! Explore's map: each kind of place on the site as a hub, and the things in it around it (`lib/explore-index.ts`). The
//! sums are the TypeScript's, in its order, so that both draw one map.

use std::f64::consts::PI;

use serde::Serialize;

use crate::js::Cut;

/// A thing on the map.
#[derive(Clone, Debug, Serialize)]
pub struct Leaf {
    pub key: String,
    pub title: Cut,
    pub href: String,
    /// Its picture. The outer None where things of its kind have none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<Option<String>>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub round: bool,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Point {
    x: f64,
    y: f64,
}

#[derive(Serialize)]
struct Placed {
    #[serde(flatten)]
    leaf: Leaf,
    wide: Point,
    tall: Point,
}

#[derive(Serialize)]
struct Hub {
    id: &'static str,
    href: &'static str,
    count: usize,
    wide: Point,
    tall: Point,
    leaves: Vec<Placed>,
    /// What the map has no room for.
    rest: Vec<Leaf>,
}

#[derive(Serialize)]
pub struct Stat {
    id: &'static str,
    value: i64,
}

#[derive(Serialize)]
pub struct Map {
    hubs: Vec<Hub>,
    stats: Vec<Stat>,
    ties: Vec<[usize; 2]>,
}

/// Where a hub sits on a wide and on a tall map, as parts of it, and how long its name is.
struct Seat {
    id: &'static str,
    wide: (f64, f64),
    tall: (f64, f64),
    name: f64,
}

const fn seat(id: &'static str, wide: (f64, f64), tall: (f64, f64), name: f64) -> Seat {
    Seat { id, wide, tall, name }
}

const SEATS: [Seat; 8] = [
    seat("games", (0.47, 0.3), (0.32, 0.1), 5.0),
    seat("apps", (0.82, 0.17), (0.7, 0.22), 4.0),
    seat("people", (0.16, 0.19), (0.28, 0.35), 6.0),
    seat("communities", (0.7, 0.55), (0.7, 0.43), 11.0),
    seat("tags", (0.27, 0.6), (0.3, 0.55), 8.0),
    seat("library", (0.86, 0.8), (0.7, 0.67), 7.0),
    seat("writing", (0.55, 0.84), (0.3, 0.8), 7.0),
    seat("posts", (0.15, 0.86), (0.68, 0.92), 5.0),
];

const TIES: [[&str; 2]; 9] = [
    ["games", "apps"],
    ["games", "people"],
    ["people", "tags"],
    ["communities", "tags"],
    ["communities", "library"],
    ["communities", "games"],
    ["writing", "library"],
    ["writing", "posts"],
    ["posts", "tags"],
];

const MOST_LEAVES: usize = 18;

/// How one of the two maps is laid out.
struct Sheet {
    height: f64,
    /// Of the spiral of leaves around a hub.
    base: f64,
    step: f64,
    /// Between a leaf and the edge, and between two leaves.
    margin: f64,
    gap: f64,
    /// Pixels to a unit, where a name is largest.
    scale: f64,
    /// From here on a hub's name is on its left.
    flip: f64,
}

const WIDTH: f64 = 1000.0;
const WIDE: Sheet = Sheet { height: 1000.0, base: 40.0, step: 30.0, margin: 32.0, gap: 50.0, scale: 0.45, flip: 800.0 };
const TALL: Sheet = Sheet { height: 1500.0, base: 70.0, step: 60.0, margin: 56.0, gap: 92.0, scale: 0.34, flip: 600.0 };

/// FNV-1a over the UTF-16 units.
fn hash(text: &str) -> u32 {
    text.encode_utf16().fold(0x811c_9dc5, |hash, unit| (hash ^ u32::from(unit)).wrapping_mul(0x0100_0193))
}

fn round1(n: f64) -> f64 {
    (n * 10.0 + 0.5).floor() / 10.0
}

/// `Math.hypot(x, y)` as V8 has it.
fn hypot(x: f64, y: f64) -> f64 {
    let (x, y) = (x.abs(), y.abs());
    let most = x.max(y);
    if most == 0.0 {
        return 0.0;
    }
    let (mut sum, mut lost) = (0.0, 0.0);
    for n in [x / most, y / most] {
        let part = n * n - lost;
        let next = sum + part;
        lost = (next - sum) - part;
        sum = next;
    }
    f64::sqrt(sum) * most
}

/// Keeps a coordinate on the map.
fn keep(value: f64, most: f64, margin: f64) -> f64 {
    (most - margin).min(margin.max(value))
}

/// A hub's leaves, each a golden angle on from the last and a little further out.
fn spread(sheet: &Sheet, centre: Point, keys: &[String]) -> Vec<Point> {
    let golden = PI * (3.0 - 5f64.sqrt());
    let turn = f64::from(hash(&keys.join("|")) % 360) * (PI / 180.0);
    let place = |(i, key): (usize, &String)| {
        let wobble = f64::from(hash(key) % 1000) / 1000.0;
        let i = i as f64;
        let r = sheet.base + sheet.step * (i + 1.0).sqrt() + wobble * sheet.step * 0.8;
        let a = turn + i * golden + (wobble - 0.5) * 0.5;
        Point {
            x: keep(centre.x + a.cos() * r, WIDTH, sheet.margin),
            y: keep(centre.y + a.sin() * r * 0.9, sheet.height, sheet.margin),
        }
    };
    keys.iter().enumerate().map(place).collect()
}

/// Where a hub's name is, which no leaf may cover: from, to, top and bottom.
fn name_box(sheet: &Sheet, hub: Point, name: f64) -> [f64; 4] {
    let width = 7.2 * name + 5.0;
    let near = (6.0 - 10.0) / sheet.scale;
    let far = (6.0 + width + 10.0) / sheet.scale;
    let (from, to) = if hub.x > sheet.flip { (hub.x - far, hub.x - near) } else { (hub.x + near, hub.x + far) };
    [from, to, hub.y - 22.0 / sheet.scale, hub.y + 14.0 / sheet.scale]
}

/// Pushes leaves that are too close apart, off the hubs and out of their names.
fn relax(sheet: &Sheet, hubs: &[Point], leaves: &mut [Point], boxes: &[[f64; 4]]) {
    for _ in 0..40 {
        let mut moved = false;
        for i in 0..leaves.len() {
            let mut a = leaves[i];
            let others = (0..leaves.len()).filter(|other| *other != i).map(|other| (leaves[other], 2.0));
            for (b, share) in hubs.iter().map(|hub| (*hub, 1.0)).chain(others) {
                let (dx, dy) = (a.x - b.x, a.y - b.y);
                let d = hypot(dx, dy);
                if d >= sheet.gap {
                    continue;
                }
                let (ux, uy) = if d > 0.01 { (dx / d, dy / d) } else { ((i as f64).cos(), (i as f64).sin()) };
                let push = (sheet.gap - d) / share;
                a.x = keep(a.x + ux * push, WIDTH, sheet.margin);
                a.y = keep(a.y + uy * push, sheet.height, sheet.margin);
                moved = true;
            }
            for [from, to, top, bottom] in boxes {
                if a.x <= *from || a.x >= *to || a.y <= *top || a.y >= *bottom {
                    continue;
                }
                let up = a.y - top < bottom - a.y;
                a.y = if up { *top } else { *bottom };
                if a.y < sheet.margin || a.y > sheet.height - sheet.margin {
                    a.y = if up { *bottom } else { *top };
                }
                moved = true;
            }
            leaves[i] = a;
        }
        if !moved {
            break;
        }
    }
    for leaf in leaves {
        *leaf = Point { x: round1(leaf.x), y: round1(leaf.y) };
    }
}

/// One of the two maps: a point for each hub, and one for each leaf, hub after hub.
fn lay(sheet: &Sheet, seats: &[(&Seat, (f64, f64), &[String])]) -> (Vec<Point>, Vec<Point>) {
    let at = |(x, y): (f64, f64)| Point { x: x * WIDTH, y: y * sheet.height };
    let hubs: Vec<Point> =
        seats.iter().map(|(_, place, _)| at(*place)).map(|hub| Point { x: round1(hub.x), y: round1(hub.y) }).collect();
    let mut leaves: Vec<Point> = seats.iter().flat_map(|(_, place, keys)| spread(sheet, at(*place), keys)).collect();
    let boxes: Vec<_> = seats.iter().zip(&hubs).map(|((seat, ..), hub)| name_box(sheet, *hub, seat.name)).collect();
    relax(sheet, &hubs, &mut leaves, &boxes);
    (hubs, leaves)
}

impl Map {
    /// `layoutExploreIndex`, and the numbers that are known and not zero. `hubs` are in the order of `SEATS`.
    pub fn of(hubs: [(&'static str, Vec<Leaf>); 8], stats: [(&'static str, Option<i64>); 3]) -> Map {
        let full: Vec<_> = SEATS.iter().zip(hubs).filter(|(_, (_, leaves))| !leaves.is_empty()).collect();
        let keys: Vec<Vec<String>> = full
            .iter()
            .map(|(seat, (_, leaves))| {
                leaves.iter().take(MOST_LEAVES).map(|leaf| format!("{}:{}", seat.id, leaf.key)).collect()
            })
            .collect();
        let seats = |place: fn(&Seat) -> (f64, f64)| -> Vec<_> {
            full.iter().zip(&keys).map(|((seat, _), keys)| (*seat, place(seat), keys.as_slice())).collect()
        };
        let (wide_hubs, wide) = lay(&WIDE, &seats(|seat| seat.wide));
        let (tall_hubs, tall) = lay(&TALL, &seats(|seat| seat.tall));
        let names: Vec<&str> = full.iter().map(|(seat, _)| seat.id).collect();
        let at = |name: &str| names.iter().position(|known| *known == name);
        let ties = TIES.iter().filter_map(|[a, b]| Some([at(a)?, at(b)?])).collect();
        let mut points = wide.into_iter().zip(tall);
        let hubs = full.into_iter().enumerate().map(|(at, (seat, (href, mut leaves)))| {
            let count = leaves.len();
            let rest = leaves.split_off(count.min(MOST_LEAVES));
            let place = |(leaf, (wide, tall))| Placed { leaf, wide, tall };
            let leaves = leaves.into_iter().zip(points.by_ref()).map(place).collect();
            Hub { id: seat.id, href, count, wide: wide_hubs[at], tall: tall_hubs[at], leaves, rest }
        });
        let hubs = hubs.collect();
        let known = |(id, value): (_, Option<i64>)| value.filter(|value| *value > 0).map(|value| Stat { id, value });
        Map { hubs, stats: stats.into_iter().filter_map(known).collect(), ties }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_leaf_covers_another() {
        let leaves = |n: usize| -> Vec<Leaf> {
            let leaf = |i| Leaf {
                key: format!("k{i}"),
                title: Cut::whole("t").unwrap(),
                href: String::new(),
                image: None,
                round: false,
            };
            (0..n).map(leaf).collect()
        };
        let hubs = [30, 5, 0, 18, 1, 2, 3, 0].map(|n| ("/", leaves(n)));
        let map = Map::of(hubs, [("people", Some(3)), ("posts", None), ("games", Some(0))]);
        assert_eq!((map.hubs.len(), map.stats.len(), map.hubs[0].rest.len(), map.hubs[0].count), (6, 1, 12, 30));
        let points: Vec<Point> = map.hubs.iter().flat_map(|hub| hub.leaves.iter().map(|leaf| leaf.wide)).collect();
        let near = |i: usize| points[..i].iter().any(|b| hypot(points[i].x - b.x, points[i].y - b.y) < 20.0);
        assert!((0..points.len()).all(|i| !near(i)));
        assert_eq!(map.ties, [[0, 1], [2, 3], [2, 4], [2, 0], [5, 4]]);
    }
}
