//! `bots/nav/nav-mesh.ts`: rectangles of ground on a grid, the ways between them, what the map has there, and which
//! groups of them ("sectors") may see each other. The SDK's CNavMesh and CTFNavArea do the same.
//!
//! An area's floor is a plane: `z = cz + dzdx * (x - cx) + dzdy * (y - cy)`.

use source_formats::math::Vec3;

/// The standing hull does not fit: crouch through.
pub const NAV_CROUCH: u32 = 1 << 0;
/// Feet in water.
pub const NAV_WATER: u32 = 1 << 1;
/// Inside a team's func_respawnroom.
pub const NAV_RED_SPAWN: u32 = 1 << 2;
pub const NAV_BLUE_SPAWN: u32 = 1 << 3;
/// Inside a trigger_capture_area.
pub const NAV_CAPTURE: u32 = 1 << 4;
/// Inside a func_regenerate.
pub const NAV_RESUPPLY: u32 = 1 << 5;
/// Holds a health kit, an ammo pack.
pub const NAV_HEALTH: u32 = 1 << 6;
pub const NAV_AMMO: u32 = 1 << 7;
/// Overlaps a door or a brush that is switched: looked at while the game runs.
pub const NAV_DOOR: u32 = 1 << 8;
/// Head under water.
pub const NAV_DEEP_WATER: u32 = 1 << 9;
/// Near a payload track.
pub const NAV_CART_PATH: u32 = 1 << 10;
/// Inside a func_capturezone.
pub const NAV_CAPTURE_ZONE: u32 = 1 << 11;

// Kinds of connection, the easiest first.
pub const CONN_WALK: u8 = 0;
/// A ledge up to the jump height, or something to hop over.
pub const CONN_JUMP: u8 = 1;
/// Off a ledge, one way when it is too high to jump back.
pub const CONN_DROP: u8 = 2;

// Points of interest.
pub const POI_SPAWN: u8 = 0;
pub const POI_CONTROL_POINT: u8 = 1;
pub const POI_CAPTURE_AREA: u8 = 2;
pub const POI_FLAG: u8 = 3;
pub const POI_CAPTURE_ZONE: u8 = 4;
pub const POI_PATH_TRACK: u8 = 5;
pub const POI_HEALTH: u8 = 6;
pub const POI_AMMO: u8 = 7;
pub const POI_RESUPPLY: u8 = 8;
/// CS:GO: the centre of a bomb site.
pub const POI_BOMB_TARGET: u8 = 9;
/// CS:GO: the centre of a buy zone.
pub const POI_BUY_ZONE: u8 = 10;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NavPoi {
    pub kind: u8,
    /// TEAM_*, 0 for any.
    pub team: i32,
    /// Its targetname. Of a spawn its control point, of a capture area its `area_cap_point`.
    pub name: String,
    /// Of a control point its index, of a pickup its size from 1 to 3, else -1.
    pub index: i32,
    pub pos: Vec3,
    /// The nearest area.
    pub area: Option<usize>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlockerKind {
    #[default]
    Door,
    /// A func_brush that is switched.
    Brush,
}

/// A door or brush that may block areas while the game runs (CTFNavMesh::ComputeBlockedAreas).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NavBlocker {
    /// Brush model.
    pub model: usize,
    pub kind: BlockerKind,
    /// A trigger_multiple overlaps the door: it opens for who comes near.
    pub trigger_controlled: bool,
    /// The team that trigger's filter lets through, 0 for anyone.
    pub owner_team: i32,
}

/// What a mesh is made of: what the generator gives and `nav.bin` holds.
#[derive(Clone, Debug, Default)]
pub struct NavMeshData {
    /// In units, whole.
    pub cell_size: f64,
    /// Grid cells of each area, both ends in it.
    pub gx0: Vec<i16>,
    pub gy0: Vec<i16>,
    pub gx1: Vec<i16>,
    pub gy1: Vec<i16>,
    pub cz: Vec<f32>,
    pub dzdx: Vec<f32>,
    pub dzdy: Vec<f32>,
    pub attrs: Vec<u32>,
    /// Into `blockers`, or -1.
    pub blocker: Vec<i16>,
    pub sector: Vec<u16>,
    /// Connections of area `a` are those from `conn_start[a]` to before `conn_start[a + 1]`.
    pub conn_start: Vec<u32>,
    pub conn_to: Vec<u32>,
    pub conn_type: Vec<u8>,
    /// Five a connection: the ends of the portal (ax, ay, bx, by) and the floor there.
    pub portal: Vec<f32>,
    pub sector_count: usize,
    /// A row of bits for each sector.
    pub vis: Vec<u8>,
    pub pois: Vec<NavPoi>,
    pub blockers: Vec<NavBlocker>,
}

/// Cell of the lookup, in units.
const LOOKUP_CELL: f64 = 128.0;

