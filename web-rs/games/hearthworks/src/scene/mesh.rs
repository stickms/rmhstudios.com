//! The ground, the roads and the zone pads as arrays for the graphics card (`art/terrain-mesh.ts`, `art/city-mesh.ts`).
//! `tests/play.rs` holds them to the TypeScript's.

use crate::engine::city_cells::{FLAG_CONNECTED, cell_level, cell_road, cell_zone, road_link};
use crate::engine::data::PALETTE;
use crate::engine::ids::{TerrainKind, ZoneId};
use crate::engine::nav::tile_top;
use crate::engine::types::{LEVEL_HEIGHT, WATER_LEVEL, World};

/// Linear light.
pub type Rgb = [f64; 3];
type V3 = [f64; 3];

/// How far below the rim the skirt walls reach.
const SKIRT: f64 = 0.7;
const SHADE: [f64; 4] = [1.0, 0.93, 0.85, 0.76];
pub const ROAD_HALF_WIDTH: f64 = 0.3;
pub const ROAD_LIFT: f64 = 0.025;
const ZONE_LIFT: f64 = 0.012;
const ZONE_INSET: f64 = 0.04;
const UP: V3 = [0.0, 1.0, 0.0];

#[derive(Debug, Default)]
pub struct Mesh {
    pub positions: Vec<V3>,
    pub normals: Vec<V3>,
    pub colors: Vec<Rgb>,
    pub indices: Vec<u32>,
}

impl Mesh {
    /// Four corners in order, wound so that the face looks along `normal`.
    fn quad(&mut self, v: [V3; 4], colors: [Rgb; 4], normal: V3) {
        let base = self.positions.len() as u32;
        self.positions.extend(v);
        self.colors.extend(colors);
        self.normals.extend([normal; 4]);
        let e1 = [v[1][0] - v[0][0], v[1][1] - v[0][1], v[1][2] - v[0][2]];
        let e2 = [v[2][0] - v[0][0], v[2][1] - v[0][1], v[2][2] - v[0][2]];
        let cross = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        let facing = cross[0] * normal[0] + cross[1] * normal[1] + cross[2] * normal[2] >= 0.0;
        let order = if facing { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
        self.indices.extend(order.map(|k| base + k));
    }
}

/// A palette's colour as `0xrrggbb`.
pub fn rgb(name: &str) -> u32 {
    PALETTE.get(name).and_then(|hex| u32::from_str_radix(hex.0.trim_start_matches('#'), 16).ok()).unwrap_or(0)
}

fn linear(name: &str) -> Rgb {
    let part = |c: u32| {
        let c = f64::from(c & 255) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { libm::pow((c + 0.055) / 1.055, 2.4) }
    };
    let n = rgb(name);
    [part(n >> 16), part(n >> 8), part(n)]
}

fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn scale(a: Rgb, k: f64) -> Rgb {
    a.map(|one| one * k)
}

fn lattice(seed: i64, ix: i64, iz: i64) -> f64 {
    let mut h = (ix as i32).wrapping_mul(374_761_393)
        ^ (iz as i32).wrapping_mul(668_265_263)
        ^ (seed as i32).wrapping_mul(1_274_126_177);
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1_274_126_177);
    h = (h ^ ((h as u32) >> 16) as i32).wrapping_mul(2_246_822_519_u32 as i32);
    f64::from((h ^ ((h as u32) >> 15) as i32) as u32) / 4_294_967_296.0
}

/// `valueNoise` of `world/noise.ts`.
fn noise(seed: i64, x: f64, z: f64) -> f64 {
    let fade = |t: f64| t * t * (3.0 - 2.0 * t);
    let (x0, z0) = (x.floor(), z.floor());
    let (fx, fz) = (fade(x - x0), fade(z - z0));
    let (ix, iz) = (x0 as i64, z0 as i64);
    let a = lattice(seed, ix, iz);
    let b = lattice(seed, ix + 1, iz);
    let c = lattice(seed, ix, iz + 1);
    let d = lattice(seed, ix + 1, iz + 1);
    a + (b - a) * fx + (c - a) * fz + (a - b - c + d) * fx * fz
}

