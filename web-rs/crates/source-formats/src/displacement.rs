//! Displacement surfaces from ddispinfo_t, CDispVert and the base face, as CCoreDispInfo builds them
//! (formats/displacement.ts). Shared by the renderer and collision.
//!
//! Vertex (row i, column j) is at `i * size + j`, size = 2^power + 1. Triangles are as
//! `GenerateCollisionSurface` emits them: their facing normal is `(v2 - v0) x (v1 - v0)`, clockwise from the
//! front, so a counter-clockwise renderer swaps two indices.

use crate::bsp::{BspFile, surf_edge_vertex};
use crate::math::js;

#[derive(Clone, Debug, Default)]
pub struct DisplacementSurface {
    /// Index into `bsp.disp_infos`.
    pub index: usize,
    /// Index of the base face.
    pub face_index: usize,
    pub power: i32,
    /// Vertices a side.
    pub size: usize,
    /// xyz per vertex, world space.
    pub positions: Vec<f32>,
    /// Smoothed vertex normals.
    pub normals: Vec<f32>,
    /// Blend alpha, 0 to 255 as stored.
    pub alphas: Vec<f32>,
    /// Base texture coordinates in texels, from the flat surface.
    pub tex_coords: Vec<f32>,
    /// 3 per triangle.
    pub indices: Vec<u16>,
    /// DISPTRI_TAG_* per triangle.
    pub tri_tags: Vec<u16>,
    /// The base face's 4 corners, rotated to the start position.
    pub corners: [f32; 12],
    pub face_normal: [f64; 3],
    /// DISP_SURF_*.
    pub flags: i32,
    pub contents: i32,
    pub tex_info: i32,
    pub mins: [f64; 3],
    pub maxs: [f64; 3],
}

/// NUM_DISP_POWER_VERTS, for a power of 0 to 7.
pub fn disp_vert_count(power: i32) -> usize {
    let side = (1usize << power.clamp(0, 7)) + 1;
    side * side
}

/// NUM_DISP_POWER_TRIS.
pub fn disp_tri_count(power: i32) -> usize {
    let side = 1usize << power.clamp(0, 7);
    side * side * 2
}

fn point(a: &[f32], i: usize) -> Option<[f32; 3]> {
    let at = i.checked_mul(3)?;
    let p = a.get(at..at.checked_add(3)?)?;
    Some([p[0], p[1], p[2]])
}

/// Builds one displacement. `None` if its base face is not a quad, or anything it names is not in the map
/// (where the TypeScript would give a surface of NaNs). Powers over 7 do not fit 16-bit indices.
pub fn build_displacement(bsp: &BspFile, disp_index: usize) -> Option<DisplacementSurface> {
    let di = bsp.disp_infos.get(disp_index)?;
    let face_index = usize::try_from(di.map_face).ok()?;
    let face = bsp.faces.get(face_index)?;
    if face.num_edges != 4 || !(0..=7).contains(&di.power) {
        return None;
    }

    // Base face corners from surfedges.
    let mut pts = [0.0f64; 12];
    for k in 0..4 {
        let v = surf_edge_vertex(bsp, face.first_edge as i64 + k as i64)?;
        let p = point(&bsp.vertexes, v)?;
        for a in 0..3 {
            pts[k * 3 + a] = p[a] as f64;
        }
    }

    // The corner nearest startPosition goes first.
    let sp = di.start_position;
    let mut start = 0;
    let mut best = f64::INFINITY;
    for k in 0..4 {
        let dx = sp.x - pts[k * 3];
        let dy = sp.y - pts[k * 3 + 1];
        let dz = sp.z - pts[k * 3 + 2];
        let d = dx * dx + dy * dy + dz * dz;
        if d < best {
            best = d;
            start = k;
        }
    }
    let mut corners = [0.0f32; 12];
    for k in 0..4 {
        let src = (k + start) % 4;
        for a in 0..3 {
            corners[k * 3 + a] = pts[src * 3 + a] as f32;
        }
    }
    let c: [f64; 12] = std::array::from_fn(|i| corners[i] as f64);

    let power = di.power;
    let size = (1usize << power) + 1;
    let n = size * size;
    let dv = &bsp.disp_verts;
    let first = usize::try_from(di.disp_vert_start).ok()?;
    let last = first.checked_add(n)?;
    let dists = dv.dist.get(first..last)?;
    let alphas = dv.alpha.get(first..last)?.to_vec();
    let vectors = dv.vector.get(first.checked_mul(3)?..last.checked_mul(3)?)?;

    let mut positions = vec![0.0f32; n * 3];
    let mut flat = vec![0.0f64; n * 3];
    let oo_int = 1.0 / (size - 1) as f64;
    let e0: [f64; 3] = std::array::from_fn(|a| (c[3 + a] - c[a]) * oo_int);
    let e1: [f64; 3] = std::array::from_fn(|a| (c[6 + a] - c[9 + a]) * oo_int);
    let mut mins = [f64::INFINITY; 3];
    let mut maxs = [f64::NEG_INFINITY; 3];
    for i in 0..size {
        let a: [f64; 3] = std::array::from_fn(|k| c[k] + e0[k] * i as f64);
        let b: [f64; 3] = std::array::from_fn(|k| c[9 + k] + e1[k] * i as f64);
        let s: [f64; 3] = std::array::from_fn(|k| (b[k] - a[k]) * oo_int);
        for j in 0..size {
            let idx = i * size + j;
            let dist = dists[idx] as f64;
            for k in 0..3 {
                let f = a[k] + s[k] * j as f64;
                flat[idx * 3 + k] = f;
                let p = f + vectors[idx * 3 + k] as f64 * dist;
                positions[idx * 3 + k] = p as f32;
                if p < mins[k] {
                    mins[k] = p;
                }
                if p > maxs[k] {
                    maxs[k] = p;
                }
            }
        }
    }

    // BuildTriTLtoBR / BuildTriBLtoTR.
    let mut indices = Vec::with_capacity((size - 1) * (size - 1) * 6);
    for iv in 0..size - 1 {
        for iu in 0..size - 1 {
            let ndx = iv * size + iu;
            let quad = if ndx % 2 == 1 {
                [ndx, ndx + size, ndx + 1, ndx + 1, ndx + size, ndx + size + 1]
            } else {
                [ndx, ndx + size, ndx + size + 1, ndx, ndx + size + 1, ndx + 1]
            };
            indices.extend(quad.map(|v| v as u16));
        }
    }

    let tri_count = indices.len() / 3;
    let tri_tags = usize::try_from(di.disp_tri_start)
        .ok()
        .and_then(|s| bsp.disp_tris.get(s..s.checked_add(tri_count)?))
        .map_or_else(|| vec![0; tri_count], <[u16]>::to_vec);

    // Texel coordinates from the flat surface.
    let mut tex_coords = vec![0.0f32; n * 2];
    if let Some(ti) = usize::try_from(face.tex_info).ok().and_then(|i| bsp.tex_info.get(i)) {
        let tv = ti.texture_vecs.get(..8)?;
        let tv: [f64; 8] = std::array::from_fn(|i| tv[i] as f64);
        for k in 0..n {
            let (x, y, z) = (flat[k * 3], flat[k * 3 + 1], flat[k * 3 + 2]);
            tex_coords[k * 2] = (tv[0] * x + tv[1] * y + tv[2] * z + tv[3]) as f32;
            tex_coords[k * 2 + 1] = (tv[4] * x + tv[5] * y + tv[6] * z + tv[7]) as f32;
        }
    }

    // dface_t.planenum is the face's own plane, so it is used as is.
    let normal = point(&bsp.planes.normal, usize::try_from(face.plane_num).ok()?)?;
    let face_normal = [normal[0] as f64, normal[1] as f64, normal[2] as f64];
    let normals = compute_normals(&positions, size, face_normal);

    Some(DisplacementSurface {
        index: disp_index,
        face_index,
        power,
        size,
        positions,
        normals,
        alphas,
        tex_coords,
        indices,
        tri_tags,
        corners,
        face_normal,
        flags: di.flags,
        contents: di.contents,
        tex_info: face.tex_info,
        mins,
        maxs,
    })
}

