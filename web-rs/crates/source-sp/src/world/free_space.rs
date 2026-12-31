//! `world/free-space.ts`: the nearest place a box fits, for something that ended up inside a solid. Short
//! nudges before long ones; at each distance the preferred direction, up, the horizontal axes, down, the
//! diagonals.

use crate::math::hypot3;
use source_formats::math::{Vec3, vec3};
use std::sync::OnceLock;

pub const FREE_SPACE_STEPS: [f64; 21] = [
    0.25, 0.5, 1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 10.0, 12.0, 16.0, 20.0, 24.0, 28.0, 32.0, 40.0, 48.0, 56.0, 64.0, 80.0,
    96.0,
];

fn directions() -> &'static [Vec3] {
    static DIRECTIONS: OnceLock<Vec<Vec3>> = OnceLock::new();
    DIRECTIONS.get_or_init(|| {
        let mut out = vec![
            vec3(0.0, 0.0, 1.0),
            vec3(1.0, 0.0, 0.0),
            vec3(-1.0, 0.0, 0.0),
            vec3(0.0, 1.0, 0.0),
            vec3(0.0, -1.0, 0.0),
            vec3(0.0, 0.0, -1.0),
        ];
        let third = 1.0 / 3f64.sqrt();
        for z in [1.0, 0.0, -1.0] {
            for x in [-1.0, 0.0, 1.0] {
                for y in [-1.0, 0.0, 1.0] {
                    let n: f64 = f64::abs(x) + f64::abs(y) + f64::abs(z);
                    if n < 2.0 {
                        continue;
                    }
                    let k = if n == 2.0 { std::f64::consts::FRAC_1_SQRT_2 } else { third };
                    out.push(vec3(x * k, y * k, z * k));
                }
            }
        }
        out
    })
}

/// `origin` when the box fits there, else the nearest nudged position that fits within `max_dist` (64 in the
/// TypeScript when not given).
pub fn find_free_space(
    origin: Vec3,
    mut fits: impl FnMut(Vec3) -> bool,
    prefer: Option<Vec3>,
    max_dist: f64,
) -> Option<Vec3> {
    if fits(origin) {
        return Some(origin);
    }
    let prefer = prefer.and_then(|p| {
        let l = hypot3(p);
        (l > 1e-6).then(|| vec3(p.x / l, p.y / l, p.z / l))
    });
    for d in FREE_SPACE_STEPS {
        if d > max_dist {
            break;
        }
        for u in prefer.iter().chain(directions()) {
            let at = vec3(origin.x + u.x * d, origin.y + u.y * d, origin.z + u.z * d);
            if fits(at) {
                return Some(at);
            }
        }
    }
    None
}
