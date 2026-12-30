//! Which way a model channel GLB is turned (render/model-axes.ts). models.py writes each mesh in its MDL's compiled
//! bind space (metres), and how that sits relative to Source model space (X forward, Y left, Z up) depends on how the
//! model was compiled; the GLB does not record it. The rotation is recovered by matching the bind-pose bounds of the
//! meshes against the MDL's hull over the 24 axis rotations. [`model_frame`] gives the matrix taking GLB space into GL
//! model space (the (y, z, x) mapping of Source model space).

#![allow(clippy::neg_cmp_op_on_partial_ord)] // a NaN goes the way the TypeScript takes it

use crate::matrix::Mat4;

/// Source inches → metres (the converter's scale).
const SCALE: f64 = crate::coords::SOURCE_UNIT;

/// A 3×3 signed permutation, row-major: GLB = R · Source.
pub type AxisRotation = [i8; 9];

/// Source (x, y, z) → GL (y, z, x): the default bind frame of characters.
pub const PERM_SOURCE_TO_GL: AxisRotation = [0, 1, 0, 0, 0, 1, 1, 0, 0];
pub const IDENTITY_ROTATION: AxisRotation = [1, 0, 0, 0, 1, 0, 0, 0, 1];

/// The 24 proper axis rotations (signed permutation matrices with determinant +1).
pub fn axis_rotations() -> impl Iterator<Item = AxisRotation> {
    const PERMS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    PERMS.iter().flat_map(|p| {
        (0..8u8).filter_map(move |s| {
            let mut m = [0i8; 9];
            for r in 0..3 {
                m[r * 3 + p[r]] = if s & (1 << r) != 0 { -1 } else { 1 };
            }
            let det = m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6])
                + m[2] * (m[3] * m[7] - m[4] * m[6]);
            (det > 0).then_some(m)
        })
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds3 {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Bounds3 {
    /// The bounds of points; `None` when there are none.
    pub fn of(points: impl IntoIterator<Item = [f64; 3]>) -> Option<Bounds3> {
        let mut out: Option<Bounds3> = None;
        for p in points {
            let b = out.get_or_insert(Bounds3 { min: p, max: p });
            for a in 0..3 {
                b.min[a] = b.min[a].min(p[a]);
                b.max[a] = b.max[a].max(p[a]);
            }
        }
        out
    }

    fn size(&self) -> f64 {
        source_formats::math::js::hypot(&[
            self.max[0] - self.min[0],
            self.max[1] - self.min[1],
            self.max[2] - self.min[2],
        ])
    }
}

/// Fit errors this close count as a tie (a hull symmetric under some of the rotations).
const FIT_TIE: f64 = 1e-3;

/// Picks the rotation R (GLB = R · Source) whose image of the hull (metres) best matches the GLB's bind bounds. A hull
/// symmetric under a turn fits several equally; `prefer` then wins that tie, ahead of the fixed preference order.
pub fn detect_axis_rotation(hull: &Bounds3, glb: &Bounds3, prefer: Option<AxisRotation>) -> AxisRotation {
    let size = hull.size();
    let gsize = glb.size();
    if !(size > 1e-6) || !(gsize > 1e-6) {
        return PERM_SOURCE_TO_GL;
    }
    let mut best = PERM_SOURCE_TO_GL;
    let mut best_err = f64::INFINITY;
    let mut best_raw = f64::INFINITY;
    let mut prefer_raw = f64::INFINITY;
    let norm = size.max(gsize);
    for r in axis_rotations() {
        let mut err = 0.0;
        for row in 0..3 {
            let (mut lo, mut hi) = (0.0, 0.0);
            for col in 0..3 {
                let k = r[row * 3 + col];
                if k == 0 {
                    continue;
                }
                lo += if k > 0 { hull.min[col] } else { -hull.max[col] };
                hi += if k > 0 { hull.max[col] } else { -hull.min[col] };
            }
            err += (lo - glb.min[row]).abs() + (hi - glb.max[row]).abs();
        }
        err /= norm;
        let raw = err;
        if prefer == Some(r) {
            prefer_raw = raw;
        }
        // Preference order on near-ties: the character mapping, then Source axes.
        if r == PERM_SOURCE_TO_GL {
            err -= 0.02;
        } else if r == IDENTITY_ROTATION {
            err -= 0.01;
        }
        if err < best_err {
            best_err = err;
            best_raw = raw;
            best = r;
        }
    }
    match prefer {
        Some(p) if prefer_raw <= best_raw + FIT_TIE => p,
        _ => best,
    }
}

fn quat_matrix(q: [f64; 4]) -> [f64; 9] {
    let [x, y, z, w] = q;
    [
        1.0 - 2.0 * (y * y + z * z),
        2.0 * (x * y - w * z),
        2.0 * (x * z + w * y),
        2.0 * (x * y + w * z),
        1.0 - 2.0 * (x * x + z * z),
        2.0 * (y * z - w * x),
        2.0 * (x * z - w * y),
        2.0 * (y * z + w * x),
        1.0 - 2.0 * (x * x + y * y),
    ]
}

/// `a · bᵀ`.
fn mul_transposed(a: [f64; 9], b: [f64; 9]) -> [f64; 9] {
    std::array::from_fn(|n| (0..3).map(|k| a[n / 3 * 3 + k] * b[n % 3 * 3 + k]).sum())
}

/// The axis rotation nearest a 3×3 rotation (row-major), or `None` when none is within about 40° on every axis.
pub fn nearest_axis_rotation(m: &[f64; 9]) -> Option<AxisRotation> {
    let mut out = [0i8; 9];
    let mut used = [false; 3];
    for r in 0..3 {
        let mut best = None;
        let mut best_abs = 0.0;
        for c in 0..3 {
            let a = m[r * 3 + c].abs();
            if a > best_abs && !used[c] {
                best_abs = a;
                best = Some(c);
            }
        }
        let c = best.filter(|_| best_abs >= 0.75)?;
        used[c] = true;
        out[r * 3 + c] = if m[r * 3 + c] > 0.0 { 1 } else { -1 };
    }
    axis_rotations().find(|a| *a == out)
}

/// The bind rotation a skinned model's idle pose implies when the converter re-expressed its clips with the (y, z, x)
/// fallback: the idle root turned against the bind root, R2 = posed · bindᵀ, gives R = R2ᵀ · P. `None` when the two
/// roots agree or differ by no axis rotation. The quaternions are x, y, z, w.
pub fn implied_bind_rotation(root_bind: [f64; 4], root_posed: [f64; 4]) -> Option<AxisRotation> {
    let m = mul_transposed(quat_matrix(root_posed), quat_matrix(root_bind));
    let r2 = nearest_axis_rotation(&m).filter(|r| *r != IDENTITY_ROTATION)?;
    let p = PERM_SOURCE_TO_GL;
    let out: AxisRotation = std::array::from_fn(|n| (0..3).map(|k| r2[k * 3 + n / 3] * p[k * 3 + n % 3]).sum());
    axis_rotations().find(|a| *a == out)
}

/// GL model space = P · Source; GLB = R · Source → GL model = P · Rᵀ · GLB. `r` is any rotation (row-major): an axis
/// rotation, or the converter's recorded clip frame.
pub fn frame_matrix_for(r: &[f64; 9]) -> Mat4 {
    let p = PERM_SOURCE_TO_GL;
    let m: [f64; 9] = std::array::from_fn(|n| (0..3).map(|k| p[n / 3 * 3 + k] as f64 * r[n % 3 * 3 + k]).sum());
    Mat4::from_rows([[m[0], m[1], m[2], 0.0], [m[3], m[4], m[5], 0.0], [m[6], m[7], m[8], 0.0], [0.0, 0.0, 0.0, 1.0]])
}

pub fn rotation_f64(r: AxisRotation) -> [f64; 9] {
    r.map(f64::from)
}

/// The rotation of a model and its GLB → GL model matrix. `hull` is the MDL's (Source units), `bounds` the bind-pose
/// bounds of the meshes in GLB space.
pub fn model_frame(
    hull: Option<([f64; 3], [f64; 3])>,
    bounds: Option<Bounds3>,
    skinned: bool,
    prefer: Option<AxisRotation>,
) -> (AxisRotation, Mat4) {
    let mut rotation = if skinned { PERM_SOURCE_TO_GL } else { IDENTITY_ROTATION };
    if let (Some((min, max)), Some(bounds)) = (hull, bounds) {
        let hull = Bounds3 { min: min.map(|v| v * SCALE), max: max.map(|v| v * SCALE) };
        rotation = detect_axis_rotation(&hull, &bounds, prefer);
    }
    (rotation, frame_matrix_for(&rotation_f64(rotation)))
}

/// Animated models: the converter re-expresses clips with its own root fix, so the posed model can sit in a different
/// frame from its bind pose. Comparing the root bone's rotation at the start of an idle-like clip with its bind
/// rotation recovers R2 with posed = R2 · bind. Gives the GL model matrix for posed geometry.
pub fn animated_frame(bind_frame: Mat4, root_bind: [f64; 4], root_posed: [f64; 4]) -> Mat4 {
    let m = mul_transposed(quat_matrix(root_posed), quat_matrix(root_bind));
    let Some(r2) = nearest_axis_rotation(&m).filter(|r| *r != IDENTITY_ROTATION) else {
        return bind_frame;
    };
    // GL = Cbind · bind = Cbind · R2ᵀ · posed
    let r = rotation_f64(r2);
    let r2t = Mat4::from_rows([
        [r[0], r[3], r[6], 0.0],
        [r[1], r[4], r[7], 0.0],
        [r[2], r[5], r[8], 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]);
    bind_frame * r2t
}

/// Mean distance (Source units) by which points (GLB space, metres) lie outside the MDL's hull once placed with `frame`.
pub fn hull_miss(frame: &Mat4, points: &[[f64; 3]], hull_min: [f64; 3], hull_max: [f64; 3]) -> f64 {
    let mut miss = 0.0;
    for p in points {
        let g = frame.transform_point(*p);
        // GL model space is Source (y, z, x).
        let src = [g[2] / SCALE, g[0] / SCALE, g[1] / SCALE];
        for a in 0..3 {
            miss += 0f64.max(hull_min[a] - src[a]).max(src[a] - hull_max[a]);
        }
    }
    if points.is_empty() { 0.0 } else { miss / points.len() as f64 }
}

/// [`animated_frame`]'s guess checked against the posed skeleton: the frame that puts the idle's bones inside the hull
/// wins; the guess keeps near-ties.
pub fn check_posed_frame(
    bind_frame: Mat4,
    guess: Mat4,
    posed_bones: &[[f64; 3]],
    hull_min: [f64; 3],
    hull_max: [f64; 3],
) -> Mat4 {
    if guess == bind_frame {
        return guess;
    }
    let g = hull_miss(&guess, posed_bones, hull_min, hull_max);
    let b = hull_miss(&bind_frame, posed_bones, hull_min, hull_max);
    if g - b > 1.0 && b < g * 0.5 { bind_frame } else { guess }
}
