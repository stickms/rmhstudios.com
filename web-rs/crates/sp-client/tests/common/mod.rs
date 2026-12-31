//! A map package made up here: one room, 1024 long, 512 wide and 256 high, a crate in it, a door that goes up, two
//! portals across the room from each other, a gun on the floor, and at the far end the way to the next map. No file of
//! a game is in it.

#![allow(dead_code)]

use std::collections::HashMap;

type P = [f64; 3];

const SOLID: i32 = 1;

struct Quad {
    /// Clockwise from the front.
    corners: [P; 4],
    normal: P,
    material: usize,
}

struct Solid {
    lo: P,
    hi: P,
    material: usize,
}

#[derive(Default)]
struct Out {
    planes: Vec<u8>,
    plane_count: u16,
    vertexes: Vec<u8>,
    vertex_count: u16,
    edges: Vec<u8>,
    edge_count: i32,
    surf_edges: Vec<u8>,
    tex_info: Vec<u8>,
    tex_info_count: i16,
    faces: Vec<u8>,
    face_count: i32,
    lighting: Vec<u8>,
    brushes: Vec<u8>,
    brush_count: u16,
    sides: Vec<u8>,
    side_count: i32,
}

fn floats(into: &mut Vec<u8>, of: &[f64]) {
    of.iter().for_each(|v| into.extend((*v as f32).to_le_bytes()));
}
fn ints(into: &mut Vec<u8>, of: &[i32]) {
    of.iter().for_each(|v| into.extend(v.to_le_bytes()));
}
fn shorts(into: &mut Vec<u8>, of: &[i32]) {
    of.iter().for_each(|v| into.extend((*v as u16).to_le_bytes()));
}
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The two directions a flat picture goes along on a side.
fn along(normal: P) -> (P, P) {
    match normal {
        [x, _, _] if x != 0.0 => ([0.0, 1.0, 0.0], [0.0, 0.0, -1.0]),
        [_, y, _] if y != 0.0 => ([1.0, 0.0, 0.0], [0.0, 0.0, -1.0]),
        _ => ([1.0, 0.0, 0.0], [0.0, -1.0, 0.0]),
    }
}

impl Out {
    fn plane(&mut self, normal: P, dist: f64) -> u16 {
        floats(&mut self.planes, &[normal[0], normal[1], normal[2], dist]);
        let axis = normal.iter().position(|n| *n == 1.0).map_or(3, |axis| axis as i32);
        ints(&mut self.planes, &[axis]);
        self.plane_count += 1;
        self.plane_count - 1
    }

    fn tex_info(&mut self, normal: P, material: usize) -> i16 {
        let (s, t) = along(normal);
        for scale in [1.0, 1.0 / 16.0] {
            for v in [s, t] {
                floats(&mut self.tex_info, &[v[0] * scale, v[1] * scale, v[2] * scale, 0.0]);
            }
        }
        ints(&mut self.tex_info, &[0, material as i32]);
        self.tex_info_count += 1;
        self.tex_info_count - 1
    }

    fn face(&mut self, q: &Quad) {
        let plane = self.plane(q.normal, dot(q.normal, q.corners[0]));
        let info = self.tex_info(q.normal, q.material);
        let (s, t) = along(q.normal);
        let first = self.edge_count;
        let at = self.vertex_count;
        for (i, corner) in q.corners.iter().enumerate() {
            floats(&mut self.vertexes, corner);
            shorts(&mut self.edges, &[i32::from(at) + i as i32, i32::from(at) + (i as i32 + 1) % 4]);
            ints(&mut self.surf_edges, &[first + i as i32]);
        }
        self.vertex_count += 4;
        self.edge_count += 4;
        // A light for every 16 units, brighter up and towards the middle of the room.
        let span = |v: P| {
            let all = q.corners.map(|corner| dot(corner, v) / 16.0);
            let lo = all.iter().copied().fold(f64::INFINITY, f64::min).floor() as i32;
            let hi = all.iter().copied().fold(f64::NEG_INFINITY, f64::max).ceil() as i32;
            (lo, hi - lo)
        };
        let ((s0, sn), (t0, tn)) = (span(s), span(t));
        let offset = self.lighting.len() as i32;
        for y in 0..=tn {
            for x in 0..=sn {
                let (u, v) = (f64::from(s0 + x) * 16.0, f64::from(t0 + y) * 16.0);
                let depth = dot(q.normal, q.corners[0]);
                let p: P = std::array::from_fn(|k| s[k] * u + t[k] * v + q.normal[k] * depth);
                let far = (p[0] * p[0] + (p[1] % 256.0).powi(2) + (p[2] - 240.0).powi(2)).sqrt();
                let light = (230.0 - far * 0.35).clamp(40.0, 230.0);
                self.lighting.extend([light as u8, (light * 0.95) as u8, (light * 0.85) as u8, 0]);
            }
        }
        shorts(&mut self.faces, &[i32::from(plane)]);
        self.faces.extend([0, 1]);
        ints(&mut self.faces, &[first]);
        shorts(&mut self.faces, &[4, i32::from(info), -1, -1]);
        self.faces.extend([0, 255, 255, 255]);
        ints(&mut self.faces, &[offset]);
        floats(&mut self.faces, &[1.0]);
        ints(&mut self.faces, &[s0, t0, sn, tn, 0]);
        shorts(&mut self.faces, &[0, 0]);
        ints(&mut self.faces, &[0]);
        self.face_count += 1;
    }

