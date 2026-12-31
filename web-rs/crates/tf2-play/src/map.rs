//! A small King of the Hill map, written as a BSP file in memory: a walled arena with a spawn room at each end, a
//! hill in the middle, cover and supplies. No content of the game is in it. (The recordings' maps,
//! `source-bots/traces/maps.ts`, with faces and light so that it can be drawn.)

use source_formats::bsp::parse_bsp;
use source_play::package::Package;
use source_render::manifest::MapManifest;
use std::fmt::Write as _;
use std::sync::Arc;

pub const NAME: &str = "koth_testmap";
pub const TITLE: &str = "Test Map (King of the Hill)";

const SOLID: i32 = 1;
const CELL: f32 = 64.0;

#[derive(Clone, Copy)]
struct Box3 {
    mins: [f32; 3],
    maxs: [f32; 3],
    /// Of its faces, in light.
    colour: [u8; 3],
}

/// A node: its plane, two children and bounds.
type Node = (i32, i32, i32, [f32; 3], [f32; 3]);

fn solid(mins: [f32; 3], maxs: [f32; 3], colour: [u8; 3]) -> Box3 {
    Box3 { mins, maxs, colour }
}

#[derive(Default)]
struct Writer {
    /// The 64 of them.
    lumps: Vec<Vec<u8>>,
    planes: Vec<[f32; 4]>,
    brushes: i32,
    sides: i32,
    leafs: i32,
    leaf_brushes: u16,
    nodes: Vec<Node>,
    faces: i32,
    vertexes: u16,
}

fn i16s(out: &mut Vec<u8>, all: &[i16]) {
    all.iter().for_each(|v| out.extend(v.to_le_bytes()));
}
fn i32s(out: &mut Vec<u8>, all: &[i32]) {
    all.iter().for_each(|v| out.extend(v.to_le_bytes()));
}
fn f32s(out: &mut Vec<u8>, all: &[f32]) {
    all.iter().for_each(|v| out.extend(v.to_le_bytes()));
}

impl Writer {
    fn plane(&mut self, p: [f32; 4]) -> usize {
        self.planes.iter().position(|had| *had == p).unwrap_or_else(|| {
            self.planes.push(p);
            let kind = (0..3).find(|k| p[*k] == 1.0).map_or(3, |k| k as i32);
            f32s(&mut self.lumps[1], &p);
            i32s(&mut self.lumps[1], &[kind]);
            self.planes.len() - 1
        })
    }

    fn brush(&mut self, b: &Box3) -> u16 {
        for axis in 0..3 {
            for (sign, d) in [(1.0, b.maxs[axis]), (-1.0, -b.mins[axis])] {
                let mut p = [0.0, 0.0, 0.0, d];
                p[axis] = sign;
                let at = self.plane(p) as i16;
                i16s(&mut self.lumps[19], &[at, 0, 0, 0]);
            }
        }
        i32s(&mut self.lumps[18], &[self.sides, 6, SOLID]);
        self.sides += 6;
        self.brushes += 1;
        (self.brushes - 1) as u16
    }

    fn leaf(&mut self, brushes: &[u16], contents: i32, mins: [f32; 3], maxs: [f32; 3]) -> i32 {
        let out = &mut self.lumps[10];
        i32s(out, &[contents]);
        i16s(out, &[if contents == 0 { 0 } else { -1 }, 0]);
        i16s(out, &mins.map(|v| v as i16));
        i16s(out, &maxs.map(|v| v as i16));
        i16s(out, &[0, 0, self.leaf_brushes as i16, brushes.len() as i16, -1, 0]);
        brushes.iter().for_each(|b| self.lumps[17].extend(b.to_le_bytes()));
        self.leaf_brushes += brushes.len() as u16;
        self.leafs += 1;
        -self.leafs
    }

