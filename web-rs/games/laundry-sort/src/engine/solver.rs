//! Soft cloth, by position-based dynamics with compliance (XPBD), in small substeps.
//!
//! Points are kept in single precision and moved in double, as the TypeScript keeps them in `Float32Array`s: only so
//! do both pages have the same laundry after a minute.

use super::arena::{Arena, Box3};
use super::data::{Kind, RULES};
use super::script::{cos, hypot, sin};
use super::topology::{self, Links, Topology};

const GRAVITY: f64 = -9.81;
/// How much a link gives, in m²/N: cotton does not stretch, and folds easily.
const GIVE_STRUCTURAL: f64 = 0.0;
const GIVE_SHEAR: f64 = 5e-6;
const GIVE_BENDING: f64 = 9e-3;
/// Drag whichever way the cloth faces, and that against its face: what makes it slew and turn as it falls.
const DRAG: f64 = 1.6;
const DRAG_FACE: f64 = 2.2;
/// The draft at the chute, which has died before it reaches the bins.
const WIND: f64 = 0.55;
const WIND_FLOOR: f64 = 1.3;
const WIND_RAMP: f64 = 1.8;
/// How near a ray must pass a point to take hold of it, and what comes along with it.
const GRAB_RADIUS: f64 = 0.17;
const GRIP_RADIUS: f64 = 0.1;
const GRIP_STRENGTH: f64 = 0.5;
/// Metres a second, below which a garment lies still.
pub const REST_SPEED: f64 = 0.35;
const BUCKETS: usize = 2048;
const MOST_POINTS: usize = 1024;
/// Triangles looked at for which way a garment faces.
const NORMAL_SAMPLES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Falling,
    Sorted,
    Missed,
}

