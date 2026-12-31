//! One camera for both views (`camera.ts`): from above a narrow lens far off, on foot a wide one at the shoulder, and
//! between them distance and field of view change together.

use super::store::ViewKind;

pub type Vec3 = [f64; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub position: Vec3,
    pub target: Vec3,
    /// Vertical, in degrees.
    pub fov: f64,
}

pub const ISO_FOV: f64 = 6.0;
pub const THIRD_FOV: f64 = 58.0;
/// A whole change of view.
pub const VIEW_BLEND_MS: f64 = 1200.0;
/// From the board's middle toward the camera, before it is made a unit.
pub const ISO_FROM: Vec3 = [22.0, 19.0, 22.0];

/// `Math.hypot` of three, as V8 sums it.
pub fn length(v: Vec3) -> f64 {
    let max = v.iter().fold(0.0_f64, |most, one| most.max(one.abs()));
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut lost) = (0.0_f64, 0.0_f64);
    for one in v {
        let n = one.abs() / max;
        let summand = n * n - lost;
        let next = sum + summand;
        lost = (next - sum) - summand;
        sum = next;
    }
    sum.sqrt() * max
}

fn or(value: f64, other: f64) -> f64 {
    if value == 0.0 || value.is_nan() { other } else { value }
}

fn unit(v: Vec3) -> Vec3 {
    let l = or(length(v), 1.0);
    v.map(|one| one / l)
}

/// The site's one tween curve (`EASE.smooth`): x(t) is inverted by halves, then y is read off.
pub fn ease(x: f64) -> f64 {
    let [x1, y1, x2, y2] = [0.3, 0.0, 0.15, 1.0];
    let cx: f64 = 3.0 * x1;
    let bx = 3.0 * (x2 - x1) - cx;
    let ax = 1.0 - cx - bx;
    let cy = 3.0 * y1;
    let by = 3.0 * (y2 - y1) - cy;
    let ay = 1.0 - cy - by;
    if x.is_nan() || x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let (mut lo, mut hi, mut t) = (0.0_f64, 1.0_f64, x);
    for _ in 0..40 {
        let v = ((ax * t + bx) * t + cx) * t;
        if (v - x).abs() < 1e-7 {
            break;
        }
        if v < x {
            lo = t;
        } else {
            hi = t;
        }
        t = (lo + hi) / 2.0;
    }
    ((ay * t + by) * t + cy) * t
}

/// Toward the view asked for, at one rate. A bad `dt` changes nothing.
pub fn step_view_progress(progress: f64, target: ViewKind, dt_ms: f64) -> f64 {
    let goal = if target == ViewKind::Third { 1.0 } else { 0.0 };
    if !dt_ms.is_finite() || dt_ms <= 0.0 {
        return progress.clamp(0.0, 1.0);
    }
    let step = dt_ms / VIEW_BLEND_MS;
    let next = if goal > progress { goal.min(progress + step) } else { goal.max(progress - step) };
    next.clamp(0.0, 1.0)
}

pub fn iso_pose(center: (f64, f64), distance: f64) -> Pose {
    let d = unit(ISO_FROM);
    let target = [center.0, 0.0, center.1];
    let position = [target[0] + d[0] * distance, target[1] + d[1] * distance, target[2] + d[2] * distance];
    Pose { position, target, fov: ISO_FOV }
}

/// Behind and above the avatar; `ground` is the height under it.
pub fn third_pose(x: f64, z: f64, yaw: f64, ground: f64) -> Pose {
    let (back, up) = (1.7, 0.95);
    let (fx, fz) = (libm::sin(yaw), libm::cos(yaw));
    Pose {
        position: [x - fx * back, ground + up, z - fz * back],
        target: [x + fx * 0.55, ground + 0.38, z + fz * 0.55],
        fov: THIRD_FOV,
    }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub fn blend(a: Pose, b: Pose, t: f64) -> Pose {
    let u = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
    let off = |p: Pose| [p.position[0] - p.target[0], p.position[1] - p.target[1], p.position[2] - p.target[2]];
    let (off_a, off_b) = (off(a), off(b));
    let len_a = or(length(off_a), 1e-6);
    let len_b = or(length(off_b), 1e-6);
    let (da, db) = (unit(off_a), unit(off_b));
    let dir = unit([lerp(da[0], db[0], u), lerp(da[1], db[1], u), lerp(da[2], db[2], u)]);
    let len = libm::exp(lerp(libm::log(len_a), libm::log(len_b), u));
    let target =
        [lerp(a.target[0], b.target[0], u), lerp(a.target[1], b.target[1], u), lerp(a.target[2], b.target[2], u)];
    Pose {
        position: [target[0] + dir[0] * len, target[1] + dir[1] * len, target[2] + dir[2] * len],
        target,
        fov: libm::exp(lerp(libm::log(a.fov), libm::log(b.fov), u)),
    }
}