    /// A tree that cuts space in halves.
    fn split(&mut self, all: &[(u16, Box3)], mins: [f32; 3], maxs: [f32; 3]) -> i32 {
        let inside: Vec<(u16, Box3)> =
            all.iter().filter(|(_, b)| (0..3).all(|k| b.mins[k] < maxs[k] && b.maxs[k] > mins[k])).copied().collect();
        let size = [0, 1, 2].map(|k| maxs[k] - mins[k]);
        let axis = (1..3).fold(0, |best, k| if size[k] > size[best] { k } else { best });
        if inside.len() <= 2 || size[axis] <= 300.0 {
            let full = inside.iter().any(|(_, b)| (0..3).all(|k| b.mins[k] <= mins[k] && b.maxs[k] >= maxs[k]));
            let ids: Vec<u16> = inside.iter().map(|(id, _)| *id).collect();
            return self.leaf(&ids, if full { SOLID } else { 0 }, mins, maxs);
        }
        let at = ((mins[axis] + maxs[axis]) / 2.0).round();
        let n = self.nodes.len();
        self.nodes.push((0, 0, 0, mins, maxs));
        let (mut high, mut low) = (mins, maxs);
        (high[axis], low[axis]) = (at, at);
        let mut p = [0.0, 0.0, 0.0, at];
        p[axis] = 1.0;
        let plane = self.plane(p) as i32;
        let front = self.split(&inside, high, maxs);
        let back = self.split(&inside, mins, low);
        self.nodes[n] = (plane, front, back, mins, maxs);
        n as i32
    }

    /// The six faces of a box, each lit in squares of two shades so that distance can be seen.
    fn faces(&mut self, b: &Box3) {
        for axis in 0..3 {
            for up in [false, true] {
                let (u, v) = [(1, 2), (0, 2), (0, 1)][axis];
                let mut p = [0.0, 0.0, 0.0, if up { b.maxs[axis] } else { -b.mins[axis] }];
                p[axis] = if up { 1.0 } else { -1.0 };
                let plane = self.plane(p) as i16;
                let corner = |a: f32, c: f32| {
                    let mut at = [0.0; 3];
                    at[axis] = if up { b.maxs[axis] } else { b.mins[axis] };
                    (at[u], at[v]) = (a, c);
                    at
                };
                let (u0, u1, v0, v1) = (b.mins[u], b.maxs[u], b.mins[v], b.maxs[v]);
                let mut quad = [corner(u0, v0), corner(u0, v1), corner(u1, v1), corner(u1, v0)];
                // Clockwise about the normal, as shipped maps have it.
                if (axis == 2) != up {
                    quad.reverse();
                }
                let first_edge = self.lumps[13].len() as i32 / 4;
                for k in 0..4u16 {
                    f32s(&mut self.lumps[3], &quad[usize::from(k)]);
                    let edge = self.lumps[12].len() as i32 / 4;
                    let pair = [self.vertexes + k, self.vertexes + (k + 1) % 4];
                    pair.iter().for_each(|x| self.lumps[12].extend(x.to_le_bytes()));
                    i32s(&mut self.lumps[13], &[edge]);
                }
                self.vertexes += 4;
                let info = self.lumps[6].len() as i16 / 72;
                let mut vecs = [0.0; 8];
                (vecs[u], vecs[4 + v]) = (1.0, 1.0);
                f32s(&mut self.lumps[6], &vecs);
                f32s(&mut self.lumps[6], &vecs.map(|x| x / CELL));
                i32s(&mut self.lumps[6], &[0, 0]);
                let mins = [u0, v0].map(|x| (x / CELL).floor() as i32);
                let size = [(u1, mins[0]), (v1, mins[1])].map(|(x, lo)| (x / CELL).ceil() as i32 - lo);
                let light = self.lumps[8].len() as i32;
                let shade = [[80, 70], [90, 80], [45, 100]][axis][usize::from(up)];
                for t in 0..=size[1] {
                    for s in 0..=size[0] {
                        let check = if (mins[0] + s + mins[1] + t) % 2 == 0 { 100 } else { 82 };
                        let c = b.colour.map(|c| (i32::from(c) * check * shade / 10_000).min(255) as u8);
                        self.lumps[8].extend([c[0], c[1], c[2], 0]);
                    }
                }
                let face = &mut self.lumps[7];
                i16s(face, &[plane]);
                face.extend([0, 0]);
                i32s(face, &[first_edge]);
                i16s(face, &[4, info, -1, -1]);
                face.extend([0, 255, 255, 255]);
                i32s(face, &[light]);
                f32s(face, &[(u1 - u0) * (v1 - v0)]);
                i32s(face, &[mins[0], mins[1], size[0], size[1], self.faces]);
                i16s(face, &[0, 0]);
                i32s(face, &[0]);
                self.faces += 1;
            }
        }
    }

