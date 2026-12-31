//! The city (`scene/CyberpunkScene.ts`): what stands in each block, which is a matter of its coordinates alone, and the
//! traffic. How it looks is the renderer's; what can be hit is here.

use super::{At, Dice};
use serde::{Deserialize, Serialize};

pub const CHUNK_SIZE: f64 = 60.0;
pub const ROAD_WIDTH: f64 = 28.0;
pub const VIEW_RADIUS: i32 = 5;
pub const CLEANUP_RADIUS: i32 = 7;
pub const HIGHWAY_HEIGHT: f64 = 8.0;
pub const HIGHWAY_WIDTH: f64 = 16.0;

/// The traffic car's size (`_trafficSize`).
const TRAFFIC: [f64; 3] = [1.8, 0.7, 3.5];

fn to_i32(x: f64) -> i32 {
    x as i64 as i32
}

/// Sums in doubles, as the script has them: the product is past 2^53 and is rounded there too.
pub fn hash_chunk(cx: f64, cz: f64) -> i32 {
    let h = to_i32(cx * 374_761_393.0 + cz * 668_265_263.0);
    let h = to_i32(f64::from(h ^ (h >> 13)) * 1_274_126_177.0);
    h ^ (h >> 16)
}

pub fn seeded(cx: i32, cz: i32, idx: f64) -> f64 {
    let h = hash_chunk(f64::from(cx) * 31.0 + idx, f64::from(cz) * 17.0 + idx);
    f64::from(h & 0x7fff_ffff) / f64::from(0x7fff_ffff)
}

fn at(cx: i32, cz: i32, idx: i32) -> f64 {
    seeded(cx, cz, f64::from(idx))
}

/// Whether `coord` is one of the lines walked from 0 in strides of `least` to `least + 3`.
fn on_line(coord: i32, seed: i32, least: i32) -> bool {
    let sign = coord.signum();
    let mut pos = 0;
    while pos * sign < coord * sign {
        let stride = least + (hash_chunk(f64::from(pos), f64::from(seed)) as u32 & 3) as i32;
        pos += stride * sign;
        if pos == coord {
            return true;
        }
    }
    false
}