    fn brush(&mut self, solid: &Solid, contents: i32) {
        let first = self.side_count;
        for axis in 0..3 {
            for (sign, at) in [(1.0, solid.hi[axis]), (-1.0, solid.lo[axis])] {
                let mut normal = [0.0; 3];
                normal[axis] = sign;
                let plane = self.plane(normal, at * sign);
                let info = self.tex_info(normal, solid.material);
                shorts(&mut self.sides, &[i32::from(plane), i32::from(info), 0, 0]);
                self.side_count += 1;
            }
        }
        ints(&mut self.brushes, &[first, 6, contents]);
        self.brush_count += 1;
    }
}

/// The sides of a box as seen from outside, or from within.
fn sides(lo: P, hi: P, inside: bool, materials: [usize; 3]) -> Vec<Quad> {
    let mut out = Vec::new();
    for axis in 0..3 {
        for sign in [1.0, -1.0] {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let at = if sign > 0.0 { hi[axis] } else { lo[axis] };
            let corner = |a: f64, b: f64| {
                let mut p = [0.0; 3];
                (p[axis], p[u], p[v]) = (at, a, b);
                p
            };
            // Counted from +axis these four go against the clock.
            let mut corners = [corner(lo[u], lo[v]), corner(hi[u], lo[v]), corner(hi[u], hi[v]), corner(lo[u], hi[v])];
            let facing = if inside { -sign } else { sign };
            if facing > 0.0 {
                corners.reverse();
            }
            let mut normal = [0.0; 3];
            normal[axis] = facing;
            let material = if axis < 2 {
                materials[0]
            } else if facing > 0.0 {
                materials[1]
            } else {
                materials[2]
            };
            out.push(Quad { corners, normal, material });
        }
    }
    out
}

pub const MATERIALS: [&str; 4] = ["room/wall", "room/metalfloor", "room/ceiling", "room/crate"];
pub const LO: P = [-256.0, -512.0, 0.0];
pub const HI: P = [256.0, 512.0, 256.0];

