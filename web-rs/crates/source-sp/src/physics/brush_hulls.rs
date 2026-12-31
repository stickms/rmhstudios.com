//! `physics/brush-hulls.ts`: a BSP brush as a convex vertex set, every point where three of its sides meet
//! that lies inside all of them. Bevels are skipped.

use source_formats::bsp::BspFile;

const IN_EPS: f64 = 0.01;
const DUP_EPS: f64 = 0.01;

fn sides(bsp: &BspFile, b: usize) -> std::ops::Range<usize> {
    let first = bsp.brushes.first_side[b].max(0) as usize;
    first..first + bsp.brushes.num_sides[b].max(0) as usize
}

/// xyz triples in Source units, `None` when degenerate.
pub fn brush_vertices(bsp: &BspFile, b: usize) -> Option<Vec<f32>> {
    let mut n: Vec<[f64; 4]> = Vec::new();
    for s in sides(bsp, b) {
        if bsp.brush_sides.bevel[s] != 0 {
            continue;
        }
        let p = bsp.brush_sides.plane_num[s] as usize;
        let c = |k: usize| f64::from(bsp.planes.normal[p * 3 + k]);
        n.push([c(0), c(1), c(2), f64::from(bsp.planes.dist[p])]);
    }
    let m = n.len();
    if m < 4 {
        return None;
    }
    let mut pts: Vec<[f64; 3]> = Vec::new();
    for i in 0..m - 2 {
        for j in i + 1..m - 1 {
            let (a, b) = (n[i], n[j]);
            let cx = a[1] * b[2] - a[2] * b[1];
            let cy = a[2] * b[0] - a[0] * b[2];
            let cz = a[0] * b[1] - a[1] * b[0];
            for &c in &n[j + 1..] {
                let det = cx * c[0] + cy * c[1] + cz * c[2];
                if det.abs() < 1e-6 {
                    continue;
                }
                let jkx = b[1] * c[2] - b[2] * c[1];
                let jky = b[2] * c[0] - b[0] * c[2];
                let jkz = b[0] * c[1] - b[1] * c[0];
                let kix = c[1] * a[2] - c[2] * a[1];
                let kiy = c[2] * a[0] - c[0] * a[2];
                let kiz = c[0] * a[1] - c[1] * a[0];
                let px = (a[3] * jkx + b[3] * kix + c[3] * cx) / det;
                let py = (a[3] * jky + b[3] * kiy + c[3] * cy) / det;
                let pz = (a[3] * jkz + b[3] * kiz + c[3] * cz) / det;
                if n.iter().any(|q| q[0] * px + q[1] * py + q[2] * pz - q[3] > IN_EPS) {
                    continue;
                }
                let dup = pts
                    .iter()
                    .any(|t| (t[0] - px).abs() < DUP_EPS && (t[1] - py).abs() < DUP_EPS && (t[2] - pz).abs() < DUP_EPS);
                if !dup {
                    pts.push([px, py, pz]);
                }
            }
        }
    }
    if pts.len() < 4 {
        return None;
    }
    Some(pts.iter().flatten().map(|&v| v as f32).collect())
}

/// The texinfo of the first side that has one (its material), or −1.
pub fn brush_tex_info(bsp: &BspFile, b: usize) -> i32 {
    sides(bsp, b)
        .filter(|&s| bsp.brush_sides.bevel[s] == 0)
        .map(|s| i32::from(bsp.brush_sides.tex_info[s]))
        .find(|&t| t >= 0)
        .unwrap_or(-1)
}
