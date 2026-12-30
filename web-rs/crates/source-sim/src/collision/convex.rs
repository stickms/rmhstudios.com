//! Convex point sets to plane sets for brush-style tracing (world/convex.ts): an incremental 3D hull, then outward
//! planes with coplanar faces merged and the bevel planes a box sweep needs (utils/vbsp's AddBrushBevels).

use source_formats::math::{Vec3, js};
use std::collections::HashSet;

/// Hull vertices (a subset of the input) and its outward triangles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConvexHull {
    /// xyz per vertex.
    pub points: Vec<f64>,
    /// Indices into the vertices, counter-clockwise seen from outside.
    pub triangles: Vec<usize>,
}

/// `[nx, ny, nz, d]` per plane: inside is `n·p − d ≤ 0`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlaneSet {
    pub planes: Vec<[f64; 4]>,
    pub bevel: Vec<bool>,
}

const EPS_MERGE_POINT: f64 = 1e-3;

struct Faces<'a> {
    pts: &'a [[f64; 3]],
    v: Vec<[usize; 3]>,
    /// nx, ny, nz, d.
    plane: Vec<[f64; 4]>,
    alive: Vec<bool>,
}

impl Faces<'_> {
    fn add(&mut self, a: usize, b: usize, c: usize) {
        let p = self.pts;
        let ux = p[b][0] - p[a][0];
        let uy = p[b][1] - p[a][1];
        let uz = p[b][2] - p[a][2];
        let vx = p[c][0] - p[a][0];
        let vy = p[c][1] - p[a][1];
        let vz = p[c][2] - p[a][2];
        let mut nx = uy * vz - uz * vy;
        let mut ny = uz * vx - ux * vz;
        let mut nz = ux * vy - uy * vx;
        let mut l = js::hypot(&[nx, ny, nz]);
        if l == 0.0 || l.is_nan() {
            l = 1.0;
        }
        nx /= l;
        ny /= l;
        nz /= l;
        self.v.push([a, b, c]);
        self.plane.push([nx, ny, nz, nx * p[a][0] + ny * p[a][1] + nz * p[a][2]]);
        self.alive.push(true);
    }

    fn above(&self, f: usize, x: f64, y: f64, z: f64) -> f64 {
        let n = self.plane[f];
        n[0] * x + n[1] * y + n[2] * z - n[3]
    }
}