/// The BSP of the room. `entities` are added to the usual ones.
pub fn bsp(entities: &str) -> Vec<u8> {
    let mut o = Out::default();
    let crate_ = Solid { lo: [96.0, -160.0, 0.0], hi: [160.0, -96.0, 40.0], material: 3 };
    let mut world = sides(LO, HI, true, [0, 1, 2]);
    world.extend(sides(crate_.lo, crate_.hi, false, [3, 3, 3]).into_iter().filter(|q| q.normal[2] >= 0.0));
    let door = Solid { lo: [-40.0, 200.0, 0.0], hi: [40.0, 216.0, 112.0], material: 3 };
    let trigger = Solid { lo: [-256.0, 440.0, 0.0], hi: [256.0, 512.0, 128.0], material: 3 };

    world.iter().for_each(|q| o.face(q));
    let world_faces = o.face_count;
    sides(door.lo, door.hi, false, [3, 3, 3]).iter().for_each(|q| o.face(q));
    let door_faces = o.face_count - world_faces;

    let mut walls = Vec::new();
    for axis in 0..3 {
        for high in [false, true] {
            let (mut lo, mut hi) = (LO.map(|v| v - 32.0), HI.map(|v| v + 32.0));
            if high {
                lo[axis] = HI[axis]
            } else {
                hi[axis] = LO[axis]
            }
            walls.push(Solid { lo, hi, material: if axis == 2 && !high { 1 } else { 0 } });
        }
    }
    walls.push(crate_);
    walls.iter().for_each(|w| o.brush(w, SOLID));
    let world_brushes = o.brush_count;
    o.brush(&door, SOLID);
    o.brush(&trigger, SOLID);

    // Six planes around the room: in front of all of them is leaf 1, behind any is leaf 0, which is solid.
    let mut nodes = Vec::new();
    for axis in 0..3 {
        for (sign, at) in [(1.0, LO[axis]), (-1.0, HI[axis])] {
            let n = nodes.len() as i32 / 32;
            let mut normal = [0.0; 3];
            normal[axis] = sign;
            let plane = o.plane(normal, at * sign);
            ints(&mut nodes, &[i32::from(plane), if n == 5 { -2 } else { n + 1 }, -1]);
            shorts(&mut nodes, &[-288, -544, -32, 288, 544, 288, 0, 0, 0, 0]);
        }
    }
    let mut leafs = Vec::new();
    let all = i32::from(world_brushes);
    // The solid outside, the room, the door's and the trigger's.
    for (contents, cluster, faces, (first, brushes)) in [
        (SOLID, -1, 0, (0, all)),
        (0, 0, world_faces, (0, all)),
        (SOLID, -1, 0, (all, 1)),
        (SOLID, -1, 0, (all + 1, 1)),
    ] {
        ints(&mut leafs, &[contents]);
        shorts(&mut leafs, &[cluster, 0]);
        shorts(&mut leafs, &[-288, -544, -32, 288, 544, 288, 0, faces, first, brushes, -1, 0]);
    }
    let mut leaf_faces = Vec::new();
    (0..world_faces).for_each(|face| shorts(&mut leaf_faces, &[face]));
    let mut leaf_brushes = Vec::new();
    (0..i32::from(o.brush_count)).for_each(|brush| shorts(&mut leaf_brushes, &[brush]));

    let mut models = Vec::new();
    for (lo, hi, head, first, count) in [
        (LO.map(|v| v - 32.0), HI.map(|v| v + 32.0), 0, 0, world_faces),
        (door.lo, door.hi, -3, world_faces, door_faces),
        (trigger.lo, trigger.hi, -4, 0, 0),
    ] {
        floats(&mut models, &[lo, hi, [0.0; 3]].concat());
        ints(&mut models, &[head, first, count]);
    }

    let (mut names, mut table, mut tex_data) = (Vec::new(), Vec::new(), Vec::new());
    for (i, name) in MATERIALS.iter().enumerate() {
        ints(&mut table, &[names.len() as i32]);
        names.extend(name.bytes().chain([0]));
        floats(&mut tex_data, &[0.5, 0.5, 0.5]);
        ints(&mut tex_data, &[i as i32, 64, 64, 64, 64]);
    }

    let text = [ENTITIES, entities].concat();
    let lumps: [(usize, Vec<u8>, i32); 17] = [
        (0, text.into_bytes(), 0),
        (1, o.planes, 0),
        (2, tex_data, 0),
        (3, o.vertexes, 0),
        (5, nodes, 0),
        (6, o.tex_info, 0),
        (7, o.faces, 1),
        (8, o.lighting, 1),
        (10, leafs, 1),
        (12, o.edges, 0),
        (13, o.surf_edges, 0),
        (14, models, 0),
        (16, leaf_faces, 0),
        (17, leaf_brushes, 0),
        (18, o.brushes, 0),
        (19, o.sides, 0),
        (43, names, 0),
    ];
    let mut all: Vec<(usize, Vec<u8>, i32)> = lumps.into();
    all.push((44, table, 0));
    // One sample of the light in the room, for models: brighter from above.
    let mut ambient = Vec::new();
    [150, 150, 150, 150, 200, 90].iter().for_each(|light: &u8| ambient.extend([*light, *light, *light, 247]));
    ambient.extend([128, 128, 128, 0]);
    let mut samples = Vec::new();
    shorts(&mut samples, &[0, 0, 1, 0, 0, 1, 0, 1]);
    all.push((52, samples, 0));
    all.push((56, ambient, 1));
    let mut head = [&b"VBSP"[..], &20i32.to_le_bytes()].concat();
    let mut body = Vec::new();
    let start = 8 + 64 * 16 + 4;
    for lump in 0..64 {
        match all.iter().find(|(at, ..)| *at == lump) {
            Some((_, bytes, version)) => {
                ints(&mut head, &[(start + body.len()) as i32, bytes.len() as i32, *version, 0]);
                body.extend(bytes);
                body.resize(body.len().next_multiple_of(4), 0);
            }
            None => ints(&mut head, &[0, 0, 0, 0]),
        }
    }
    ints(&mut head, &[1]);
    [head, body].concat()
}