/// GenerateDispSurfNormals / CalcNormalFromEdges.
fn compute_normals(pos: &[f32], size: usize, fallback: [f64; 3]) -> Vec<f32> {
    let mut normals = vec![0.0f32; size * size * 3];
    let p = |i: usize, k: usize| pos[i * 3 + k] as f64;
    for i in 0..size {
        for j in 0..size {
            let (row, col) = (j, i);
            let left = row >= 1;
            let top = col + 1 < size;
            let right = row + 1 < size;
            let bottom = col >= 1;
            let mut acc = [0.0f64; 3];
            let mut count = 0;
            // Adds normalize((c - a) x (b - a)): b the "row" neighbour, c the "column" one.
            let mut add = |a: usize, b: usize, c: usize| {
                let t0: [f64; 3] = std::array::from_fn(|k| p(b, k) - p(a, k));
                let t1: [f64; 3] = std::array::from_fn(|k| p(c, k) - p(a, k));
                let t = [
                    t1[1] * t0[2] - t1[2] * t0[1],
                    t1[2] * t0[0] - t1[0] * t0[2],
                    t1[0] * t0[1] - t1[1] * t0[0],
                ];
                let l = js::hypot(&t);
                if l > 0.0 {
                    for k in 0..3 {
                        acc[k] += t[k] / l;
                    }
                }
            };
            let v = |row: usize, col: usize| col * size + row;
            if top && right {
                add(v(row, col), v(row, col + 1), v(row + 1, col));
                add(v(row + 1, col), v(row, col + 1), v(row + 1, col + 1));
                count += 2;
            }
            if left && top {
                add(v(row - 1, col), v(row - 1, col + 1), v(row, col));
                add(v(row, col), v(row - 1, col + 1), v(row, col + 1));
                count += 2;
            }
            if left && bottom {
                add(v(row - 1, col - 1), v(row - 1, col), v(row, col - 1));
                add(v(row, col - 1), v(row - 1, col), v(row, col));
                count += 2;
            }
            if right && bottom {
                add(v(row, col - 1), v(row, col), v(row + 1, col - 1));
                add(v(row + 1, col - 1), v(row, col), v(row + 1, col));
                count += 2;
            }
            // The SDK leaves the average unnormalized; normalize for rendering.
            let mut nrm: [f64; 3] = std::array::from_fn(|k| acc[k] / count as f64);
            let l = js::hypot(&nrm);
            if l > 1e-6 {
                nrm = nrm.map(|c| c / l);
            } else {
                // Collapsed vertices: the base face's normal.
                nrm = fallback;
            }
            let o = (i * size + j) * 3;
            for k in 0..3 {
                normals[o + k] = nrm[k] as f32;
            }
        }
    }
    normals
}

/// Every displacement in the map.
pub fn build_displacements(bsp: &BspFile) -> Vec<Option<DisplacementSurface>> {
    (0..bsp.disp_infos.len()).map(|i| build_displacement(bsp, i)).collect()
}