pub fn ns_road(cx: i32) -> bool {
    cx == 0 || on_line(cx, 7777, 2)
}
pub fn ew_road(cz: i32) -> bool {
    cz == 0 || on_line(cz, 9999, 2)
}
fn ns_highway(cx: i32) -> bool {
    cx != 0 && on_line(cx, 11111, 10)
}
fn ew_highway(cz: i32) -> bool {
    cz != 0 && on_line(cz, 22222, 10)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Block {
    RoadNs,
    RoadEw,
    Cross,
    Empty,
    HighwayNs,
    HighwayEw,
    RampUpNs,
    RampDownNs,
    RampUpEw,
    RampDownEw,
}

pub fn block(cx: i32, cz: i32) -> Block {
    let r = at(cx, cz, 0);
    let (ns, ew) = (ns_road(cx), ew_road(cz));
    let (ns_hwy, ew_hwy) = (ns_highway(cx), ew_highway(cz));
    if ns_hwy && !ew && !ew_hwy {
        let prev = !ew_road(cz - 1);
        let next = !ew_road(cz + 1);
        return match (prev, next) {
            (false, true) => Block::RampUpNs,
            (true, false) => Block::RampDownNs,
            _ => Block::HighwayNs,
        };
    }
    if ew_hwy && !ns && !ns_hwy {
        let prev = !ns_road(cx - 1);
        let next = !ns_road(cx + 1);
        return match (prev, next) {
            (false, true) => Block::RampUpEw,
            (true, false) => Block::RampDownEw,
            _ => Block::HighwayEw,
        };
    }
    match (ns, ew) {
        (true, true) => Block::Cross,
        (true, false) => Block::RoadNs,
        (false, true) => Block::RoadEw,
        _ if r < 0.12 => Block::Cross,
        _ if r < 0.2 => Block::RoadNs,
        _ if r < 0.28 => Block::RoadEw,
        _ => Block::Empty,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Building,
    Barrier,
    Pole,
    Cone,
    Traffic,
    Police,
}

/// A box that can be hit (`collidables`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub kind: Hit,
    /// The mesh it stands for: one wall of a ramp has eight boxes, and one cooldown.
    pub mesh: u32,
    /// Angle, half width, half length, for what is turned.
    pub obb: Option<[f64; 3]>,
}

impl Solid {
    fn new(centre: [f64; 3], size: [f64; 3], kind: Hit, mesh: u32) -> Self {
        let half = size.map(|s| s * 0.5);
        Self {
            min: [0, 1, 2].map(|i| centre[i] - half[i]),
            max: [0, 1, 2].map(|i| centre[i] + half[i]),
            kind,
            mesh,
            obb: None,
        }
    }

    /// A car's box, turned by `angle`.
    pub fn turned(pos: [f64; 3], angle: f64, size: [f64; 3], kind: Hit, mesh: u32) -> Self {
        let (hw, hd, hy) = (size[0] * 0.5, size[2] * 0.5, size[1] * 0.5);
        let (ca, sa) = (libm::cos(angle).abs(), libm::sin(angle).abs());
        let (ext_x, ext_z) = (hw * ca + hd * sa, hw * sa + hd * ca);
        Self {
            min: [pos[0] - ext_x, pos[1] - hy, pos[2] - ext_z],
            max: [pos[0] + ext_x, pos[1] + hy, pos[2] + ext_z],
            kind,
            mesh,
            obb: Some([angle, hw, hd]),
        }
    }
}

/// A building as it is drawn and hit.
#[derive(Clone, Copy, Debug)]
pub struct Building {
    pub pos: [f64; 3],
    pub size: [f64; 3],
    /// The seed of its plan, the offset of its wall's colour, and the number its windows and signs come from.
    pub plan: i32,
    pub paint: i32,
    pub idx: i32,
    /// Which side faces the road: -1, 1, or 0.
    pub face: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct Block4 {
    pub x: f64,
    pub z: f64,
    /// North-south: the barrier is wide across x.
    pub ns: bool,
}

#[derive(Clone, Debug)]
pub struct Cone {
    pub pos: [f64; 3],
    pub mesh: u32,
}

#[derive(Clone, Debug)]
pub struct Chunk {
    pub cx: i32,
    pub cz: i32,
    pub block: Block,
    pub solids: Vec<Solid>,
    pub buildings: Vec<Building>,
    pub roadblock: Option<Block4>,
    /// Cones are pushed about. Their boxes stay.
    pub cones: Vec<Cone>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Car {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub ns: bool,
    pub speed: f64,
    pub cx: i32,
    pub cz: i32,
    #[serde(skip)]
    pub mesh: u32,
}

impl Car {
    pub fn rot(&self) -> f64 {
        if self.ns { std::f64::consts::PI } else { std::f64::consts::FRAC_PI_2 }
    }
    /// Which of the five paints.
    pub fn paint(&self) -> usize {
        (at(self.cx, self.cz, 850) * 5.0).floor() as usize % 5
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(from = "Saved", into = "Saved")]
pub struct World {
    /// In the order they were made, which is the order they are hit in.
    pub chunks: Vec<Chunk>,
    pub traffic: Vec<Car>,
    meshes: u32,
}

/// The city is made again from where it was.
#[derive(Serialize, Deserialize)]
struct Saved {
    chunks: Vec<(i32, i32)>,
    traffic: Vec<Car>,
}

impl From<Saved> for World {
    fn from(saved: Saved) -> Self {
        let mut world = World::default();
        for (cx, cz) in saved.chunks {
            world.spawn(cx, cz);
        }
        world.traffic = saved.traffic;
        for car in &mut world.traffic {
            world.meshes += 1;
            car.mesh = world.meshes;
        }
        world
    }
}

impl From<World> for Saved {
    fn from(world: World) -> Self {
        Self { chunks: world.chunks.iter().map(|c| (c.cx, c.cz)).collect(), traffic: world.traffic }
    }
}

impl World {
    pub fn new() -> Self {
        let mut world = Self::default();
        world.update_chunks(0.0, 0.0);
        world
    }

    /// Ids for meshes: the police take theirs here too.
    pub fn next_mesh(&mut self) -> u32 {
        self.meshes += 1;
        self.meshes
    }

    pub fn chunk(&self, cx: i32, cz: i32) -> Option<&Chunk> {
        self.chunks.iter().find(|c| c.cx == cx && c.cz == cz)
    }

    pub fn update_chunks(&mut self, x: f64, z: f64) {
        let ccx = kit::js::round(x / CHUNK_SIZE);
        let ccz = kit::js::round(z / CHUNK_SIZE);
        for dx in -VIEW_RADIUS..=VIEW_RADIUS {
            for dz in -VIEW_RADIUS..=VIEW_RADIUS {
                if dx * dx + dz * dz > VIEW_RADIUS * VIEW_RADIUS {
                    continue;
                }
                if self.chunk(ccx + dx, ccz + dz).is_none() {
                    self.spawn(ccx + dx, ccz + dz);
                }
            }
        }
        let far = |cx: i32, cz: i32| (cx - ccx).pow(2) + (cz - ccz).pow(2) > CLEANUP_RADIUS * CLEANUP_RADIUS;
        let gone: Vec<(i32, i32)> = self.chunks.iter().filter(|c| far(c.cx, c.cz)).map(|c| (c.cx, c.cz)).collect();
        if !gone.is_empty() {
            self.chunks.retain(|c| !far(c.cx, c.cz));
            self.traffic.retain(|car| !gone.contains(&(car.cx, car.cz)));
        }
    }

    /// The traffic drives on (`update`).
    pub fn drive(&mut self, dt: f64) {
        for car in &mut self.traffic {
            let origin = f64::from(if car.ns { car.cz } else { car.cx }) * CHUNK_SIZE;
            let along = if car.ns { &mut car.z } else { &mut car.x };
            *along += car.speed * dt;
            if *along > origin + CHUNK_SIZE {
                *along = origin - CHUNK_SIZE;
            }
        }
    }

    fn spawn(&mut self, cx: i32, cz: i32) {
        let kind = block(cx, cz);
        let (wx, wz) = (f64::from(cx) * CHUNK_SIZE, f64::from(cz) * CHUNK_SIZE);
        let mut chunk = Chunk {
            cx,
            cz,
            block: kind,
            solids: Vec::new(),
            buildings: Vec::new(),
            roadblock: None,
            cones: Vec::new(),
        };
        match kind {
            Block::RoadNs | Block::RoadEw => {
                let ns = kind == Block::RoadNs;
                self.lamps(&mut chunk, wx, wz, ns);
                self.side_buildings(&mut chunk, wx, wz, ns);
                if at(cx, cz, 800) < 0.15 {
                    self.roadblock(&mut chunk, wx, wz, ns);
                }
                if at(cx, cz, 810) < 0.25 {
                    self.oncoming(wx, wz, ns, cx, cz);
                }
            }
            Block::Cross => {
                self.corner_buildings(&mut chunk, wx, wz);
                self.traffic_lights(&mut chunk, wx, wz);
            }
            Block::HighwayNs | Block::HighwayEw => self.highway(&mut chunk, wx, wz, kind == Block::HighwayNs),
            Block::RampUpNs => self.ramp(&mut chunk, wx, wz, true, true),
            Block::RampDownNs => self.ramp(&mut chunk, wx, wz, true, false),
            Block::RampUpEw => self.ramp(&mut chunk, wx, wz, false, true),
            Block::RampDownEw => self.ramp(&mut chunk, wx, wz, false, false),
            Block::Empty => self.block_buildings(&mut chunk, wx, wz),
        }
        self.chunks.push(chunk);
    }

    fn solid(&mut self, chunk: &mut Chunk, centre: [f64; 3], size: [f64; 3], kind: Hit) -> u32 {
        let mesh = self.next_mesh();
        chunk.solids.push(Solid::new(centre, size, kind, mesh));
        mesh
    }

    fn lamps(&mut self, chunk: &mut Chunk, wx: f64, wz: f64, ns: bool) {
        for (x, z) in lamp_posts(wx, wz, ns) {
            self.solid(chunk, [x, 3.5, z], [0.2, 7.0, 0.2], Hit::Pole);
        }
    }

    fn building(&mut self, chunk: &mut Chunk, b: Building) {
        self.solid(chunk, b.pos, b.size, Hit::Building);
        chunk.buildings.push(b);
    }

    fn side_buildings(&mut self, chunk: &mut Chunk, wx: f64, wz: f64, ns: bool) {
        let (cx, cz) = (chunk.cx, chunk.cz);
        let per_side = 2 + (at(cx, cz, 10) * 3.0).floor() as i32;
        for side in [-1, 1] {
            for i in 0..per_side {
                let n = side * 10 + i;
                let w = 5.0 + at(cx, cz, 20 + n) * 10.0;
                let h = 12.0 + at(cx, cz, 30 + n) * 55.0;
                let d = 5.0 + at(cx, cz, 40 + n) * 8.0;
                let offset = ROAD_WIDTH / 2.0 + 5.0 + at(cx, cz, 70 + i) * 12.0;
                let along = (at(cx, cz, 80 + i) - 0.5) * CHUNK_SIZE * 0.7;
                let pos = if ns {
                    [wx + f64::from(side) * offset, h / 2.0, wz + along]
                } else {
                    [wx + along, h / 2.0, wz + f64::from(side) * offset]
                };
                let face = if ns { side } else { 0 };
                self.building(chunk, Building { pos, size: [w, h, d], plan: 900 + n, paint: i, idx: i, face });
            }
        }
    }

    fn corner_buildings(&mut self, chunk: &mut Chunk, wx: f64, wz: f64) {
        let (cx, cz) = (chunk.cx, chunk.cz);
        for qi in 0..4 {
            let sx = if qi < 2 { -1 } else { 1 };
            let sz = if qi % 2 == 0 { -1.0 } else { 1.0 };
            let count = 1 + (at(cx, cz, 100 + qi) * 2.0).floor() as i32;
            for i in 0..count {
                let w = 5.0 + at(cx, cz, 110 + qi * 5 + i) * 8.0;
                let h = 15.0 + at(cx, cz, 120 + qi * 5 + i) * 50.0;
                let d = 5.0 + at(cx, cz, 130 + qi * 5 + i) * 8.0;
                let pos = [
                    wx + f64::from(sx) * (ROAD_WIDTH / 2.0 + 6.0 + f64::from(i) * 8.0),
                    h / 2.0,
                    wz + sz * (ROAD_WIDTH / 2.0 + 6.0 + at(cx, cz, 160 + qi + i) * 8.0),
                ];
                let b = Building {
                    pos,
                    size: [w, h, d],
                    plan: 950 + qi * 5 + i,
                    paint: qi * 5 + i,
                    idx: qi * 3 + i,
                    face: sx,
                };
                self.building(chunk, b);
            }
        }
    }

    fn block_buildings(&mut self, chunk: &mut Chunk, wx: f64, wz: f64) {
        let (cx, cz) = (chunk.cx, chunk.cz);
        let count = 3 + (at(cx, cz, 200) * 4.0).floor() as i32;
        for i in 0..count {
            let w = 5.0 + at(cx, cz, 210 + i) * 12.0;
            let h = 10.0 + at(cx, cz, 220 + i) * 60.0;
            let d = 5.0 + at(cx, cz, 230 + i) * 12.0;
            let pos = [
                wx + (at(cx, cz, 260 + i) - 0.5) * CHUNK_SIZE * 0.7,
                h / 2.0,
                wz + (at(cx, cz, 270 + i) - 0.5) * CHUNK_SIZE * 0.7,
            ];
            let b = Building { pos, size: [w, h, d], plan: 980 + i, paint: 200 + i, idx: i, face: 1 };
            self.building(chunk, b);
        }
    }

    fn highway(&mut self, chunk: &mut Chunk, wx: f64, wz: f64, ns: bool) {
        for (x, z) in highway_pillars(wx, wz, ns) {
            self.solid(chunk, [x, HIGHWAY_HEIGHT / 2.0, z], [1.2, HIGHWAY_HEIGHT, 1.2], Hit::Pole);
        }
        for s in [-1.0, 1.0] {
            let side = s * (HIGHWAY_WIDTH / 2.0);
            let pos = if ns { [wx + side, HIGHWAY_HEIGHT + 0.4, wz] } else { [wx, HIGHWAY_HEIGHT + 0.4, wz + side] };
            let size = if ns { [0.4, 0.8, CHUNK_SIZE] } else { [CHUNK_SIZE, 0.8, 0.4] };
            self.solid(chunk, pos, size, Hit::Barrier);
        }
    }

    fn ramp(&mut self, chunk: &mut Chunk, wx: f64, wz: f64, ns: bool, up: bool) {
        for s in [-1.0, 1.0] {
            let mesh = self.next_mesh();
            let side = s * (HIGHWAY_WIDTH / 2.0);
            for seg in 0..8 {
                let t = (f64::from(seg) + 0.5) / 8.0;
                let height = (if up { t } else { 1.0 - t }) * HIGHWAY_HEIGHT;
                let along = -CHUNK_SIZE / 2.0 + t * CHUNK_SIZE;
                let centre =
                    [if ns { wx + side } else { wx + along }, height + 0.4, if ns { wz + along } else { wz + side }];
                let size = if ns { [0.5, 1.5, CHUNK_SIZE / 8.0] } else { [CHUNK_SIZE / 8.0, 1.5, 0.5] };
                chunk.solids.push(Solid::new(centre, size, Hit::Barrier, mesh));
            }
        }
    }

    fn roadblock(&mut self, chunk: &mut Chunk, wx: f64, wz: f64, ns: bool) {
        let (cx, cz) = (chunk.cx, chunk.cz);
        let lane = if at(cx, cz, 820) < 0.5 { -7.0 } else { 7.0 };
        let along = (at(cx, cz, 830) - 0.5) * CHUNK_SIZE * 0.5;
        let (bw, bd) = if ns { (4.0, 0.5) } else { (0.5, 4.0) };
        let (x, z) = if ns { (wx + lane, wz + along) } else { (wx + along, wz + lane) };
        self.solid(chunk, [x, 0.6, z], [bw, 1.2, bd], Hit::Barrier);
        chunk.roadblock = Some(Block4 { x, z, ns });
        for offset in [-2.5, 2.5] {
            let pos = if ns { [wx + lane + offset, 0.3, wz + along] } else { [wx + along, 0.3, wz + lane + offset] };
            let mesh = self.solid(chunk, pos, [0.4, 0.6, 0.4], Hit::Cone);
            chunk.cones.push(Cone { pos, mesh });
        }
    }

    fn oncoming(&mut self, wx: f64, wz: f64, ns: bool, cx: i32, cz: i32) {
        let start = (at(cx, cz, 860) - 0.5) * CHUNK_SIZE * 0.8;
        let (x, z) = if ns { (wx - 7.0, wz + start) } else { (wx + start, wz - 7.0) };
        let speed = 8.0 + at(cx, cz, 870) * 12.0;
        let mesh = self.next_mesh();
        self.traffic.push(Car { x, y: 0.55, z, ns, speed, cx, cz, mesh });
    }

    fn traffic_lights(&mut self, chunk: &mut Chunk, wx: f64, wz: f64) {
        for (x, z, _) in light_posts(wx, wz) {
            self.solid(chunk, [x, 2.5, z], [0.5, 5.0, 0.5], Hit::Pole);
        }
    }

    /// What is near enough to be hit (`getCollidables`).
    pub fn collidables(&self, x: f64, z: f64, radius: f64) -> Vec<Solid> {
        let mut out = Vec::new();
        let reach = (radius + CHUNK_SIZE) * (radius + CHUNK_SIZE);
        for chunk in &self.chunks {
            let dx = x - f64::from(chunk.cx) * CHUNK_SIZE;
            let dz = z - f64::from(chunk.cz) * CHUNK_SIZE;
            if dx * dx + dz * dz <= reach {
                out.extend_from_slice(&chunk.solids);
            }
        }
        for car in &self.traffic {
            let (dx, dz) = (x - car.x, z - car.z);
            if dx * dx + dz * dz <= radius * radius {
                out.push(Solid::turned([car.x, car.y, car.z], car.rot(), TRAFFIC, Hit::Traffic, car.mesh));
            }
        }
        out
    }

    /// The buildings, barriers and poles close by (`getNearbyStatic`).
    pub fn nearby_static(&self, x: f64, z: f64, radius: f64) -> Vec<Solid> {
        let mut out = Vec::new();
        let ccx = kit::js::round(x / CHUNK_SIZE);
        let ccz = kit::js::round(z / CHUNK_SIZE);
        for dx in -1..=1 {
            for dz in -1..=1 {
                let Some(chunk) = self.chunk(ccx + dx, ccz + dz) else { continue };
                for s in &chunk.solids {
                    if !matches!(s.kind, Hit::Building | Hit::Barrier | Hit::Pole) {
                        continue;
                    }
                    let ddx = (s.min[0] + s.max[0]) * 0.5 - x;
                    let ddz = (s.min[2] + s.max[2]) * 0.5 - z;
                    if ddx * ddx + ddz * ddz <= radius * radius {
                        out.push(*s);
                    }
                }
            }
        }
        out
    }

    pub fn ground_height(&self, x: f64, z: f64) -> f64 {
        let cx = kit::js::round(x / CHUNK_SIZE);
        let cz = kit::js::round(z / CHUNK_SIZE);
        let Some(chunk) = self.chunk(cx, cz) else { return 0.0 };
        let local_x = x - f64::from(cx) * CHUNK_SIZE;
        let local_z = z - f64::from(cz) * CHUNK_SIZE;
        let on_deck = |local: f64| local.abs() < HIGHWAY_WIDTH / 2.0 + 0.5;
        let (across, along, t) = match chunk.block {
            Block::HighwayNs => (local_x, 0.0, Some(1.0)),
            Block::HighwayEw => (local_z, 0.0, Some(1.0)),
            Block::RampUpNs => (local_x, local_z, None),
            Block::RampDownNs => (local_x, -local_z, None),
            Block::RampUpEw => (local_z, local_x, None),
            Block::RampDownEw => (local_z, -local_x, None),
            _ => return 0.0,
        };
        if !on_deck(across) {
            return 0.0;
        }
        if let Some(t) = t {
            return t * HIGHWAY_HEIGHT;
        }
        // `(1 - t) * H` for a ramp down, summed as the script sums it.
        let down = matches!(chunk.block, Block::RampDownNs | Block::RampDownEw);
        let along = if down { -along } else { along };
        let t = (along + CHUNK_SIZE / 2.0) / CHUNK_SIZE;
        if down { (1.0 - t) * HIGHWAY_HEIGHT } else { t * HIGHWAY_HEIGHT }
    }
}

/// A crossing or a straight road some way off (`findRoadTarget`), crossings first.
pub fn find_road_target(x: f64, z: f64, least: f64, most: f64, dice: Dice) -> Option<At> {
    let ocx = kit::js::round(x / CHUNK_SIZE);
    let ocz = kit::js::round(z / CHUNK_SIZE);
    let min_c = 1.max((least / CHUNK_SIZE).floor() as i32);
    let max_c = (min_c + 1).max((most / CHUNK_SIZE).ceil() as i32);
    let (mut crosses, mut roads) = (Vec::new(), Vec::new());
    for dx in -max_c..=max_c {
        for dz in -max_c..=max_c {
            let d = f64::from(dx * dx + dz * dz).sqrt();
            if d < f64::from(min_c) || d > f64::from(max_c) {
                continue;
            }
            let (cx, cz) = (ocx + dx, ocz + dz);
            match block(cx, cz) {
                Block::Cross => crosses.push((cx, cz)),
                Block::RoadNs | Block::RoadEw => roads.push((cx, cz)),
                _ => {}
            }
        }
    }
    let pool = if crosses.is_empty() { roads } else { crosses };
    if pool.is_empty() {
        return None;
    }
    let (cx, cz) = pool[(dice() * pool.len() as f64).floor() as usize];
    Some(At { x: f64::from(cx) * CHUNK_SIZE, z: f64::from(cz) * CHUNK_SIZE })
}

pub fn lamp_posts(wx: f64, wz: f64, ns: bool) -> [(f64, f64); 2] {
    let off = ROAD_WIDTH / 2.0 + 1.0;
    if ns { [(wx - off, wz - 15.0), (wx + off, wz + 15.0)] } else { [(wx - 15.0, wz - off), (wx + 15.0, wz + off)] }
}

pub fn highway_pillars(wx: f64, wz: f64, ns: bool) -> impl Iterator<Item = (f64, f64)> {
    (0..6).flat_map(move |i| {
        let along = -CHUNK_SIZE / 2.0 + CHUNK_SIZE * (f64::from(i) + 0.5) / 6.0;
        [-1.0, 1.0].map(|s| {
            let side = s * (HIGHWAY_WIDTH / 2.0 - 1.0);
            if ns { (wx + side, wz + along) } else { (wx + along, wz + side) }
        })
    })
}

/// Where the four lights of a crossing stand, and how each is turned.
pub fn light_posts(wx: f64, wz: f64) -> [(f64, f64, f64); 4] {
    use std::f64::consts::{FRAC_PI_2, PI};
    let off = ROAD_WIDTH / 2.0 + 1.0;
    [
        (wx - off, wz - off, 0.0),
        (wx + off, wz + off, PI),
        (wx + off, wz - off, -FRAC_PI_2),
        (wx - off, wz + off, FRAC_PI_2),
    ]
}