const ENTITIES: &str = r#"{
"classname" "worldspawn"
}
{
"classname" "info_player_start"
"origin" "0 -300 1"
"angles" "0 90 0"
}
{
"classname" "info_landmark"
"targetname" "way"
"origin" "0 0 0"
}
{
"classname" "func_door"
"targetname" "door"
"model" "*1"
"origin" "0 0 0"
"movedir" "-90 0 0"
"speed" "100"
"lip" "4"
"wait" "-1"
"spawnflags" "0"
}
{
"classname" "prop_portal"
"targetname" "blue"
"origin" "256 0 64"
"angles" "0 180 0"
"PortalTwo" "0"
"Activated" "1"
}
{
"classname" "prop_portal"
"targetname" "orange"
"origin" "-256 0 64"
"angles" "0 0 0"
"PortalTwo" "1"
"Activated" "1"
}
{
"classname" "ambient_generic"
"message" "ambient/tone.wav"
"origin" "-120 -120 40"
"health" "10"
"radius" "1250"
"spawnflags" "0"
}
{
"classname" "prop_dynamic"
"targetname" "box"
"model" "models/box.mdl"
"origin" "-120 -120 0"
"angles" "0 30 0"
}
{
"classname" "weapon_portalgun"
"origin" "0 -200 16"
"CanFirePortal2" "1"
}
"#;

/// A box as a model of the channel: Source units in, the converter's metres and axes out, a picture beside it.
pub fn model(mdl: &str, lo: P, hi: P) -> Vec<u8> {
    const UNIT: f64 = 0.01905;
    let (mut points, mut normals, mut uvs, mut corners) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let there = |p: P, unit: f64| [p[1] * unit, p[2] * unit, p[0] * unit];
    for (n, side) in sides(lo, hi, false, [0; 3]).iter().enumerate() {
        for (corner, uv) in side.corners.iter().zip([[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]) {
            floats(&mut points, &there(*corner, UNIT));
            floats(&mut normals, &there(side.normal, 1.0));
            floats(&mut uvs, &uv);
        }
        // Against the clock from the front, as glTF has it.
        shorts(&mut corners, &[0, 2, 1, 0, 3, 2].map(|at| at + n as i32 * 4));
    }
    let list = |p: P| format!("[{},{},{}]", p[0], p[1], p[2]);
    let (min, max) = (list(there(lo, UNIT)), list(there(hi, UNIT)));
    let lengths = [points.len(), normals.len(), uvs.len(), corners.len()];
    let bin = [points, normals, uvs, corners].concat();
    let starts = [0, lengths[0], lengths[0] + lengths[1], lengths[0] + lengths[1] + lengths[2]];
    let views: Vec<String> = starts
        .iter()
        .zip(lengths)
        .map(|(at, long)| format!(r#"{{"buffer":0,"byteOffset":{at},"byteLength":{long}}}"#))
        .collect();
    let mut json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0],"extras":{{"mdl":"{mdl}","mass":20,"source":{{"hullMin":{lo:?},"hullMax":{hi:?}}}}}}}],"nodes":[{{"mesh":0}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2}},"indices":3,"material":0}}]}}],"materials":[{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":0}}}},"extras":{{"shader":"vertexlitgeneric"}}}}],"textures":[{{"source":0}}],"images":[{{"uri":"../{PICTURE}"}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":24,"type":"VEC3","min":{min},"max":{max}}},{{"bufferView":1,"componentType":5126,"count":24,"type":"VEC3"}},{{"bufferView":2,"componentType":5126,"count":24,"type":"VEC2"}},{{"bufferView":3,"componentType":5123,"count":36,"type":"SCALAR"}}],"bufferViews":[{}],"buffers":[{{"byteLength":{}}}]}}"#,
        views.join(","),
        bin.len()
    );
    while json.len() % 4 != 0 {
        json.push(' ');
    }
    let mut out = b"glTF".to_vec();
    let sizes = [2, 28 + json.len() as i32 + bin.len() as i32, json.len() as i32];
    ints(&mut out, &sizes);
    out.extend(b"JSON");
    out.extend(json.bytes());
    ints(&mut out, &[bin.len() as i32]);
    out.extend(b"BIN\0");
    out.extend(bin);
    out
}