#[derive(Clone, Debug, Default)]
pub struct NavMesh {
    pub data: NavMeshData,
    /// Extents and centre of each area, in units.
    pub min_x: Vec<f32>,
    pub min_y: Vec<f32>,
    pub max_x: Vec<f32>,
    pub max_y: Vec<f32>,
    pub cx: Vec<f32>,
    pub cy: Vec<f32>,
    look_x0: i64,
    look_y0: i64,
    look_w: i64,
    look_h: i64,
    /// As `conn_start`, of `look_areas` by cell.
    look_start: Vec<u32>,
    look_areas: Vec<u32>,
    row_bytes: usize,
}

fn cell(v: f64) -> i64 {
    (v / LOOKUP_CELL).floor() as i64
}

impl NavMesh {
    pub fn new(data: NavMeshData) -> Self {
        let n = data.cz.len();
        let h = data.cell_size * 0.5;
        let edge = |g: &[i16], by: f64| g.iter().map(|&g| (f64::from(g) * data.cell_size + by) as f32).collect();
        let min_x: Vec<f32> = edge(&data.gx0, -h);
        let min_y: Vec<f32> = edge(&data.gy0, -h);
        let max_x: Vec<f32> = edge(&data.gx1, h);
        let max_y: Vec<f32> = edge(&data.gy1, h);
        let middle = |a: &[f32], b: &[f32]| -> Vec<f32> {
            a.iter().zip(b).map(|(&a, &b)| ((f64::from(a) + f64::from(b)) * 0.5) as f32).collect()
        };
        let (cx, cy) = (middle(&min_x, &max_x), middle(&min_y, &max_y));
        let least = |all: &[f32]| if n == 0 { 0.0 } else { all.iter().copied().fold(f32::INFINITY, f32::min) };
        let most = |all: &[f32]| if n == 0 { 0.0 } else { all.iter().copied().fold(f32::NEG_INFINITY, f32::max) };
        let look_x0 = cell(least(&min_x).into());
        let look_y0 = cell(least(&min_y).into());
        let look_w = cell(most(&max_x).into()) - look_x0 + 1;
        let look_h = cell(most(&max_y).into()) - look_y0 + 1;
        let row_bytes = data.sector_count.div_ceil(8);
        let mut mesh = Self {
            data,
            min_x,
            min_y,
            max_x,
            max_y,
            cx,
            cy,
            look_x0,
            look_y0,
            look_w,
            look_h,
            look_start: Vec::new(),
            look_areas: Vec::new(),
            row_bytes,
        };
        let cells = (look_w * look_h) as usize;
        let mut start = vec![0_u32; cells + 1];
        for a in 0..n {
            mesh.each_cell(a, |c| start[c + 1] += 1);
        }
        for c in 0..cells {
            start[c + 1] += start[c];
        }
        let mut fill = start.clone();
        let mut areas = vec![0; start[cells] as usize];
        for a in 0..n {
            mesh.each_cell(a, |c| {
                areas[fill[c] as usize] = a as u32;
                fill[c] += 1;
            });
        }
        (mesh.look_start, mesh.look_areas) = (start, areas);
        mesh
    }

    fn each_cell(&self, a: usize, mut visit: impl FnMut(usize)) {
        let last = |v: f32| cell(f64::from(v) - 0.01);
        let (x0, x1) = (cell(self.min_x[a].into()) - self.look_x0, last(self.max_x[a]) - self.look_x0);
        let (y0, y1) = (cell(self.min_y[a].into()) - self.look_y0, last(self.max_y[a]) - self.look_y0);
        for y in y0..=y1 {
            for x in x0..=x1 {
                visit((y * self.look_w + x) as usize);
            }
        }
    }

    fn in_cell(&self, x: i64, y: i64) -> &[u32] {
        if x < 0 || y < 0 || x >= self.look_w || y >= self.look_h {
            return &[];
        }
        let c = (y * self.look_w + x) as usize;
        &self.look_areas[self.look_start[c] as usize..self.look_start[c + 1] as usize]
    }

    /// How many areas it has.
    pub fn len(&self) -> usize {
        self.cx.len()
    }
    pub fn is_empty(&self) -> bool {
        self.cx.is_empty()
    }
    pub fn attrs(&self, a: usize) -> u32 {
        self.data.attrs[a]
    }
    pub fn connections(&self, a: usize) -> std::ops::Range<usize> {
        self.data.conn_start[a] as usize..self.data.conn_start[a + 1] as usize
    }
    /// The ends of a connection's portal and the floor there: ax, ay, bx, by, z.
    pub fn portal(&self, c: usize) -> [f64; 5] {
        std::array::from_fn(|k| self.data.portal[c * 5 + k].into())
    }

    /// The floor of an area at a place, its plane going on past the edges.
    pub fn z_at(&self, a: usize, x: f64, y: f64) -> f64 {
        let d = &self.data;
        f64::from(d.cz[a])
            + f64::from(d.dzdx[a]) * (x - f64::from(self.cx[a]))
            + f64::from(d.dzdy[a]) * (y - f64::from(self.cy[a]))
    }
    /// The middle of an area, on its floor.
    pub fn center(&self, a: usize) -> Vec3 {
        Vec3::new(self.cx[a].into(), self.cy[a].into(), self.data.cz[a].into())
    }
    pub fn contains_2d(&self, a: usize, x: f64, y: f64, tolerance: f64) -> bool {
        x >= f64::from(self.min_x[a]) - tolerance
            && x <= f64::from(self.max_x[a]) + tolerance
            && y >= f64::from(self.min_y[a]) - tolerance
            && y <= f64::from(self.max_y[a]) + tolerance
    }