/// A tile's colour: its terrain's, with a tint that wanders and a little grain.
fn tile_color(w: &World, x: i64, z: i64) -> Rgb {
    let kind = w.terrain[(z * w.size + x) as usize];
    let base = linear(match kind {
        TerrainKind::Water => "water",
        TerrainKind::Sand => "sand",
        TerrainKind::Grass => "aqua",
        TerrainKind::Forest => "leaf",
        TerrainKind::Rock => "stone",
    });
    let (fx, fz) = (x as f64, z as f64);
    // `seed ^ n` as script has it: on the low 32 bits.
    let seed = |n: i64| i64::from(w.seed as i32 ^ n as i32);
    let wander = noise(seed(0x51ed), fx / 4.5, fz / 4.5);
    let grain = noise(seed(0x2f1), fx * 3.7, fz * 3.7);
    let c = match kind {
        TerrainKind::Grass => mix(base, linear("leaf"), wander * 0.55),
        TerrainKind::Forest => mix(base, linear("leafDeep"), wander * 0.5),
        TerrainKind::Sand => mix(base, linear("butter"), wander * 0.4),
        TerrainKind::Water => mix(base, linear("powder"), wander * 0.5),
        TerrainKind::Rock => base,
    };
    scale(c, 0.96 + grain * 0.08)
}

/// The ground: flat-topped columns with cliff walls, their colours blended where tiles meet.
pub fn terrain(w: &World) -> Mesh {
    let n = w.size;
    let inside = |x: i64, z: i64| x >= 0 && z >= 0 && x < n && z < n;
    let top = |x: i64, z: i64| {
        inside(x, z).then(|| {
            let i = (z * n + x) as usize;
            (if w.terrain[i] == TerrainKind::Water { WATER_LEVEL } else { w.height[i] }) as f64 * LEVEL_HEIGHT
        })
    };
    let colors: Vec<Rgb> = (0..n * n).map(|i| tile_color(w, i % n, i / n)).collect();
    // Where up to four tiles meet.
    let corner = |i: i64, j: i64| {
        let (mut sum, mut count) = ([0.0; 3], 0);
        for (dx, dz) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
            let (x, z) = (i + dx, j + dz);
            if inside(x, z) {
                let color = colors[(z * n + x) as usize];
                sum = std::array::from_fn(|k| sum[k] + color[k]);
                count += 1;
            }
        }
        if count == 0 { [0.0; 3] } else { sum.map(|one| one / f64::from(count)) }
    };
    let mut mesh = Mesh::default();
    for z in 0..n {
        for x in 0..n {
            let Some(y) = top(x, z) else { continue };
            let (fx, fz) = (x as f64, z as f64);
            let (x0, x1, z0, z1) = (fx - 0.5, fx + 0.5, fz - 0.5, fz + 0.5);
            // Darker in a corner that a taller neighbour stands over.
            let occluded = |sx: i64, sz: i64| {
                let higher = |tx: i64, tz: i64| top(tx, tz).is_some_and(|t| t > y + 1e-6);
                let (a, b) = (higher(x + sx, z), higher(x, z + sz));
                if a && b { 3 } else { usize::from(a) + usize::from(b) + usize::from(higher(x + sx, z + sz)) }
            };
            mesh.quad(
                [[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]],
                [
                    scale(corner(x, z), SHADE[occluded(-1, -1)]),
                    scale(corner(x + 1, z), SHADE[occluded(1, -1)]),
                    scale(corner(x + 1, z + 1), SHADE[occluded(1, 1)]),
                    scale(corner(x, z + 1), SHADE[occluded(-1, 1)]),
                ],
                UP,
            );
            // Cliffs toward a lower neighbour, and a skirt at the rim.
            let walls = [
                ((1, 0), [x1, z0], [x1, z1], (x + 1, z), (x + 1, z + 1)),
                ((-1, 0), [x0, z1], [x0, z0], (x, z + 1), (x, z)),
                ((0, 1), [x1, z1], [x0, z1], (x + 1, z + 1), (x, z + 1)),
                ((0, -1), [x0, z0], [x1, z0], (x, z), (x + 1, z)),
            ];
            for ((dx, dz), a, b, ci, cj) in walls {
                let low = top(x + dx, z + dz).unwrap_or(y - SKIRT);
                if y <= low + 1e-6 {
                    continue;
                }
                let (ca, cb) = (corner(ci.0, ci.1), corner(cj.0, cj.1));
                mesh.quad(
                    [[a[0], y, a[1]], [b[0], y, b[1]], [b[0], low, b[1]], [a[0], low, a[1]]],
                    [scale(ca, 0.86), scale(cb, 0.86), scale(cb, 0.62), scale(ca, 0.62)],
                    [dx as f64, 0.0, dz as f64],
                );
            }
        }
    }
    mesh
}

fn grain(x: i64, z: i64) -> f64 {
    let mut h = ((x + 374_761_393) as i32).wrapping_mul(668_265_263)
        ^ ((z + 1_274_126_177) as i32).wrapping_mul(2_246_822_519_u32 as i32);
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1_274_126_177);
    f64::from((h ^ ((h as u32) >> 16) as i32) as u32) / 4_294_967_296.0
}

const DIRS: [(i64, i64); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];