/// The incremental convex hull of xyz triples. `None` for degenerate (flat, linear or empty) input.
pub fn convex_hull(input: &[f64]) -> Option<ConvexHull> {
    // Dedupe points.
    let mut pts: Vec<[f64; 3]> = Vec::new();
    for p in input.as_chunks::<3>().0 {
        let dup = pts.iter().any(|q| (0..3).all(|k| (q[k] - p[k]).abs() < EPS_MERGE_POINT));
        if !dup {
            pts.push([p[0], p[1], p[2]]);
        }
    }
    let n = pts.len();
    if n < 4 {
        return None;
    }

    // Scale-relative epsilon.
    let mut extent = 0.0;
    for p in &pts {
        for c in p {
            extent = js::max(extent, c.abs());
        }
    }
    let eps = js::max(1e-9, extent * 1e-7) * 10.0;

    // Seed tetrahedron: the farthest pair along the axis with the widest spread, and so on.
    let mut i0 = 0;
    let mut i1 = 0;
    let mut best_spread = -1.0;
    for k in 0..3 {
        let mut lo = 0;
        let mut hi = 0;
        for i in 1..n {
            if pts[i][k] < pts[lo][k] {
                lo = i;
            }
            if pts[i][k] > pts[hi][k] {
                hi = i;
            }
        }
        let spread = pts[hi][k] - pts[lo][k];
        if spread > best_spread {
            best_spread = spread;
            i0 = lo;
            i1 = hi;
        }
    }
    if best_spread <= eps {
        return None;
    }
    // Farthest from the line i0–i1.
    let lx = pts[i1][0] - pts[i0][0];
    let ly = pts[i1][1] - pts[i0][1];
    let lz = pts[i1][2] - pts[i0][2];
    let mut i2 = None;
    let mut best = eps * eps;
    for i in 0..n {
        let vx = pts[i][0] - pts[i0][0];
        let vy = pts[i][1] - pts[i0][1];
        let vz = pts[i][2] - pts[i0][2];
        let cx = vy * lz - vz * ly;
        let cy = vz * lx - vx * lz;
        let cz = vx * ly - vy * lx;
        let d = cx * cx + cy * cy + cz * cz;
        if d > best {
            best = d;
            i2 = Some(i);
        }
    }
    let i2 = i2?;
    // Farthest from the plane i0 i1 i2.
    let ax = pts[i2][0] - pts[i0][0];
    let ay = pts[i2][1] - pts[i0][1];
    let az = pts[i2][2] - pts[i0][2];
    let mut pnx = ly * az - lz * ay;
    let mut pny = lz * ax - lx * az;
    let mut pnz = lx * ay - ly * ax;
    let pl = js::hypot(&[pnx, pny, pnz]);
    pnx /= pl;
    pny /= pl;
    pnz /= pl;
    let mut i3 = None;
    best = eps;
    for i in 0..n {
        let d =
            ((pts[i][0] - pts[i0][0]) * pnx + (pts[i][1] - pts[i0][1]) * pny + (pts[i][2] - pts[i0][2]) * pnz).abs();
        if d > best {
            best = d;
            i3 = Some(i);
        }
    }
    let i3 = i3?;

    let mut faces = Faces { pts: &pts, v: Vec::new(), plane: Vec::new(), alive: Vec::new() };
    // Orient the seed so faces point away from its centroid.
    let c: [f64; 3] = std::array::from_fn(|k| (pts[i0][k] + pts[i1][k] + pts[i2][k] + pts[i3][k]) / 4.0);
    for [a, b, d] in [[i0, i1, i2], [i0, i3, i1], [i1, i3, i2], [i2, i3, i0]] {
        faces.add(a, b, d);
        let f = faces.v.len() - 1;
        if faces.above(f, c[0], c[1], c[2]) > 0.0 {
            // Flip.
            faces.v.pop();
            faces.plane.pop();
            faces.alive.pop();
            faces.add(a, d, b);
        }
    }

    let mut used = vec![false; n];
    for i in [i0, i1, i2, i3] {
        used[i] = true;
    }
    let mut visible = Vec::new();
    // A JavaScript Map's keys: in the order first set.
    let mut edges: Vec<(usize, usize)> = Vec::new();
    let mut edge_set = HashSet::new();
    for p in 0..n {
        if used[p] {
            continue;
        }
        let [px, py, pz] = pts[p];
        visible.clear();
        for f in 0..faces.v.len() {
            if faces.alive[f] && faces.above(f, px, py, pz) > eps {
                visible.push(f);
            }
        }
        if visible.is_empty() {
            continue;
        }
        used[p] = true;
        // Horizon: directed edges of visible faces whose reverse is not in a visible face.
        edges.clear();
        edge_set.clear();
        for &f in &visible {
            let [a, b, c] = faces.v[f];
            for e in [(a, b), (b, c), (c, a)] {
                if edge_set.insert(e) {
                    edges.push(e);
                }
            }
        }
        for &f in &visible {
            faces.alive[f] = false;
        }
        for &(a, b) in &edges {
            if !edge_set.contains(&(b, a)) {
                faces.add(a, b, p);
            }
        }
    }

    // Compact.
    let mut index: Vec<Option<usize>> = vec![None; n];
    let mut out = ConvexHull::default();
    for f in 0..faces.v.len() {
        if !faces.alive[f] {
            continue;
        }
        for v in faces.v[f] {
            let i = *index[v].get_or_insert_with(|| {
                out.points.extend_from_slice(&pts[v]);
                out.points.len() / 3 - 1
            });
            out.triangles.push(i);
        }
    }
    if out.triangles.len() < 12 {
        return None;
    }
    Some(out)
}

const NORMAL_EPS: f64 = 1e-4;
const DIST_EPS: f64 = 0.01;

impl PlaneSet {
    fn has(&self, n: [f64; 3], d: f64) -> bool {
        self.planes.iter().any(|p| {
            (p[0] - n[0]).abs() < NORMAL_EPS
                && (p[1] - n[1]).abs() < NORMAL_EPS
                && (p[2] - n[2]).abs() < NORMAL_EPS
                && (p[3] - d).abs() < DIST_EPS
        })
    }

    fn add(&mut self, n: [f64; 3], d: f64, bevel: bool) {
        if !self.has(n, d) {
            self.planes.push([n[0], n[1], n[2], d]);
            self.bevel.push(bevel);
        }
    }
}