    /// The area under someone's feet.
    pub fn area_at(&self, p: Vec3) -> Option<usize> {
        self.area_within(p, 120.0, 30.0)
    }
    /// The highest floor under a point that is at most `above` below it, and `below` over it (CNavMesh::GetNavArea).
    pub fn area_within(&self, p: Vec3, above: f64, below: f64) -> Option<usize> {
        let mut best = None;
        let mut best_z = f64::NEG_INFINITY;
        for &a in self.in_cell(cell(p.x) - self.look_x0, cell(p.y) - self.look_y0) {
            let a = a as usize;
            if !self.contains_2d(a, p.x, p.y, 0.0) {
                continue;
            }
            let z = self.z_at(a, p.x, p.y);
            if z > p.z + below || z < p.z - above {
                continue;
            }
            if z > best_z {
                (best, best_z) = (Some(a), z);
            }
        }
        best
    }

    /// The area under a point, or the nearest within `radius` (CNavMesh::GetNearestNavArea, without its line of sight).
    pub fn nearest_area(&self, p: Vec3, radius: f64) -> Option<usize> {
        let hit = self.area_at(p);
        if hit.is_some() {
            return hit;
        }
        let r = (radius / LOOKUP_CELL).ceil() as i64;
        let (x0, y0) = (cell(p.x) - self.look_x0, cell(p.y) - self.look_y0);
        let mut best = None;
        let mut best_d = radius * radius;
        let into = |v: f64, lo: f32, hi: f32| {
            if v < f64::from(lo) {
                lo.into()
            } else if v > f64::from(hi) {
                hi.into()
            } else {
                v
            }
        };
        for y in (y0 - r).max(0)..=(y0 + r).min(self.look_h - 1) {
            for x in (x0 - r).max(0)..=(x0 + r).min(self.look_w - 1) {
                for &a in self.in_cell(x, y) {
                    let a = a as usize;
                    let px = into(p.x, self.min_x[a], self.max_x[a]);
                    let py = into(p.y, self.min_y[a], self.max_y[a]);
                    let pz = self.z_at(a, px, py);
                    let (dx, dy) = (px - p.x, py - p.y);
                    // A floor over the point is twice as far: the ground under us is meant.
                    let dz = if pz > p.z { (pz - p.z) * 2.0 } else { p.z - pz };
                    let d = dx * dx + dy * dy + dz * dz;
                    if d < best_d {
                        (best, best_d) = (Some(a), d);
                    }
                }
            }
        }
        best
    }

    /// Every area that overlaps the box from above, with the middle of its floor inside it.
    pub fn areas_in_box(&self, mins: Vec3, maxs: Vec3) -> Vec<usize> {
        let x0 = (cell(mins.x) - self.look_x0).max(0);
        let x1 = (cell(maxs.x) - self.look_x0).min(self.look_w - 1);
        let y0 = (cell(mins.y) - self.look_y0).max(0);
        let y1 = (cell(maxs.y) - self.look_y0).min(self.look_h - 1);
        let mut out = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                for &a in self.in_cell(x, y) {
                    let a = a as usize;
                    let (lo_x, lo_y) = (f64::from(self.min_x[a]), f64::from(self.min_y[a]));
                    if f64::from(self.max_x[a]) < mins.x
                        || lo_x > maxs.x
                        || f64::from(self.max_y[a]) < mins.y
                        || lo_y > maxs.y
                    {
                        continue;
                    }
                    // One that is in several cells is counted in the first.
                    if (cell(lo_x) - self.look_x0).max(x0) != x || (cell(lo_y) - self.look_y0).max(y0) != y {
                        continue;
                    }
                    let z = f64::from(self.data.cz[a]);
                    if z >= mins.z && z <= maxs.z {
                        out.push(a);
                    }
                }
            }
        }
        out
    }

    /// Whether somebody in `a` may see somebody in `b`.
    pub fn is_potentially_visible(&self, a: usize, b: usize) -> bool {
        self.sectors_visible(self.data.sector[a].into(), self.data.sector[b].into())
    }
    pub fn sectors_visible(&self, a: usize, b: usize) -> bool {
        a == b || self.data.vis.get(a * self.row_bytes + (b >> 3)).is_some_and(|bits| bits & (1 << (b & 7)) != 0)
    }

    /// In square units.
    pub fn area_size(&self, a: usize) -> f64 {
        (f64::from(self.max_x[a]) - f64::from(self.min_x[a])) * (f64::from(self.max_y[a]) - f64::from(self.min_y[a]))
    }
    pub fn connection_between(&self, a: usize, b: usize) -> Option<usize> {
        self.connections(a).find(|&c| self.data.conn_to[c] as usize == b)
    }
}
