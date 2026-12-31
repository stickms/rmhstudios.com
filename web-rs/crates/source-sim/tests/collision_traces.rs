//! MapCollision against the TypeScript's: tests/record-collision.ts writes seeded brush worlds and every answer, and
//! this replays them. Every number must be the same. `COLLISION_TRACES=file` replays another recording, as
//! `tsx record-collision.ts 100 2000 file` makes.

use source_formats::bsp::*;
use source_formats::displacement::DisplacementSurface;
use source_formats::keyvalues::BspEntity;
use source_formats::math::{Vec3, vec3};
use source_sim::collision::convex::{convex_hull, hull_planes};
use source_sim::collision::map::{MapCollision, MapCollisionOptions, StaticPropOptions};
use source_sim::collision::{BrushModelState, CollisionWorld, MapWorld};
use source_sim::types::TraceResult;

struct Words<'a> {
    words: std::str::SplitAsciiWhitespace<'a>,
}

impl<'a> Words<'a> {
    fn new(line: &'a str) -> Self {
        Words { words: line.split_ascii_whitespace() }
    }
    fn word(&mut self) -> &'a str {
        self.words.next().expect("a line is short")
    }
    fn f(&mut self) -> f64 {
        let w = self.word();
        w.parse().unwrap_or_else(|_| panic!("not a number: {w}"))
    }
    fn i(&mut self) -> i64 {
        let w = self.word();
        w.parse().unwrap_or_else(|_| panic!("not an integer: {w}"))
    }
    fn n(&mut self) -> usize {
        self.i() as usize
    }
    fn v(&mut self) -> Vec3 {
        let x = self.f();
        let y = self.f();
        vec3(x, y, self.f())
    }
    fn floats(&mut self) -> Vec<f64> {
        let n = self.n();
        (0..n).map(|_| self.f()).collect()
    }
}

struct Lines<'a> {
    lines: std::iter::Peekable<std::iter::Enumerate<std::str::Lines<'a>>>,
}

impl<'a> Lines<'a> {
    fn next(&mut self) -> Words<'a> {
        Words::new(self.lines.next().expect("the recording is short").1)
    }
    /// A section's heading: its name and its length.
    fn section(&mut self, name: &str) -> (usize, Words<'a>) {
        let mut w = self.next();
        assert_eq!(w.word(), name);
        (w.n(), w)
    }
}

fn read_bsp(l: &mut Lines<'_>) -> (BspFile, Vec<Option<DisplacementSurface>>) {
    let mut bsp = BspFile::default();
    let (n, _) = l.section("planes");
    bsp.planes.count = n;
    for _ in 0..n {
        let mut w = l.next();
        for _ in 0..3 {
            bsp.planes.normal.push(w.f() as f32);
        }
        bsp.planes.dist.push(w.f() as f32);
        bsp.planes.kind.push(w.i() as i32);
    }
    let (n, _) = l.section("sides");
    bsp.brush_sides.count = n;
    for _ in 0..n {
        let mut w = l.next();
        bsp.brush_sides.plane_num.push(w.i() as u16);
        bsp.brush_sides.tex_info.push(w.i() as i16);
        bsp.brush_sides.bevel.push(w.i() as i16);
    }
    let (n, _) = l.section("brushes");
    bsp.brushes.count = n;
    for _ in 0..n {
        let mut w = l.next();
        bsp.brushes.first_side.push(w.i() as i32);
        bsp.brushes.num_sides.push(w.i() as i32);
        bsp.brushes.contents.push(w.i() as i32);
    }
    let (n, _) = l.section("nodes");
    bsp.nodes.count = n;
    for _ in 0..n {
        let mut w = l.next();
        bsp.nodes.plane_num.push(w.i() as i32);
        bsp.nodes.children.push(w.i() as i32);
        bsp.nodes.children.push(w.i() as i32);
    }
    let (n, _) = l.section("leafs");
    bsp.leafs.count = n;
    for _ in 0..n {
        let mut w = l.next();
        bsp.leafs.first_leaf_brush.push(w.i() as u16);
        bsp.leafs.num_leaf_brushes.push(w.i() as u16);
    }
    let (n, mut w) = l.section("leafbrushes");
    bsp.leaf_brushes = (0..n).map(|_| w.i() as u16).collect();
    let (n, _) = l.section("texinfo");
    for _ in 0..n {
        let mut w = l.next();
        bsp.tex_info.push(BspTexInfo { flags: w.i() as i32, tex_data: w.i() as i32, ..Default::default() });
    }
    let (n, mut w) = l.section("texdata");
    bsp.tex_data = (0..n).map(|_| BspTexData { name: w.word().into(), ..Default::default() }).collect();
    let (n, _) = l.section("models");
    for _ in 0..n {
        let mut w = l.next();
        bsp.models.push(BspModel { mins: w.v(), maxs: w.v(), head_node: w.i() as i32, ..Default::default() });
    }
    let (n, _) = l.section("entities");
    for _ in 0..n {
        let mut w = l.next();
        let count = w.n();
        let props = (0..count).map(|_| (w.word().replace('~', " "), w.word().replace('~', " "))).collect();
        bsp.entities.push(BspEntity { props });
    }
    let (n, _) = l.section("displacements");
    let displacements = (0..n)
        .map(|_| {
            let mut w = l.next();
            (w.i() == 1).then(|| {
                let flags = w.i() as _;
                let contents = w.i() as _;
                let tex_info = w.i() as _;
                let positions = w.floats().into_iter().map(|v| v as f32).collect();
                let indices = w.floats().into_iter().map(|v| v as u16).collect();
                DisplacementSurface { positions, indices, flags, contents, tex_info, ..Default::default() }
            })
        })
        .collect();
    (bsp, displacements)
}