/// Hull to outward planes (coplanar faces merged) and bevels. Every plane is pushed out so that all hull points lie on
/// it or behind it.
pub fn hull_planes(hull: &ConvexHull) -> PlaneSet {
    let pts = &hull.points;
    let np = pts.len() / 3;
    let mut out = PlaneSet::default();
    let max_out = |nx: f64, ny: f64, nz: f64| {
        let mut m = f64::NEG_INFINITY;
        for p in pts.as_chunks::<3>().0 {
            let v = nx * p[0] + ny * p[1] + nz * p[2];
            if v > m {
                m = v;
            }
        }
        m
    };
    let tris = &hull.triangles;
    for t in tris.as_chunks::<3>().0 {
        let a = t[0] * 3;
        let b = t[1] * 3;
        let c = t[2] * 3;
        let ux = pts[b] - pts[a];
        let uy = pts[b + 1] - pts[a + 1];
        let uz = pts[b + 2] - pts[a + 2];
        let vx = pts[c] - pts[a];
        let vy = pts[c + 1] - pts[a + 1];
        let vz = pts[c + 2] - pts[a + 2];
        let mut nx = uy * vz - uz * vy;
        let mut ny = uz * vx - ux * vz;
        let mut nz = ux * vy - uy * vx;
        let l = js::hypot(&[nx, ny, nz]);
        if l < 1e-9 {
            continue;
        }
        nx /= l;
        ny /= l;
        nz /= l;
        // Snap near-axial normals (keeps axial bevel detection exact).
        if nx.abs() > 1.0 - 1e-6 {
            (nx, ny, nz) = (js::sign(nx), 0.0, 0.0);
        } else if ny.abs() > 1.0 - 1e-6 {
            (nx, ny, nz) = (0.0, js::sign(ny), 0.0);
        } else if nz.abs() > 1.0 - 1e-6 {
            (nx, ny, nz) = (0.0, 0.0, js::sign(nz));
        }
        out.add([nx, ny, nz], max_out(nx, ny, nz), false);
    }
    // Axial bevels.
    for k in 0..3 {
        for s in [-1.0, 1.0] {
            let mut n = [0.0; 3];
            n[k] = s;
            out.add(n, max_out(n[0], n[1], n[2]), true);
        }
    }
    // Edge bevels: planes containing a hull edge and an axis, with the hull behind.
    let mut seen = HashSet::new();
    for t in tris.as_chunks::<3>().0 {
        for e in 0..3 {
            let ia = t[e];
            let ib = t[(e + 1) % 3];
            if !seen.insert(ia.min(ib) * np + ia.max(ib)) {
                continue;
            }
            let mut ex = pts[ib * 3] - pts[ia * 3];
            let mut ey = pts[ib * 3 + 1] - pts[ia * 3 + 1];
            let mut ez = pts[ib * 3 + 2] - pts[ia * 3 + 2];
            let el = js::hypot(&[ex, ey, ez]);
            if el < 0.5 {
                continue;
            }
            ex /= el;
            ey /= el;
            ez /= el;
            for [mut nx, mut ny, mut nz] in [[0.0, ez, -ey], [-ez, 0.0, ex], [ey, -ex, 0.0]] {
                let nl = js::hypot(&[nx, ny, nz]);
                if nl < 0.5 {
                    continue; // edge nearly parallel to the axis
                }
                nx /= nl;
                ny /= nl;
                nz /= nl;
                for s in [1.0, -1.0] {
                    let sx = nx * s;
                    let sy = ny * s;
                    let sz = nz * s;
                    let d = sx * pts[ia * 3] + sy * pts[ia * 3 + 1] + sz * pts[ia * 3 + 2];
                    if max_out(sx, sy, sz) > d + 0.01 {
                        continue; // not a supporting plane
                    }
                    out.add([sx, sy, sz], d, true);
                }
            }
        }
    }
    out
}

/// The corners of an axis-aligned box, as xyz triples.
pub fn box_points(mins: Vec3, maxs: Vec3) -> Vec<f64> {
    let mut out = Vec::with_capacity(24);
    for i in 0..8 {
        out.push(if i & 1 != 0 { maxs.x } else { mins.x });
        out.push(if i & 2 != 0 { maxs.y } else { mins.y });
        out.push(if i & 4 != 0 { maxs.z } else { mins.z });
    }
    out
}
