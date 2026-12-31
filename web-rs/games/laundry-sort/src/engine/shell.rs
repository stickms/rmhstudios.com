//! From the sheet the solver moves to a garment with a body: a front, a back and a rim that sews them together,
//! thickest in the middle and thin at the hem. It adds no point to the solver; what it gives back is how thick the
//! cloth is at each point, so that it touches things where it is drawn.

use std::collections::VecDeque;
use std::f64::consts::PI;

use gl::Vec3;

use super::script::sin;

/// At a hem, against the room and against other cloth, in metres.
const HEM_PAD: f64 = 0.02;
const HEM_RADIUS: f64 = 0.032;
/// How thick a hem is, of the thickest part. Not nothing: front and back would lie in each other.
const HEM_LOFT: f64 = 0.35;

pub struct Shell {
    /// Corners of the drawn garment, each the point it stands on and how far from it along the sheet's normal: the
    /// front's, then the back's.
    pub corners: Vec<(u16, f32)>,
    pub index: Vec<[u16; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// Half of the thickness at each point, against the room and against other cloth.
    pub contact_pad: Vec<f32>,
    pub self_radius: Vec<f32>,
    pub max_contact_pad: f32,
    pub max_self_radius: f32,
}

impl Shell {
    pub fn new(
        cols: usize,
        slots: &[Option<u16>],
        cells: &[[i32; 2]],
        index: &[[u16; 3]],
        uvs: &[[f32; 2]],
        thickness: f64,
    ) -> Self {
        let count = cells.len();
        let back = count as u16;
        let seam = open_edges(index);
        let loft = loft(cols, slots, cells, index, &seam);
        let lift: Vec<f64> = loft.iter().map(|loft| thickness * f64::from(*loft)).collect();
        let side = |sign: f64| lift.iter().enumerate().map(move |(p, lift)| (p as u16, (sign * lift) as f32));
        let corners = side(1.0).chain(side(-1.0)).collect();
        // Both sheets face out, and the rim closes the body between them.
        let mut all = Vec::with_capacity(index.len() * 2 + seam.len() * 2);
        for &[a, b, c] in index {
            all.push([a, b, c]);
            all.push([a + back, c + back, b + back]);
        }
        for &[a, b] in &seam {
            all.push([a, a + back, b + back]);
            all.push([a, b + back, b]);
        }
        let contact_pad: Vec<f32> = lift.iter().map(|half| (HEM_PAD + half) as f32).collect();
        let self_radius: Vec<f32> = lift.iter().map(|half| HEM_RADIUS.max(*half) as f32).collect();
        let most = |of: &[f32]| of.iter().copied().fold(0.0, f32::max);
        Self {
            corners,
            index: all,
            uvs: [uvs, uvs].concat(),
            max_contact_pad: most(&contact_pad),
            max_self_radius: most(&self_radius),
            contact_pad,
            self_radius,
        }
    }

    /// The garment as it stands now, from the sheet's points (three numbers each): corners and their normals.
    pub fn write(&self, sheet: &[[u16; 3]], points: &[f32], at: &mut Vec<Vec3>, normals: &mut Vec<Vec3>) {
        let points: Vec<Vec3> = points.as_chunks::<3>().0.iter().map(|p| Vec3::from_array(*p)).collect();
        smooth(sheet, &points, normals);
        at.clear();
        at.extend(self.corners.iter().map(|(p, lift)| {
            let p = usize::from(*p);
            points[p] + normals[p] * *lift
        }));
        smooth(&self.index, at, normals);
    }
}

/// Each corner's normal, by the size of the triangles around it.
fn smooth(index: &[[u16; 3]], points: &[Vec3], out: &mut Vec<Vec3>) {
    out.clear();
    out.resize(points.len(), Vec3::ZERO);
    for abc in index {
        let [a, b, c] = abc.map(usize::from);
        let face = (points[b] - points[a]).cross(points[c] - points[a]);
        for i in [a, b, c] {
            out[i] += face;
        }
    }
    for n in out {
        *n = n.try_normalize().unwrap_or(Vec3::Z);
    }
}

/// The edges only one triangle has, in the direction it has them.
fn open_edges(index: &[[u16; 3]]) -> Vec<[u16; 2]> {
    let all: Vec<[u16; 2]> = index.iter().flat_map(|&[a, b, c]| [[a, b], [b, c], [c, a]]).collect();
    let once = |edge: &&[u16; 2]| {
        let [a, b] = **edge;
        all.iter().filter(|had| **had == [a, b] || **had == [b, a]).count() == 1
    };
    all.iter().filter(once).copied().collect()
}

/// How full each point is, by how many steps along the weave it is from an open edge.
fn loft(cols: usize, slots: &[Option<u16>], cells: &[[i32; 2]], index: &[[u16; 3]], seam: &[[u16; 2]]) -> Vec<f32> {
    let rows = (slots.len() / cols) as i32;
    let used = |p: u16| index.iter().any(|abc| abc.contains(&p));
    let on_seam = |p: u16| seam.iter().any(|edge| edge.contains(&p)) || !used(p);
    let mut depth: Vec<Option<i32>> = (0..cells.len() as u16).map(|p| on_seam(p).then_some(0)).collect();
    let mut next: VecDeque<usize> = (0..cells.len()).filter(|p| depth[*p].is_some()).collect();
    while let Some(p) = next.pop_front() {
        let ([c, r], deeper) = (cells[p], depth[p].unwrap_or_default() + 1);
        for (dc, dr) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let (c, r) = (c + dc, r + dr);
            if c < 0 || c >= cols as i32 || r < 0 || r >= rows {
                continue;
            }
            let Some(q) = slots[r as usize * cols + c as usize].map(usize::from) else { continue };
            if depth[q].is_none() {
                depth[q] = Some(deeper);
                next.push_back(q);
            }
        }
    }
    let deepest = depth.iter().flatten().copied().max().unwrap_or_default().max(1);
    depth
        .into_iter()
        .map(|depth| {
            let t = (f64::from(depth.unwrap_or_default()) / f64::from(deepest)).min(1.0);
            (HEM_LOFT + (1.0 - HEM_LOFT) * sin(t * (PI / 2.0))) as f32
        })
        .collect()
}