    fn model(&mut self, mins: [f32; 3], maxs: [f32; 3], head: i32, first_face: i32, faces: i32) {
        f32s(&mut self.lumps[14], &mins);
        f32s(&mut self.lumps[14], &maxs);
        f32s(&mut self.lumps[14], &[0.0; 3]);
        i32s(&mut self.lumps[14], &[head, first_face, faces]);
    }

    fn finish(mut self) -> Vec<u8> {
        for (plane, front, back, mins, maxs) in &self.nodes {
            let out = &mut self.lumps[5];
            i32s(out, &[*plane, *front, *back]);
            i16s(out, &mins.map(|v| v as i16));
            i16s(out, &maxs.map(|v| v as i16));
            i16s(out, &[0, 0, 0, 0]);
        }
        f32s(&mut self.lumps[2], &[0.5, 0.5, 0.5]);
        i32s(&mut self.lumps[2], &[0, 64, 64, 64, 64]);
        self.lumps[43] = b"DEV/TESTMAP\0".to_vec();
        i32s(&mut self.lumps[44], &[0]);
        let head = 8 + 64 * 16 + 4;
        let mut out = b"VBSP".to_vec();
        i32s(&mut out, &[20]);
        let mut body = Vec::new();
        for (i, lump) in self.lumps.iter().enumerate() {
            let at = if lump.is_empty() { 0 } else { (head + body.len()) as i32 };
            i32s(&mut out, &[at, lump.len() as i32, i32::from(i == 10), 0]);
            body.extend_from_slice(lump);
            body.resize(body.len().next_multiple_of(4), 0);
        }
        i32s(&mut out, &[1]);
        out.extend(body);
        out
    }
}

