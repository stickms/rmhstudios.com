//! The displacement half of the map's trace: triangles over a BVH, one-sided as the SDK's CDispCollTree is.

use super::{AabbBvh, DIST_EPSILON, SurfKind, Trace};
use super::{CONTENTS_SOLID, DISP_SURF_NOHULL_COLL, DISP_SURF_NORAY_COLL, DisplacementSurface, WORLD_ENTITY};
use source_formats::math::js;

/// DISPCOLL_DIST_EPSILON
const DISPCOLL_DIST_EPSILON: f64 = 0.03125;
const DISPCOLL_INVALID_FRAC: f64 = -99999.9;
const BARY_EPS: f64 = 1e-5;

#[derive(Clone, Copy, Default)]
struct Surface {
    flags: i32,
    contents: i32,
    tex_info: i32,
}

struct Tri {
    v: [[f64; 3]; 3],
    /// nx, ny, nz, d.
    plane: [f64; 4],
    owner: usize,
}

/// CDispCollHelper: the span of the sweep inside the planes so far, and the plane it entered by.
struct Helper {
    start: f64,
    end: f64,
    normal: [f64; 3],
    dist: f64,
}

impl Helper {
    /// ResolveRayPlaneIntersect. False when the sweep is wholly in front.
    fn resolve(&mut self, start: f64, end: f64, normal: [f64; 3], dist: f64) -> bool {
        if start > 0.0 && end > 0.0 {
            return false;
        }
        if start < 0.0 && end < 0.0 {
            return true;
        }
        let denom = start - end;
        let zero = denom == 0.0;
        if start >= 0.0 && end <= 0.0 {
            let t = if !zero { (start - DISPCOLL_DIST_EPSILON) / denom } else { 0.0 };
            if t > self.start {
                self.start = t;
                self.normal = normal;
                self.dist = dist;
            }
        } else {
            let t = if !zero { (start + DISPCOLL_DIST_EPSILON) / denom } else { 0.0 };
            if t < self.end {
                self.end = t;
            }
        }
        true
    }

    /// EdgeCrossAxis for one edge (from `v`, with `o` the point off it) and axis. False if separated.
    fn edge_cross_axis(&mut self, t: &Trace, axis: usize, edge: [f64; 3], v: [f64; 3], o: [f64; 3]) -> bool {
        // Plane normal = edge × axis, in the two components that are not the axis: `i` = (axis + 1) % 3 and
        // `j` = (axis + 2) % 3.
        let i = (axis + 1) % 3;
        let j = (axis + 2) % 3;
        let mut a = edge[j];
        let mut b = -edge[i];
        let l = js::hypot(&[a, b]);
        if l == 0.0 {
            return true;
        }
        a /= l;
        b /= l;
        if a == 0.0 || b == 0.0 {
            return true; // DISPCOLL_NORMAL_UNDEF: covered by the axial planes
        }
        let mut dist = a * v[i] + b * v[j];
        let off_dist = a * o[i] + b * o[j];
        // Negated as the TypeScript has it, which a NaN passes.
        #[allow(clippy::neg_cmp_op_on_partial_ord)]
        if !((off_dist - dist).abs() < DISPCOLL_DIST_EPSILON) && off_dist > dist {
            // The triangle must be behind the plane.
            a = -a;
            b = -b;
            dist = -dist;
        }
        let (s1, s2) = (t.s[i], t.s[j]);
        let (d1, d2) = (t.e[i] - t.s[i], t.e[j] - t.s[j]);
        let ext1 = if a < 0.0 { t.ext[i] } else { -t.ext[i] };
        let ext2 = if b < 0.0 { t.ext[j] } else { -t.ext[j] };
        let expand = dist - (a * ext1 + b * ext2);
        let start = a * s1 + b * s2 - expand;
        let end = a * (s1 + d1) + b * (s2 + d2) - expand;
        // The world normal of the impact plane.
        let mut n = [0.0; 3];
        n[i] = a;
        n[j] = b;
        self.resolve(start, end, n, dist)
    }
}