/// The way a road tile ramps up to a joined neighbour one block higher, and by how much.
fn ramp(w: &World, x: i64, z: i64) -> Option<((f64, f64), f64)> {
    let y = tile_top(w, x as f64, z as f64);
    DIRS.iter().find_map(|&(dx, dz)| {
        if !road_link(w, x, z, x + dx, z + dz) {
            return None;
        }
        let rise = tile_top(w, (x + dx) as f64, (z + dz) as f64) - y;
        (rise > 1e-6).then_some(((dx as f64, dz as f64), rise))
    })
}

fn unit(v: V3) -> V3 {
    let l = crate::play::camera::length(v);
    let l = if l == 0.0 { 1.0 } else { l };
    v.map(|one| one / l)
}

/// Roads: a square at each, an arm to each joined neighbour, ramping over a step.
pub fn roads(w: &World) -> Mesh {
    let n = w.size;
    let mut mesh = Mesh::default();
    let road = linear("wood");
    let paler = mix(road, linear("cream"), 0.28);
    for z in 0..n {
        for x in 0..n {
            if !cell_road(w.city.cells[(z * n + x) as usize]) {
                continue;
            }
            let (fx, fz) = (x as f64, z as f64);
            let y0 = tile_top(w, fx, fz);
            let ramp = ramp(w, x, z);
            let height = |px: f64, pz: f64| match ramp {
                None => y0 + ROAD_LIFT,
                Some((dir, rise)) => y0 + ROAD_LIFT + ((px - fx) * dir.0 + (pz - fz) * dir.1 + 0.5) * rise,
            };
            let tint = mix(paler, road, 0.5 + 0.4 * (grain(x, z) - 0.5));
            let normal = ramp.map_or(UP, |(dir, rise)| unit([-dir.0 * rise, 1.0, -dir.1 * rise]));
            let flat = |mesh: &mut Mesh, x0: f64, z0: f64, x1: f64, z1: f64| {
                mesh.quad(
                    [
                        [x0, height(x0, z0), z0],
                        [x1, height(x1, z0), z0],
                        [x1, height(x1, z1), z1],
                        [x0, height(x0, z1), z1],
                    ],
                    [tint; 4],
                    normal,
                );
            };
            let r = ROAD_HALF_WIDTH;
            flat(&mut mesh, fx - r, fz - r, fx + r, fz + r);
            // The span along one axis of an arm toward `d`.
            let span = |at: f64, d: i64| match d {
                0 => (at - r, at + r),
                1.. => (at + r, at + 0.5),
                _ => (at - 0.5, at - r),
            };
            for (dx, dz) in DIRS {
                if road_link(w, x, z, x + dx, z + dz) {
                    let ((x0, x1), (z0, z1)) = (span(fx, dx), span(fz, dz));
                    flat(&mut mesh, x0, z0, x1, z1);
                }
            }
            if let Some((dir, _)) = ramp {
                // The wedge's long sides, down to the ground.
                let dark = scale(road, 0.78);
                let (px, pz) = (dir.1, dir.0);
                for side in [-1.0, 1.0] {
                    let (ox, oz) = (side * r * px, side * r * pz);
                    let low = [fx - dir.0 * 0.5 + ox, y0, fz - dir.1 * 0.5 + oz];
                    let high = [fx + dir.0 * 0.5 + ox, y0, fz + dir.1 * 0.5 + oz];
                    mesh.quad(
                        [
                            low,
                            high,
                            [high[0], height(high[0], high[2]), high[2]],
                            [low[0], height(low[0], low[2]), low[2]],
                        ],
                        [dark; 4],
                        [side * px, 0.0, side * pz],
                    );
                }
            }
        }
    }
    mesh
}

/// The tinted pad of each zoned tile, fainter where no road reaches.
pub fn zones(w: &World) -> Mesh {
    let n = w.size;
    let mut mesh = Mesh::default();
    let ground = linear("aqua");
    for z in 0..n {
        for x in 0..n {
            let i = (z * n + x) as usize;
            let cell = w.city.cells[i];
            let Some(zone) = cell_zone(cell) else { continue };
            let amount = if cell_level(cell) > 0 {
                0.55
            } else if w.city.flags[i] & FLAG_CONNECTED != 0 {
                0.85
            } else {
                0.65
            };
            let tint = linear(match zone {
                ZoneId::Homes => "blush",
                ZoneId::Market => "butter",
                ZoneId::Workshop => "stone",
            });
            let color = mix(ground, tint, amount);
            let (fx, fz) = (x as f64, z as f64);
            let y = tile_top(w, fx, fz) + ZONE_LIFT;
            let e = 0.5 - ZONE_INSET;
            mesh.quad(
                [[fx - e, y, fz - e], [fx + e, y, fz - e], [fx + e, y, fz + e], [fx - e, y, fz + e]],
                [color; 4],
                UP,
            );
        }
    }
    mesh
}