pub struct Garment {
    pub id: u32,
    pub kind: Kind,
    /// Its wash.
    pub color: usize,
    pub topology: &'static Topology,
    /// Three numbers for each point: where it is, where it was as the substep began, and how fast it goes.
    pub pos: Vec<f32>,
    prev: Vec<f32>,
    pub vel: Vec<f32>,
    last_tick: Vec<f32>,
    /// As the last tick began: it is drawn between the two.
    pub drawn_from: Vec<f32>,
    pub state: State,
    /// Seconds it has lain still.
    pub resting: f64,
    /// When it is taken away, once it counted.
    pub expires: Option<f64>,
    pub center: [f64; 3],
    normal: [f64; 3],
    /// How fast its points went, on the whole, over the last tick.
    pub speed: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Ray {
    pub from: [f64; 3],
    /// Of length 1.
    pub way: [f64; 3],
}

/// One garment in the hand.
struct Grip {
    garment: u32,
    points: Vec<usize>,
    weights: Vec<f32>,
    offsets: Vec<f32>,
    /// It is drawn along a plane through where it was taken, facing the eye.
    plane: [f64; 3],
    normal: [f64; 3],
    to: [f64; 3],
}

/// A garment as it leaves the chute.
#[derive(Clone, Debug)]
pub struct Spawn {
    pub kind: Kind,
    pub color: usize,
    pub x: f64,
    pub z: f64,
    pub roll: f64,
    pub yaw: f64,
    pub vx: f64,
    pub vy: f64,
    pub spin: [f64; 3],
    /// How far it bulges: a flat sheet has no side to fold to.
    pub bow: f64,
}

/// Every garment's points in a row, for cloth against cloth.
#[derive(Default)]
struct Flat {
    at: Vec<[f32; 3]>,
    radius: Vec<f32>,
    /// Which garment, and which of its points.
    whose: Vec<(u32, u32)>,
    counts: Vec<u32>,
    cursor: Vec<u32>,
    sorted: Vec<u32>,
}

pub struct World {
    pub garments: Vec<Garment>,
    /// Seconds simulated.
    pub time: f64,
    arena: Arena,
    next: u32,
    grips: Vec<Grip>,
    flat: Flat,
    near: Vec<usize>,
    cell: f64,
}

/// `at[i] += by`, as a `Float32Array` does it.
#[inline]
fn add(at: &mut f32, by: f64) {
    *at = (f64::from(*at) + by) as f32;
}

#[inline]
fn three(of: &[f32], point: usize) -> [f64; 3] {
    let at = &of[point * 3..point * 3 + 3];
    [f64::from(at[0]), f64::from(at[1]), f64::from(at[2])]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl World {
    pub fn new(arena: Arena) -> Self {
        Self {
            garments: Vec::new(),
            time: 0.0,
            arena,
            next: 1,
            grips: Vec::new(),
            flat: Flat::default(),
            near: Vec::new(),
            cell: topology::thickest() * 2.0,
        }
    }

    pub fn arena(&self) -> &Arena {
        &self.arena
    }

    pub fn spawn(&mut self, from: &Spawn) {
        let topology = topology::of(from.kind);
        let height = RULES.arena.spawn_y;
        let (cr, sr, cy, sy) = (cos(from.roll), sin(from.roll), cos(from.yaw), sin(from.yaw));
        let last_col = (topology.cols - 1).max(1) as f64;
        let last_row = (topology.rows - 1).max(1) as f64;
        let mut pos = Vec::with_capacity(topology.count * 3);
        let mut vel = Vec::with_capacity(topology.count * 3);
        let half_turn = std::f64::consts::PI;
        for (rest, cell) in topology.rest.iter().zip(&topology.cells) {
            let [rx, ry] = rest.map(f64::from);
            let x1 = rx * cr - ry * sr;
            let y1 = rx * sr + ry * cr;
            let bow = from.bow
                * sin((f64::from(cell[0]) / last_col) * half_turn)
                * sin((f64::from(cell[1]) / last_row) * half_turn);
            let x2 = x1 * cy;
            let z2 = -x1 * sy + bow;
            pos.extend([(from.x + x2) as f32, (height + y1) as f32, (from.z + z2) as f32]);
            // It tumbles around its own middle.
            let [spin_x, spin_y, spin_z] = from.spin;
            vel.extend([
                (from.vx + (spin_y * z2 - spin_z * y1)) as f32,
                (from.vy + (spin_z * x2 - spin_x * z2)) as f32,
                (spin_x * y1 - spin_y * x2) as f32,
            ]);
        }
        let mut garment = Garment {
            id: self.next,
            kind: from.kind,
            color: from.color,
            topology,
            prev: pos.clone(),
            vel,
            last_tick: pos.clone(),
            drawn_from: pos.clone(),
            pos,
            state: State::Falling,
            resting: 0.0,
            expires: None,
            center: [0.0; 3],
            normal: [0.0, 0.0, 1.0],
            speed: 0.0,
        };
        self.next += 1;
        garment.measure(0.0);
        self.garments.push(garment);
    }

    pub fn remove(&mut self, id: u32) {
        self.garments.retain(|garment| garment.id != id);
        self.grips.retain(|grip| grip.garment != id);
    }

    pub fn holds(&self, id: u32) -> bool {
        self.grips.iter().any(|grip| grip.garment == id)
    }

    pub fn step(&mut self, dt: f64, substeps: usize) {
        let h = dt / substeps as f64;
        for garment in &mut self.garments {
            garment.drawn_from.copy_from_slice(&garment.pos);
            garment.face();
        }
        for step in 0..substeps {
            self.integrate(h);
            let inverse = 1.0 / (h * h);
            for garment in &mut self.garments {
                let topology = garment.topology;
                hold(&mut garment.pos, &topology.structural, GIVE_STRUCTURAL * inverse);
                hold(&mut garment.pos, &topology.shear, GIVE_SHEAR * inverse);
                hold(&mut garment.pos, &topology.bending, GIVE_BENDING * inverse);
            }
            self.pull();
            // The dear one, and once a tick looks the same. The walls need every substep, or cloth goes through them.
            if step == 0 {
                self.touch_cloth();
            }
            self.touch_room();
            let inverse = 1.0 / h;
            for garment in &mut self.garments {
                for ((v, p), was) in garment.vel.iter_mut().zip(&garment.pos).zip(&garment.prev) {
                    *v = ((f64::from(*p) - f64::from(*was)) * inverse) as f32;
                }
            }
        }
        self.time += dt;
        for garment in &mut self.garments {
            garment.measure(dt);
            // One held still is being aimed, and does not lie there.
            let held = self.grips.iter().any(|grip| grip.garment == garment.id);
            garment.resting = if garment.speed < REST_SPEED && !held { garment.resting + dt } else { 0.0 };
        }
    }

    /// Gravity and the room's air, a function of the time and the place.
    fn integrate(&mut self, h: f64) {
        let t = self.time;
        let (ripple_sin, ripple_cos) = (sin(t * 5.3), cos(t * 5.3));
        for garment in &mut self.garments {
            let topology = garment.topology;
            let sail = topology.drag * DRAG;
            let damping = 1.0 / (1.0 + sail * h);
            let drift_x = WIND * sin(t * 1.7 + garment.center[1] * 0.9);
            let drift_z = WIND * 0.5 * sin(t * 1.1 + garment.center[0] * 0.7);
            let face = DRAG_FACE * topology.drag * h;
            let [nx, ny, nz] = garment.normal;
            let points = garment.pos.as_chunks_mut::<3>().0.iter_mut();
            let rest = garment.vel.as_chunks_mut::<3>().0.iter_mut().zip(garment.prev.as_chunks_mut::<3>().0);
            for ((pos, (vel, prev)), phase) in points.zip(rest).zip(&topology.ripple) {
                let draft = ((f64::from(pos[1]) - WIND_FLOOR) / WIND_RAMP).clamp(0.0, 1.0);
                let ripple = ripple_sin * f64::from(phase[0]) + ripple_cos * f64::from(phase[1]);
                let wind_x = draft * (drift_x + 0.7 * ripple);
                let wind_z = draft * drift_z;
                vel[0] = ((f64::from(vel[0]) + wind_x * sail * h) * damping) as f32;
                vel[1] = ((f64::from(vel[1]) + GRAVITY * h) * damping) as f32;
                vel[2] = ((f64::from(vel[2]) + wind_z * sail * h) * damping) as f32;
                let along = f64::from(vel[0]) * nx + f64::from(vel[1]) * ny + f64::from(vel[2]) * nz;
                add(&mut vel[0], -(along * nx * face));
                add(&mut vel[1], -(along * ny * face));
                add(&mut vel[2], -(along * nz * face));
                *prev = *pos;
                for (p, v) in pos.iter_mut().zip(vel) {
                    add(p, f64::from(*v) * h);
                }
            }
        }
    }

    /// What is in the hand goes towards it.
    fn pull(&mut self) {
        for grip in self.grips.iter().rev() {
            let Some(garment) = self.garments.iter_mut().find(|garment| garment.id == grip.garment) else { continue };
            for (k, point) in grip.points.iter().enumerate() {
                let pull = GRIP_STRENGTH * f64::from(grip.weights[k]);
                for axis in 0..3 {
                    let to = grip.to[axis] + f64::from(grip.offsets[k * 3 + axis]);
                    let at = &mut garment.pos[point * 3 + axis];
                    let by = (to - f64::from(*at)) * pull;
                    add(at, by);
                }
            }
        }
    }

    /// Out of the room's boxes by the shortest way. Cloth does not bounce, and slides as the surface lets it.
    fn touch_room(&mut self) {
        let boxes = &self.arena.boxes;
        for garment in &mut self.garments {
            let shell = &garment.topology.shell;
            let r = f64::from(shell.max_contact_pad);
            let (mut low, mut high) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
            for point in garment.pos.as_chunks::<3>().0 {
                for axis in 0..3 {
                    low[axis] = low[axis].min(point[axis]);
                    high[axis] = high[axis].max(point[axis]);
                }
            }
            let (low, high) = (low.map(f64::from), high.map(f64::from));
            let apart = |b: &Box3| (0..3).any(|a| high[a] + r < b.min[a] || low[a] - r > b.max[a]);
            self.near.clear();
            self.near.extend((0..boxes.len()).filter(|i| !apart(&boxes[*i])));
            if self.near.is_empty() {
                continue;
            }
            for (point, pad) in shell.contact_pad.iter().enumerate() {
                let half = f64::from(*pad);
                let at = three(&garment.pos, point);
                let touched = self.near.iter().map(|i| &boxes[*i]).find(|b| b.holds(at[0], at[1], at[2], half));
                let Some(b) = touched else { continue };
                let (mut best, mut axis, mut sign) = (f64::INFINITY, 0, -1.0);
                for a in 0..3 {
                    for (way, out) in [(-1.0, at[a] - (b.min[a] - half)), (1.0, b.max[a] + half - at[a])] {
                        if out < best {
                            (best, axis, sign) = (out, a, way);
                        }
                    }
                }
                let ix = point * 3;
                add(&mut garment.pos[ix + axis], best * sign);
                garment.prev[ix + axis] = garment.pos[ix + axis];
                for a in (0..3).filter(|a| *a != axis) {
                    let p = f64::from(garment.pos[ix + a]);
                    garment.prev[ix + a] = (p - (p - f64::from(garment.prev[ix + a])) * b.friction) as f32;
                }
            }
        }
    }

    /// Cloth against cloth, through a hash of the space: without it a full bin is one flickering lump.
    fn touch_cloth(&mut self) {
        let flat = &mut self.flat;
        flat.at.clear();
        flat.radius.clear();
        flat.whose.clear();
        for (whose, garment) in self.garments.iter().enumerate() {
            for (point, at) in garment.pos.as_chunks::<3>().0.iter().enumerate() {
                if flat.at.len() < MOST_POINTS {
                    flat.at.push(*at);
                    flat.radius.push(garment.topology.shell.self_radius[point]);
                    flat.whose.push((whose as u32, point as u32));
                }
            }
        }
        let count = flat.at.len();
        if count < 2 {
            return;
        }
        let inverse = 1.0 / self.cell;
        let place = |at: [f32; 3]| at.map(|v| (f64::from(v) * inverse).floor() as i32);
        flat.counts.clear();
        flat.counts.resize(BUCKETS + 1, 0);
        for at in &flat.at {
            flat.counts[bucket(place(*at)) + 1] += 1;
        }
        for b in 0..BUCKETS {
            flat.counts[b + 1] += flat.counts[b];
        }
        flat.cursor.clear();
        flat.cursor.extend(&flat.counts[..BUCKETS]);
        flat.sorted.clear();
        flat.sorted.resize(count, 0);
        for i in 0..count {
            let next = &mut flat.cursor[bucket(place(flat.at[i]))];
            flat.sorted[*next as usize] = i as u32;
            *next += 1;
        }
        for i in 0..count {
            let [gx, gy, gz] = place(flat.at[i]);
            let ri = f64::from(flat.radius[i]);
            for ox in -1..=1 {
                for oy in -1..=1 {
                    for oz in -1..=1 {
                        let b = bucket([gx + ox, gy + oy, gz + oz]);
                        for s in flat.counts[b]..flat.counts[b + 1] {
                            let j = flat.sorted[s as usize] as usize;
                            // A pair is parted once, by the first of the two.
                            if j <= i {
                                continue;
                            }
                            let ((gi, pi), (gj, pj)) = (flat.whose[i], flat.whose[j]);
                            if gi == gj {
                                // Neighbours in the weave are its business.
                                let cells = &self.garments[gi as usize].topology.cells;
                                let ([ca, ra], [cb, rb]) = (cells[pi as usize], cells[pj as usize]);
                                if (ca - cb).abs() <= 1 && (ra - rb).abs() <= 1 {
                                    continue;
                                }
                            }
                            let least = ri + f64::from(flat.radius[j]);
                            let (a, b) = (flat.at[i].map(f64::from), flat.at[j].map(f64::from));
                            let way = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
                            let square = dot(way, way);
                            if square >= least * least {
                                continue;
                            }
                            let d = square.sqrt();
                            let normal = if d < 1e-6 {
                                // In one place, they have no way apart. Any will do that is the same for everyone.
                                let axis = (i + j) % 3;
                                [0, 1, 2].map(|a| if a == axis { 1.0 } else { 0.0 })
                            } else {
                                way.map(|v| v / d)
                            };
                            let push = (least - d) * 0.5;
                            for axis in 0..3 {
                                add(&mut flat.at[i][axis], normal[axis] * push);
                                add(&mut flat.at[j][axis], -(normal[axis] * push));
                            }
                            for (whose, point, slot) in [(gi, pi, i), (gj, pj, j)] {
                                let ix = point as usize * 3;
                                self.garments[whose as usize].pos[ix..ix + 3].copy_from_slice(&flat.at[slot]);
                            }
                        }
                    }
                }
            }
        }
    }

    // ── The hand ────────────────────────────────────────────────────────────────────────────────────────────────

    /// Closes the hand on a ray: whatever falls through it and is not held yet comes along. One hand, many garments;
    /// letting go drops them all.
    pub fn grab(&mut self, ray: &Ray) -> bool {
        let hits: Vec<(u32, usize)> = self
            .garments
            .iter()
            .filter(|garment| garment.state == State::Falling && !self.holds(garment.id))
            .filter_map(|garment| Some((garment.id, garment.met(ray)?)))
            .collect();
        for (id, point) in &hits {
            let Some(garment) = self.garments.iter().find(|garment| garment.id == *id) else { continue };
            let at = three(&garment.pos, *point);
            let mut grip = Grip {
                garment: *id,
                points: Vec::new(),
                weights: Vec::new(),
                offsets: Vec::new(),
                plane: at,
                normal: ray.way.map(|v| -v),
                to: at,
            };
            for i in 0..garment.topology.count {
                let p = three(&garment.pos, i);
                let off = [p[0] - at[0], p[1] - at[1], p[2] - at[2]];
                let d = hypot(off);
                if d <= GRIP_RADIUS {
                    grip.points.push(i);
                    grip.weights.push((1.0 - (d / GRIP_RADIUS) * 0.65) as f32);
                    grip.offsets.extend(off.map(|v| v as f32));
                }
            }
            self.grips.push(grip);
        }
        !hits.is_empty()
    }

    /// Aims everything in the hand.
    pub fn aim(&mut self, ray: &Ray) {
        let room = &RULES.arena;
        for grip in &mut self.grips {
            let along = dot(ray.way, grip.normal);
            if along.abs() < 1e-6 {
                continue;
            }
            let to = [grip.plane[0] - ray.from[0], grip.plane[1] - ray.from[1], grip.plane[2] - ray.from[2]];
            let t = dot(to, grip.normal) / along;
            if t <= 0.0 {
                continue;
            }
            // Not through the walls: the cloth would shudder against them.
            let margin = 0.25;
            let [x, y, z] = [0, 1, 2].map(|a| ray.from[a] + ray.way[a] * t);
            grip.to = [
                x.clamp(-room.half_width + margin, room.half_width - margin),
                y.max(room.floor_y + margin),
                z.clamp(-room.half_depth + margin, room.half_depth - margin),
            ];
        }
    }

    /// Opens the hand. What it threw keeps its speed.
    pub fn release(&mut self) {
        self.grips.clear();
    }

    /// How much of a garment is in a box.
    pub fn part_inside(garment: &Garment, b: &Box3) -> f64 {
        let inside = garment.pos.as_chunks::<3>().0.iter().filter(|p| {
            let [x, y, z] = p.map(f64::from);
            b.holds(x, y, z, 0.0)
        });
        inside.count() as f64 / garment.topology.count as f64
    }
}

impl Garment {
    /// Which way the cloth faces on the whole. A crumpled one keeps the way it had.
    fn face(&mut self) {
        let index = &self.topology.index;
        let stride = (index.len() / NORMAL_SAMPLES).max(1);
        let mut n = [0.0; 3];
        for abc in index.iter().step_by(stride) {
            let [a, b, c] = abc.map(|i| three(&self.pos, usize::from(i)));
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            n[0] += u[1] * v[2] - u[2] * v[1];
            n[1] += u[2] * v[0] - u[0] * v[2];
            n[2] += u[0] * v[1] - u[1] * v[0];
        }
        let length = dot(n, n).sqrt();
        if length >= 1e-9 {
            self.normal = n.map(|v| v / length);
        }
    }

    /// Its middle and, over `dt`, how fast it went.
    fn measure(&mut self, dt: f64) {
        let n = self.topology.count as f64;
        let mut sum = [0.0; 3];
        let mut way = 0.0;
        for (p, was) in self.pos.as_chunks::<3>().0.iter().zip(self.last_tick.as_chunks::<3>().0) {
            let p = p.map(f64::from);
            for axis in 0..3 {
                sum[axis] += p[axis];
            }
            if dt > 0.0 {
                way += hypot([p[0] - f64::from(was[0]), p[1] - f64::from(was[1]), p[2] - f64::from(was[2])]);
            }
        }
        self.center = sum.map(|v| v / n);
        if dt > 0.0 {
            self.speed = way / n / dt;
            self.last_tick.copy_from_slice(&self.pos);
        }
    }

    /// Its first point along a ray that passes near enough.
    fn met(&self, ray: &Ray) -> Option<usize> {
        let (mut best, mut found) = (f64::INFINITY, None);
        for i in 0..self.topology.count {
            let p = three(&self.pos, i);
            let to = [p[0] - ray.from[0], p[1] - ray.from[1], p[2] - ray.from[2]];
            let along = dot(to, ray.way);
            if along <= 0.0 || along >= best {
                continue;
            }
            let off = [0, 1, 2].map(|a| to[a] - ray.way[a] * along);
            if dot(off, off) <= GRAB_RADIUS * GRAB_RADIUS {
                (best, found) = (along, Some(i));
            }
        }
        found
    }
}

/// One pass over links that want their length back. `give` is their compliance over the substep squared, which makes
/// them as stiff at any number of substeps.
fn hold(pos: &mut [f32], links: &Links, give: f64) {
    for (pair, rest) in links.pairs.iter().zip(&links.rest) {
        let [a, b] = pair.map(|p| usize::from(p) * 3);
        let way = [0, 1, 2].map(|axis| f64::from(pos[a + axis]) - f64::from(pos[b + axis]));
        let square = dot(way, way);
        if square < 1e-12 {
            continue;
        }
        let length = square.sqrt();
        // Every point weighs the same, 1.
        let lambda = -(length - f64::from(*rest)) / (2.0 + give);
        let by = lambda / length;
        for axis in 0..3 {
            add(&mut pos[a + axis], way[axis] * by);
            add(&mut pos[b + axis], -(way[axis] * by));
        }
    }
}

/// Teschner's hash of a cell of the space.
fn bucket([x, y, z]: [i32; 3]) -> usize {
    let mixed = x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663) ^ z.wrapping_mul(83_492_791);
    mixed as u32 as usize & (BUCKETS - 1)
}