pub(super) struct Displacements {
    pub(super) surfaces: Vec<Option<DisplacementSurface>>,
    info: Vec<Surface>,
    tris: Vec<Tri>,
    bvh: AabbBvh,
}

impl Displacements {
    pub(super) fn new(surfaces: Vec<Option<DisplacementSurface>>) -> Self {
        let mut info = vec![Surface::default(); surfaces.len()];
        let mut tris = Vec::new();
        let mut mins = Vec::new();
        let mut maxs = Vec::new();
        for (di, d) in surfaces.iter().enumerate() {
            let Some(d) = d else { continue };
            let contents = d.contents;
            info[di] = Surface {
                flags: d.flags,
                contents: if contents != 0 { contents } else { CONTENTS_SOLID as i32 },
                tex_info: d.tex_info,
            };
            for index in d.indices.as_chunks::<3>().0 {
                let v: [[f64; 3]; 3] = std::array::from_fn(|c| {
                    let i = index[c] as usize * 3;
                    std::array::from_fn(|k| d.positions[i + k] as f64)
                });
                tris.push(Tri { v, plane: tri_plane(&v), owner: di });
                mins.push(std::array::from_fn(|k| js::min(js::min(v[0][k], v[1][k]), v[2][k])));
                maxs.push(std::array::from_fn(|k| js::max(js::max(v[0][k], v[1][k]), v[2][k])));
            }
        }
        let bvh = AabbBvh::new(&mins, &maxs, 4);
        Displacements { surfaces, info, tris, bvh }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    pub(super) fn tex_info(&self, surface: usize) -> i32 {
        self.info[surface].tex_info
    }

    /// The displacements' part of a trace from `ws` to `we` in the world.
    pub(super) fn trace(&self, t: &mut Trace, ws: [f64; 3], we: [f64; 3], ext: [f64; 3]) {
        let d = [we[0] - ws[0], we[1] - ws[1], we[2] - ws[2]];
        let grown = ext.map(|h| h + DISPCOLL_DIST_EPSILON);
        if d == [0.0; 3] {
            if !t.is_point {
                self.bvh.query(ws, [0.0; 3], grown, |i| self.test(t, i));
            }
        } else {
            let f0 = t.fraction;
            self.bvh.query(ws, d, grown, |i| {
                self.sweep(t, i);
                false
            });
            if t.fraction < f0 {
                t.entity = WORLD_ENTITY;
            }
        }
        if t.all_solid {
            t.entity = WORLD_ENTITY;
        }
    }

    /// A ray against a triangle (IntersectRayWithTriangle, one-sided, the vertices passed as 0, 2, 1). The hit is
    /// pulled back DIST_EPSILON along the normal as a brush hit is.
    fn ray(&self, t: &mut Trace, tri: &Tri) {
        let surface = self.info[tri.owner];
        if surface.contents as u32 & t.mask == 0 {
            return;
        }
        if surface.flags & DISP_SURF_NORAY_COLL != 0 {
            return;
        }
        let [nx, ny, nz, nd] = tri.plane;
        let dx = t.e[0] - t.s[0];
        let dy = t.e[1] - t.s[1];
        let dz = t.e[2] - t.s[2];
        let n_dot_d = nx * dx + ny * dy + nz * dz;
        if n_dot_d >= 0.0 {
            return; // back face
        }
        let [v1, v3, v2] = tri.v;
        let e1x = v2[0] - v1[0];
        let e1y = v2[1] - v1[1];
        let e1z = v2[2] - v1[2];
        let e2x = v3[0] - v1[0];
        let e2y = v3[1] - v1[1];
        let e2z = v3[2] - v1[2];
        // dirCrossEdge2 = D × E2
        let px = dy * e2z - dz * e2y;
        let py = dz * e2x - dx * e2z;
        let pz = dx * e2y - dy * e2x;
        let mut denom = px * e1x + py * e1y + pz * e1z;
        if denom.abs() < 1e-6 {
            return;
        }
        denom = 1.0 / denom;
        let ox = t.s[0] - v1[0];
        let oy = t.s[1] - v1[1];
        let oz = t.s[2] - v1[2];
        let u = (px * ox + py * oy + pz * oz) * denom;
        // A hair of slack on the barycentric bounds, so that a ray through a shared vertex or edge cannot slip between
        // neighbouring triangles on rounding.
        if u < -BARY_EPS || u > 1.0 + BARY_EPS {
            return;
        }
        // orgCrossEdge1 = O × E1
        let qx = oy * e1z - oz * e1y;
        let qy = oz * e1x - ox * e1z;
        let qz = ox * e1y - oy * e1x;
        let v = (qx * dx + qy * dy + qz * dz) * denom;
        if v < -BARY_EPS || u + v > 1.0 + BARY_EPS {
            return;
        }
        let frac = (qx * e2x + qy * e2y + qz * e2z) * denom;
        if frac < 0.0 || frac > 1.0 {
            return;
        }
        let mut f = frac + DIST_EPSILON / n_dot_d; // n_dot_d < 0: pull back 1/32 along the normal
        if f < 0.0 {
            f = 0.0;
        }
        if f < t.fraction {
            t.fraction = f;
            t.normal = [nx, ny, nz];
            t.dist = nd;
            t.contents = surface.contents;
            t.kind = SurfKind::Disp;
            t.index = tri.owner;
        }
    }

    /// SweepAABBTriIntersect.
    fn sweep(&self, t: &mut Trace, index: usize) {
        let tri = &self.tris[index];
        let surface = self.info[tri.owner];
        if surface.contents as u32 & t.mask == 0 {
            return;
        }
        if t.is_point {
            self.ray(t, tri);
            return;
        }
        if surface.flags & DISP_SURF_NOHULL_COLL != 0 {
            return;
        }
        let [nx, ny, nz, nd] = tri.plane;
        let delta = [t.e[0] - t.s[0], t.e[1] - t.s[1], t.e[2] - t.s[2]];
        // Objects must be moving toward one another (one-sided).
        if nx * delta[0] + ny * delta[1] + nz * delta[2] > DISPCOLL_DIST_EPSILON {
            return;
        }
        let mut h = Helper { start: DISPCOLL_INVALID_FRAC, end: 1.0, normal: [0.0; 3], dist: 0.0 };
        let [a, b, c] = tri.v;

        // Axis planes (z, y, x).
        for axis in (0..3).rev() {
            let s = t.s[axis];
            let d = delta[axis];
            let ext = t.ext[axis];
            let (va, vb, vc) = (a[axis], b[axis], c[axis]);
            let mn = if va < vb {
                if va < vc { va } else { vc }
            } else if vb < vc {
                vb
            } else {
                vc
            };
            let mx = if va > vb {
                if va > vc { va } else { vc }
            } else if vb > vc {
                vb
            } else {
                vc
            };
            let mut normal = [0.0; 3];
            normal[axis] = -1.0;
            let st = mn - ext - s;
            if !h.resolve(st, st - d, normal, mn) {
                return;
            }
            normal[axis] = 1.0;
            let st = s - (mx + ext);
            if !h.resolve(st, st + d, normal, mx) {
                return;
            }
        }

        // Edge × axis planes: edges (v1−v0, on v0, off v2), (v2−v1, on v1, off v0), (v0−v2, on v2, off v1).
        let sub = |p: [f64; 3], q: [f64; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
        for axis in 0..3 {
            if !h.edge_cross_axis(t, axis, sub(b, a), a, c)
                || !h.edge_cross_axis(t, axis, sub(c, b), b, a)
                || !h.edge_cross_axis(t, axis, sub(a, c), c, b)
            {
                return;
            }
        }

        // The face plane (FacePlane with CalcClosestExtents).
        let cex = if nx < 0.0 { t.ext[0] } else { -t.ext[0] };
        let cey = if ny < 0.0 { t.ext[1] } else { -t.ext[1] };
        let cez = if nz < 0.0 { t.ext[2] } else { -t.ext[2] };
        let expand = nd - (nx * cex + ny * cey + nz * cez);
        let fs = nx * t.s[0] + ny * t.s[1] + nz * t.s[2] - expand;
        let fe = nx * t.e[0] + ny * t.e[1] + nz * t.e[2] - expand;
        if !h.resolve(fs, fe, [nx, ny, nz], nd) {
            return;
        }

        if (h.start < h.end || (h.start - h.end).abs() < 0.001)
            && h.start != DISPCOLL_INVALID_FRAC
            && h.start < t.fraction
        {
            t.fraction = if h.start < 0.0 { 0.0 } else { h.start };
            t.normal = h.normal;
            t.dist = h.dist;
            t.contents = surface.contents;
            t.kind = SurfKind::Disp;
            t.index = tri.owner;
        }
    }

    /// The box standing against a triangle (IsBoxIntersectingTriangle, a separating-axis test). True stops the query.
    fn test(&self, t: &mut Trace, index: usize) -> bool {
        let tri = &self.tris[index];
        let surface = self.info[tri.owner];
        if surface.contents as u32 & t.mask == 0 {
            return false;
        }
        if surface.flags & DISP_SURF_NOHULL_COLL != 0 {
            return false;
        }
        let [hx, hy, hz] = t.ext;
        // The triangle relative to the box's centre.
        let [v0, v1, v2] = tri.v.map(|v| [v[0] - t.s[0], v[1] - t.s[1], v[2] - t.s[2]]);
        // The box's axes.
        for (k, h) in [hx, hy, hz].into_iter().enumerate() {
            if js::max(js::max(v0[k], v1[k]), v2[k]) < -h || js::min(js::min(v0[k], v1[k]), v2[k]) > h {
                return false;
            }
        }
        // The triangle's normal.
        let [nx, ny, nz, _] = tri.plane;
        let dn = nx * v0[0] + ny * v0[1] + nz * v0[2];
        let rn = hx * nx.abs() + hy * ny.abs() + hz * nz.abs();
        if dn.abs() > rn {
            return false;
        }
        // Edge × box axis.
        let sub = |p: [f64; 3], q: [f64; 3]| [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
        for [fx, fy, fz] in [sub(v1, v0), sub(v2, v1), sub(v0, v2)] {
            // a = axis × f
            for [ax, ay, az] in [[0.0, -fz, fy], [fz, 0.0, -fx], [-fy, fx, 0.0]] {
                let p0 = ax * v0[0] + ay * v0[1] + az * v0[2];
                let p1 = ax * v1[0] + ay * v1[1] + az * v1[2];
                let p2 = ax * v2[0] + ay * v2[1] + az * v2[2];
                let r = hx * ax.abs() + hy * ay.abs() + hz * az.abs();
                if js::min(js::min(p0, p1), p2) > r || js::max(js::max(p0, p1), p2) < -r {
                    return false;
                }
            }
        }
        t.start_solid = true;
        t.all_solid = true;
        t.fraction = 0.0;
        t.contents = surface.contents;
        t.kind = SurfKind::Disp;
        t.index = tri.owner;
        true
    }
}

/// CDispCollTri::CalcPlane: the normal is (v2 − v0) × (v1 − v0).
fn tri_plane(v: &[[f64; 3]; 3]) -> [f64; 4] {
    let [a, b, c] = *v;
    let e0x = b[0] - a[0];
    let e0y = b[1] - a[1];
    let e0z = b[2] - a[2];
    let e1x = c[0] - a[0];
    let e1y = c[1] - a[1];
    let e1z = c[2] - a[2];
    let mut nx = e1y * e0z - e1z * e0y;
    let mut ny = e1z * e0x - e1x * e0z;
    let mut nz = e1x * e0y - e1y * e0x;
    let l = js::hypot(&[nx, ny, nz]);
    if l > 0.0 {
        nx /= l;
        ny /= l;
        nz /= l;
    }
    [nx, ny, nz, nx * a[0] + ny * a[1] + nz * a[2]]
}