/// The map's file.
pub fn bsp() -> Vec<u8> {
    const FLOOR: [u8; 3] = [150, 135, 110];
    const WALL: [u8; 3] = [130, 120, 105];
    const CRATE: [u8; 3] = [170, 120, 60];
    const RED: [u8; 3] = [200, 70, 55];
    const BLU: [u8; 3] = [70, 120, 200];
    const HILL: [u8; 3] = [160, 160, 165];
    let (x, y) = (1472.0, 864.0);
    let mut world = vec![
        solid([-x, -y, -64.0], [x, y, 0.0], FLOOR),
        solid([-x - 64.0, -y - 64.0, -64.0], [-x, y + 64.0, 448.0], RED),
        solid([x, -y - 64.0, -64.0], [x + 64.0, y + 64.0, 448.0], BLU),
        solid([-x, -y - 64.0, -64.0], [x, -y, 448.0], WALL),
        solid([-x, y, -64.0], [x, y + 64.0, 448.0], WALL),
        // The hill and its steps.
        solid([-192.0, -192.0, 0.0], [192.0, 192.0, 32.0], HILL),
        solid([-224.0, -192.0, 0.0], [-192.0, 192.0, 16.0], HILL),
        solid([192.0, -192.0, 0.0], [224.0, 192.0, 16.0], HILL),
    ];
    for (s, colour) in [(-1.0f32, RED), (1.0, BLU)] {
        let side = |x0: f32, x1: f32, y0: f32, y1: f32, z1: f32, colour| {
            solid([(s * x0).min(s * x1), y0, 0.0], [(s * x0).max(s * x1), y1, z1], colour)
        };
        // The front of the spawn room, with two ways out.
        world.push(side(1120.0, 1152.0, -y, -480.0, 256.0, colour));
        world.push(side(1120.0, 1152.0, -288.0, 288.0, 256.0, colour));
        world.push(side(1120.0, 1152.0, 480.0, y, 256.0, colour));
        world.push(side(480.0, 576.0, -160.0, 160.0, 128.0, WALL));
        world.push(side(700.0, 796.0, 360.0, 456.0, 96.0, CRATE));
        world.push(side(700.0, 796.0, -456.0, -360.0, 96.0, CRATE));
        world.push(side(280.0, 344.0, 520.0, 584.0, 64.0, CRATE));
        world.push(side(280.0, 344.0, -584.0, -520.0, 64.0, CRATE));
    }

    let mut w = Writer { lumps: vec![Vec::new(); 64], ..Writer::default() };
    // Leaf 0 is the solid outside, and edge 0 is nobody's.
    w.leaf(&[], SOLID, [0.0; 3], [0.0; 3]);
    w.lumps[12].extend([0; 4]);
    let ids: Vec<(u16, Box3)> = world.iter().map(|b| (w.brush(b), *b)).collect();
    let (lo, hi) = ([-2048.0, -1280.0, -512.0], [2048.0, 1280.0, 768.0]);
    let head = w.split(&ids, lo, hi);
    world.iter().for_each(|b| w.faces(b));
    let faces = w.faces;
    w.model(lo, hi, head, 0, faces);

    let mut lump = String::new();
    let mut models = 0;
    let mut entity = |w: &mut Writer, class: &str, keys: &[(&str, &str)], volume: Option<Box3>| {
        let _ = write!(lump, "{{\n\"classname\" \"{class}\"\n");
        keys.iter().for_each(|(k, v)| _ = writeln!(lump, "\"{k}\" \"{v}\""));
        if let Some(b) = volume {
            let brush = w.brush(&b);
            let leaf = w.leaf(&[brush], SOLID, b.mins, b.maxs);
            let plane = w.plane([0.0, 0.0, 1.0, b.mins[2]]) as i32;
            w.nodes.push((plane, leaf, leaf, b.mins, b.maxs));
            let node = w.nodes.len() as i32 - 1;
            w.model(b.mins, b.maxs, node, faces, 0);
            models += 1;
            let _ = writeln!(lump, "\"model\" \"*{models}\"");
        }
        lump.push_str("}\n");
    };
    let area = |x0: f32, x1: f32, y0: f32, y1: f32, z1: f32| Some(solid([x0, y0, 0.0], [x1, y1, z1], WALL));
    entity(&mut w, "worldspawn", &[("mapname", NAME)], None);
    entity(&mut w, "tf_logic_koth", &[("timer_length", "180"), ("unlock_point", "10")], None);
    let point = [
        ("targetname", "hill"),
        ("point_index", "0"),
        ("point_default_owner", "0"),
        ("point_printname", "the hill"),
        ("point_group", "0"),
        ("origin", "0 0 40"),
    ];
    entity(&mut w, "team_control_point", &point, None);
    entity(&mut w, "team_control_point_master", &[("targetname", "master"), ("caplayout", "0")], None);
    let cap = [
        ("targetname", "hill_area"),
        ("area_cap_point", "hill"),
        ("area_time_to_cap", "8"),
        ("team_cancap_2", "1"),
        ("team_cancap_3", "1"),
        ("team_numcap_2", "1"),
        ("team_numcap_3", "1"),
        ("team_startcap_2", "1"),
        ("team_startcap_3", "1"),
    ];
    entity(&mut w, "trigger_capture_area", &cap, area(-192.0, 192.0, -192.0, 192.0, 160.0));
    for (s, team, yaw) in [(-1.0f32, "2", "0 0 0"), (1.0, "3", "0 180 0")] {
        let (near, far) = ((s * 1152.0).min(s * x), (s * 1152.0).max(s * x));
        entity(&mut w, "func_respawnroom", &[("TeamNum", team)], area(near, far, -y, y, 256.0));
        let (near, far) = ((s * 1420.0).min(s * x), (s * 1420.0).max(s * x));
        entity(&mut w, "func_regenerate", &[("TeamNum", team)], area(near, far, -96.0, 96.0, 96.0));
        for i in 0..8 {
            let at = format!("{} {} 8", s * (1232.0 + (i % 2) as f32 * 110.0), -350 + i * 100);
            let keys = [("origin", at.as_str()), ("TeamNum", team), ("angles", yaw)];
            entity(&mut w, "info_player_teamspawn", &keys, None);
        }
        for (kit, x, y) in [("item_healthkit_medium", 900.0, 640.0), ("item_ammopack_medium", 900.0, -640.0)] {
            let at = format!("{} {y} 24", s * x);
            entity(&mut w, kit, &[("origin", &at)], None);
        }
    }
    w.lumps[0] = lump.into_bytes();
    w.lumps[0].push(0);
    w.finish()
}

/// The map as a client takes one.
pub fn package() -> Result<Package, String> {
    let bsp = parse_bsp(&bsp()).map_err(|e| format!("test map: {e:?}"))?;
    Ok(Package {
        game: tf2_client::Game::Tf2,
        name: NAME.to_owned(),
        title: TITLE.to_owned(),
        manifest: Arc::new(MapManifest::default()),
        bsp: Arc::new(bsp),
        hulls: Vec::new(),
    })
}