fn result(w: &mut Words<'_>, got: &TraceResult, at: &str) {
    let want = (w.f(), w.v(), w.v(), w.f(), w.i() == 1, w.i() == 1, w.i() as u32, w.i() as u32);
    let have = (
        got.fraction,
        got.end_pos,
        got.plane.normal,
        got.plane.dist,
        got.start_solid,
        got.all_solid,
        got.contents,
        got.surface_flags,
    );
    assert_eq!(have, want, "{at}");
    let name = w.word();
    assert_eq!(got.surface_name.as_deref().unwrap_or("-"), name, "{at}");
    assert_eq!(got.entity, w.i() as i32, "{at}");
}

#[test]
fn every_recorded_answer_is_the_typescripts() {
    let text = match std::env::var("COLLISION_TRACES") {
        Ok(path) => std::fs::read_to_string(path).expect("COLLISION_TRACES"),
        Err(_) => include_str!("collision.txt").to_string(),
    };
    let mut l = Lines { lines: text.lines().enumerate().peekable() };
    let mut map: Option<MapCollision> = None;
    let mut saved = BrushModelState::default();
    let mut tr = TraceResult::default();
    let mut traces = 0;
    let mut hulls = 0;
    while let Some((number, line)) = l.lines.next() {
        let at = format!("line {}: {line}", number + 1);
        let mut w = Words::new(line);
        let what = w.word();
        if what == "world" {
            let (bsp, displacements) = read_bsp(&mut l);
            let options = MapCollisionOptions { displacements: Some(displacements), ..Default::default() };
            map = Some(MapCollision::new(&bsp, options));
            continue;
        }
        if what == "convex" {
            let points = w.floats();
            let mut w = l.next();
            let hull = convex_hull(&points);
            if w.word() == "none" {
                assert!(hull.is_none(), "{at}");
                continue;
            }
            let hull = hull.unwrap_or_else(|| panic!("no hull: {at}"));
            assert_eq!(hull.points, w.floats(), "{at}");
            assert_eq!(hull.triangles, w.floats().into_iter().map(|v| v as usize).collect::<Vec<_>>(), "{at}");
            let planes = hull_planes(&hull);
            let n = w.n();
            assert_eq!(planes.planes.len(), n, "{at}");
            for p in &planes.planes {
                assert_eq!(*p, [w.f(), w.f(), w.f(), w.f()], "{at}");
            }
            for &b in &planes.bevel {
                assert_eq!(b, w.i() == 1, "{at}");
            }
            hulls += 1;
            continue;
        }
        let map = map.as_mut().expect("a world comes first");
        match what {
            "prop" => {
                let solid = w.i() as i32;
                let count = w.n();
                let sets: Vec<Vec<f64>> = (0..count).map(|_| w.floats()).collect();
                let origin = w.v();
                let angles = w.v();
                let (mins, maxs) = if w.i() == 1 { (Some(w.v()), Some(w.v())) } else { (None, None) };
                let contents = u32::try_from(w.i()).ok();
                let name = w.word();
                let options =
                    StaticPropOptions { mins, maxs, contents, surface_name: (name != "-").then(|| name.to_string()) };
                let id = map.add_static_prop(Some(&sets), origin, angles, solid, &options);
                assert_eq!(id.map_or(-1, |i| i as i64), w.i(), "{at}");
            }
            "move" => {
                let m = w.n();
                let origin = w.v();
                map.set_model_transform(m, origin, w.v());
            }
            "solid" => {
                let m = w.n();
                map.set_model_solid(m, w.i() == 1);
            }
            "contents" => {
                let m = w.n();
                map.set_model_contents(m, u32::try_from(w.i()).ok());
            }
            "entity" => {
                let m = w.n();
                map.set_model_entity(m, w.i() as i32);
            }
            "capture" => saved = map.capture_model_state(),
            "restore" => assert!(map.restore_model_state(&saved), "{at}"),
            "line" | "hull" => {
                let a = w.v();
                let b = w.v();
                let hull = (what == "hull").then(|| (w.v(), w.v()));
                let mask = w.i() as u32;
                let skip = w.i() as i32;
                let filter = |id: i32, _: u32| id != skip;
                let filter: Option<&dyn Fn(i32, u32) -> bool> = (skip != -2).then_some(&filter);
                match hull {
                    Some((mins, maxs)) => map.trace_hull(a, b, mins, maxs, mask, filter, &mut tr),
                    None => map.trace_line(a, b, mask, filter, &mut tr),
                }
                result(&mut w, &tr, &at);
                traces += 1;
            }
            "model" => {
                let m = w.n();
                let (a, b, mins, maxs) = (w.v(), w.v(), w.v(), w.v());
                map.trace_model(m, a, b, mins, maxs, w.i() as u32, &mut tr);
                result(&mut w, &tr, &at);
                traces += 1;
            }
            "point" => {
                let p = w.v();
                assert_eq!(map.point_contents(p), w.i() as u32, "{at}");
            }
            "inmodel" => {
                let m = w.n();
                let p = w.v();
                assert_eq!(map.point_in_model(m, p), w.i() == 1, "{at}");
            }
            "touch" => {
                let m = w.n();
                let (lo, hi) = (w.v(), w.v());
                assert_eq!(map.box_touches_model(m, lo, hi), w.i() == 1, "{at}");
            }
            other => panic!("unknown record {other}: {at}"),
        }
    }
    assert!(traces > 1000 && hulls > 30, "{traces} traces and {hulls} hulls");
}
