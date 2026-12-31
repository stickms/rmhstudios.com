//! `sim/hitboxes.ts`: hand-made oriented boxes per class for hitscan, turned by the eye yaw.

use super::movement::class_eye_height;
use super::v::js;
use crate::Vec3;
use crate::constants::*;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Hitbox {
    pub group: i32,
    /// Centre in the player's frame: x forward, y left, z up from the feet.
    pub center: [f64; 3],
    pub half: [f64; 3],
}

/// Torso width multiplier per class.
const WIDTH: [f64; 10] = [1.0, 0.9, 0.95, 1.05, 1.05, 1.0, 1.35, 1.0, 0.95, 1.0];

/// A set for a body with eye height `eye` and torso width `width`.
pub fn build_hitbox_set(eye: f64, w: f64, crouched: bool) -> [Hitbox; 7] {
    let head = if crouched { eye + 2.0 } else { eye + 3.0 };
    let neck = head - 7.0;
    let hip = if crouched { eye * 0.5 } else { eye * 0.47 };
    let waist = if crouched { eye * 0.68 } else { eye * 0.64 };
    let leg_half = hip * 0.5;
    let lx = if crouched { 4.0 } else { 0.0 };
    let b = |group, center, half| Hitbox { group, center, half };
    let arm = |group, y| b(group, [2.0, y, (hip + neck) * 0.5], [4.0, 4.0 * w, (neck - hip) * 0.5]);
    let leg = |group, y| b(group, [lx, y, leg_half], [5.0, 4.5 * w, leg_half]);
    [
        b(HITGROUP_HEAD, [1.0, 0.0, head], [6.5, 6.0, 7.0]),
        b(HITGROUP_CHEST, [0.0, 0.0, (waist + neck) * 0.5], [8.0 * w, 11.0 * w, (neck - waist) * 0.5]),
        b(HITGROUP_STOMACH, [0.0, 0.0, (hip + waist) * 0.5], [7.0 * w, 10.0 * w, (waist - hip) * 0.5]),
        arm(HITGROUP_LEFTARM, 15.0 * w),
        arm(HITGROUP_RIGHTARM, -15.0 * w),
        leg(HITGROUP_LEFTLEG, 6.0 * w),
        leg(HITGROUP_RIGHTLEG, -6.0 * w),
    ]
}

static SETS: LazyLock<Vec<[[Hitbox; 7]; 2]>> = LazyLock::new(|| {
    (0..TF_CLASS_COUNT)
        .map(|c| {
            let w = WIDTH[c as usize];
            // The big classes fold a little less.
            let tall = matches!(c, TF_CLASS_HEAVYWEAPONS | TF_CLASS_SOLDIER | TF_CLASS_DEMOMAN);
            [
                build_hitbox_set(class_eye_height(c), w, false),
                build_hitbox_set(VEC_DUCK_VIEW_Z + if tall { 1.0 } else { 0.0 }, w, true),
            ]
        })
        .collect()
});

pub fn hitbox_set(class_index: i32, ducked: bool) -> &'static [Hitbox; 7] {
    let c = if class_index > 0 && class_index < TF_CLASS_COUNT { class_index } else { 0 };
    &SETS[c as usize][usize::from(ducked)]
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HitboxHit {
    pub fraction: f64,
    pub group: i32,
    /// In world space.
    pub normal: Vec3,
}

/// The nearest box the segment touches, for a player at `origin` facing `yaw`.
pub fn trace_hitbox_set(origin: Vec3, yaw: f64, boxes: &[Hitbox], start: Vec3, end: Vec3) -> Option<HitboxHit> {
    let rad = (yaw * std::f64::consts::PI) / 180.0;
    let (c, s) = (js::cos(rad), js::sin(rad));
    // Into the player's frame.
    let sx = start.x - origin.x;
    let sy = start.y - origin.y;
    let ex = end.x - origin.x;
    let ey = end.y - origin.y;
    let lsx = sx * c + sy * s;
    let lsy = -sx * s + sy * c;
    let lsz = start.z - origin.z;
    let from = [lsx, lsy, lsz];
    let dir = [ex * c + ey * s - lsx, -ex * s + ey * c - lsy, end.z - origin.z - lsz];

    let (mut best, mut group, mut best_axis, mut best_sign) = (2.0, 0, None, 0.0);
    'boxes: for b in boxes {
        let (mut t_min, mut t_max) = (0.0f64, 1.0f64);
        let (mut axis, mut sign) = (None, 0.0);
        for a in 0..3 {
            let o = from[a] - b.center[a];
            let d = dir[a];
            let h = b.half[a];
            if d.abs() < 1e-9 {
                if o < -h || o > h {
                    continue 'boxes;
                }
                continue;
            }
            let inv = 1.0 / d;
            let mut t1 = (-h - o) * inv;
            let mut t2 = (h - o) * inv;
            let mut sgn = -1.0;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
                sgn = 1.0;
            }
            if t1 > t_min {
                t_min = t1;
                axis = Some(a);
                sign = sgn;
            }
            if t2 < t_max {
                t_max = t2;
            }
            if t_min > t_max {
                continue 'boxes;
            }
        }
        if t_min < best {
            (best, group, best_axis, best_sign) = (t_min, b.group, axis, sign);
        }
    }
    if best > 1.0 {
        return None;
    }
    let mut n = [0.0; 3];
    if let Some(a) = best_axis {
        n[a] = best_sign;
    }
    Some(HitboxHit { fraction: best, group, normal: Vec3::new(n[0] * c - n[1] * s, n[0] * s + n[1] * c, n[2]) })
}