fn tone() -> Vec<u8> {
    let mut out = b"RIFF".to_vec();
    ints(&mut out, &[36 + 4000]);
    out.extend(b"WAVEfmt ");
    ints(&mut out, &[16, 0x0001_0001, 8000, 16_000, 0x0010_0002]);
    out.extend(b"data");
    ints(&mut out, &[4000]);
    for i in 0..2000 {
        out.extend((((f64::from(i) * std::f64::consts::TAU * 0.055).sin() * 12_000.0) as i16).to_le_bytes());
    }
    out
}

const PICTURE: &str = "tex/00000000000000000000000000000000000000aa.webp";

fn sha(n: u32) -> String {
    format!("{n:064x}")
}

/// `maps/…` and the lists beside them, of two rooms: the second is where the way out of the first leads.
pub fn package(game: &str, maps: [&str; 2], picture: Option<Vec<u8>>) -> HashMap<String, Vec<u8>> {
    let mut files = HashMap::new();
    let mut index = String::new();
    for (i, map) in maps.iter().enumerate() {
        let out = format!(
            "{{\n\"classname\" \"trigger_changelevel\"\n\"model\" \"*2\"\n\"map\" \"{}\"\n\"landmark\" \"way\"\n}}\n",
            maps[1 - i]
        );
        let bsp = bsp(if i == 0 { &out } else { "" });
        let at = i as u32 * 2 + 1;
        let texture = picture
            .as_ref()
            .map_or(String::new(), |_| format!(r#""room":{{"file":"{PICTURE}","w":64,"h":64,"alpha":false}}"#));
        let base = if picture.is_some() { r#""base":"room","# } else { "" };
        let colors = ["[0.8,0.8,0.8]", "[0.45,0.5,0.55]", "[0.7,0.7,0.65]", "[0.9,0.55,0.25]"];
        let materials: Vec<String> = MATERIALS
            .iter()
            .zip(colors)
            .map(|(name, color)| format!(r#""{name}":{{"shader":"lightmappedgeneric",{base}"color":{color}}}"#))
            .collect();
        let manifest = format!(
            r#"{{"v":1,"game":"{game}","map":"{map}","bsp":"maps/{}.bsp","bspBytes":{},"lighting":"ldr","materials":{{{}}},"textures":{{{texture}}},"sky":null,"props":{{}},"hulls":null,"nav":null}}"#,
            sha(at),
            bsp.len(),
            materials.join(",")
        );
        files.insert(format!("maps/{}.bsp", sha(at)), bsp);
        files.insert(format!("maps/{}.json", sha(at + 1)), manifest.into_bytes());
        let comma = if i == 0 { "," } else { "" };
        index += &format!(
            r#""{map}":{{"manifest":"maps/{}.json","title":"Room {i}","mode":"sp","bytes":1}}{comma}"#,
            sha(at + 1)
        );
        if let Some(picture) = &picture {
            files.insert(PICTURE.into(), picture.clone());
        }
    }
    files.insert("maps/index.json".into(), format!(r#"{{"v":1,"maps":{{{index}}}}}"#).into_bytes());
    // What stands in the room, and what is in the hand: to the right and below the eye.
    let boxes = [
        ("models/box.mdl", [-16.0, -16.0, 0.0], [16.0, 16.0, 32.0]),
        ("models/weapons/v_portalgun.mdl", [12.0, -11.0, -11.0], [40.0, -5.0, -5.0]),
    ];
    let mut index = Vec::new();
    for (i, (mdl, lo, hi)) in boxes.into_iter().enumerate() {
        let file = format!("mdl/{:040x}.glb", i + 1);
        files.insert(file.clone(), model(mdl, lo, hi));
        index.push(format!(r#""{mdl}":{{"glb":"{file}"}}"#));
    }
    files.insert("mdl/index.json".into(), format!("{{{}}}", index.join(",")).into_bytes());
    // A quarter second of a tone, over and over.
    let sound = format!("{}.mp3", sha(99));
    let lists = format!(
        r#"{{"v":1,"entries":{{}},"files":{{"sound/ambient/tone.wav":"{sound}"}},"loops":{{"{sound}":{{"start":0,"end":null}}}}}}"#
    );
    files.insert("snd/index.json".into(), lists.into_bytes());
    files.insert(format!("snd/{sound}"), tone());
    let captions = r#"{"captions":{"room.hello":{"text":"<clr:255,0,0>Hello"}}}"#;
    files.insert("snd/captions.json".into(), captions.into());
    files
}
