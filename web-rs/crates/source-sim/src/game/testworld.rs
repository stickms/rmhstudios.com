//! `sim/__fixtures__/box-world.ts`: convex brushes traced as CM_ClipBoxToBrush does. The movement,
//! weapon and match tests run in it, here and in the crates that build on this one.

use crate::constants::{CONTENTS_SOLID, CONTENTS_WATER};
use crate::game::v::js;
use crate::collision::{CollisionWorld, TraceFilter};
use crate::types::{NO_ENTITY, TraceResult, WORLD_ENTITY};
use crate::game::v::{Vec3, vec3};
use std::sync::Arc;

const DIST_EPSILON: f64 = 0.03125;
const NEVER_UPDATED: f64 = -9999.0;

#[derive(Clone, Copy, Debug)]
pub struct BrushPlane {
    pub normal: Vec3,
    pub dist: f64,
}

#[derive(Clone, Debug)]
pub struct Brush {
    pub planes: Vec<BrushPlane>,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub contents: u32,
    pub surface_name: Arc<str>,
    pub entity: i32,
}

fn axial_planes(mins: Vec3, maxs: Vec3) -> Vec<BrushPlane> {
    let p = |x, y, z, dist| BrushPlane {
        normal: vec3(x, y, z),
        dist,
    };
    vec![
        p(1.0, 0.0, 0.0, maxs.x),
        p(-1.0, 0.0, 0.0, -mins.x),
        p(0.0, 1.0, 0.0, maxs.y),
        p(0.0, -1.0, 0.0, -mins.y),
        p(0.0, 0.0, 1.0, maxs.z),
        p(0.0, 0.0, -1.0, -mins.z),
    ]
}

/// An axis-aligned box brush, solid concrete of the world.
pub fn box_brush(mins: Vec3, maxs: Vec3) -> Brush {
    Brush {
        planes: axial_planes(mins, maxs),
        mins,
        maxs,
        contents: CONTENTS_SOLID,
        surface_name: "concrete".into(),
        entity: WORLD_ENTITY,
    }
}

/// A ramp rising along +x from `z0` at `x0` to `z1` at `x1`, spanning `y0..y1`.
pub fn ramp_brush(x0: f64, x1: f64, y0: f64, y1: f64, z0: f64, z1: f64) -> Brush {
    let mins = vec3(x0, y0, z0);
    let maxs = vec3(x1, y1, z1);
    let rise = z1 - z0;
    let run = x1 - x0;
    let len = js::hypot(&[rise, run]);
    let n = vec3(-rise / len, 0.0, run / len);
    let mut brush = box_brush(mins, maxs);
    brush.planes.push(BrushPlane {
        normal: n,
        dist: n.x * x0 + n.z * z0,
    });
    brush
}

/// A water volume: CONTENTS_WATER, not solid to players.
pub fn water_brush(mins: Vec3, maxs: Vec3) -> Brush {
    Brush {
        contents: CONTENTS_WATER,
        surface_name: "water".into(),
        ..box_brush(mins, maxs)
    }
}

/// A closed room: floor top at z = 0, inner extents ±half, `height` tall.
pub fn room_brushes(half: f64, height: f64, thick: f64) -> Vec<Brush> {
    let h = half;
    let t = thick;
    let b = |a: [f64; 3], c: [f64; 3]| box_brush(vec3(a[0], a[1], a[2]), vec3(c[0], c[1], c[2]));
    vec![
        b([-h - t, -h - t, -t], [h + t, h + t, 0.0]),
        b([-h - t, -h - t, height], [h + t, h + t, height + t]),
        b([-h - t, -h - t, 0.0], [-h, h + t, height]),
        b([h, -h - t, 0.0], [h + t, h + t, height]),
        b([-h, -h - t, 0.0], [h, -h, height]),
        b([-h, h, 0.0], [h, h + t, height]),
    ]
}

#[derive(Clone, Debug, Default)]
pub struct BoxWorld {
    pub brushes: Vec<Brush>,
}

impl BoxWorld {
    pub fn new(brushes: Vec<Brush>) -> Self {
        Self { brushes }
    }
}

impl CollisionWorld for BoxWorld {
    fn trace_hull(
        &self,
        start: Vec3,
        end: Vec3,
        mins: Vec3,
        maxs: Vec3,
        mask: u32,
        filter: Option<TraceFilter<'_>>,
        out: &mut TraceResult,
    ) {
        *out = TraceResult::default();
        let lox = js::min(start.x, end.x) + mins.x - 1.0;
        let loy = js::min(start.y, end.y) + mins.y - 1.0;
        let loz = js::min(start.z, end.z) + mins.z - 1.0;
        let hix = js::max(start.x, end.x) + maxs.x + 1.0;
        let hiy = js::max(start.y, end.y) + maxs.y + 1.0;
        let hiz = js::max(start.z, end.z) + maxs.z + 1.0;
        for b in &self.brushes {
            if b.contents & mask == 0 {
                continue;
            }
            if b.maxs.x < lox || b.mins.x > hix || b.maxs.y < loy || b.mins.y > hiy || b.maxs.z < loz || b.mins.z > hiz {
                continue;
            }
            if b.entity != WORLD_ENTITY && filter.is_some_and(|f| !f(b.entity, mask)) {
                continue;
            }
            clip_box_to_brush(b, start, end, mins, maxs, out);
            if out.all_solid {
                break;
            }
        }
        let f = if out.all_solid { 0.0 } else { out.fraction };
        out.end_pos = vec3(
            start.x + (end.x - start.x) * f,
            start.y + (end.y - start.y) * f,
            start.z + (end.z - start.z) * f,
        );
    }

    fn trace_line(&self, start: Vec3, end: Vec3, mask: u32, filter: Option<TraceFilter<'_>>, out: &mut TraceResult) {
        self.trace_hull(start, end, Vec3::ZERO, Vec3::ZERO, mask, filter, out);
    }

    fn point_contents(&self, p: Vec3) -> u32 {
        let mut contents = 0;
        for b in &self.brushes {
            let outside = b
                .planes
                .iter()
                .any(|pl| p.x * pl.normal.x + p.y * pl.normal.y + p.z * pl.normal.z - pl.dist > 0.0);
            if !outside {
                contents |= b.contents;
            }
        }
        contents
    }
}

fn clip_box_to_brush(b: &Brush, start: Vec3, end: Vec3, mins: Vec3, maxs: Vec3, out: &mut TraceResult) {
    let mut enter_frac = NEVER_UPDATED;
    let mut leave_frac = 1.0f64;
    let mut clip: Option<BrushPlane> = None;
    let mut get_out = false;
    let mut start_out = false;
    for pl in &b.planes {
        let n = pl.normal;
        let ox = if n.x < 0.0 { maxs.x } else { mins.x };
        let oy = if n.y < 0.0 { maxs.y } else { mins.y };
        let oz = if n.z < 0.0 { maxs.z } else { mins.z };
        let dist = pl.dist - (ox * n.x + oy * n.y + oz * n.z);
        let d1 = start.x * n.x + start.y * n.y + start.z * n.z - dist;
        let d2 = end.x * n.x + end.y * n.y + end.z * n.z - dist;
        if d2 > 0.0 {
            get_out = true;
        }
        if d1 > 0.0 {
            start_out = true;
        }
        if d1 > 0.0 && (d2 >= DIST_EPSILON || d2 >= d1) {
            return;
        }
        if d1 <= 0.0 && d2 <= 0.0 {
            continue;
        }
        if d1 > d2 {
            let mut f = (d1 - DIST_EPSILON) / (d1 - d2);
            if f < 0.0 {
                f = 0.0;
            }
            if f > enter_frac {
                enter_frac = f;
                clip = Some(*pl);
            }
        } else {
            let mut f = (d1 + DIST_EPSILON) / (d1 - d2);
            if f > 1.0 {
                f = 1.0;
            }
            if f < leave_frac {
                leave_frac = f;
            }
        }
    }
    if !start_out {
        out.start_solid = true;
        if out.entity == NO_ENTITY {
            out.entity = b.entity;
            out.contents = b.contents;
            out.surface_name = Some(b.surface_name.clone());
        }
        if !get_out {
            out.all_solid = true;
            out.fraction = 0.0;
            out.contents = b.contents;
            out.entity = b.entity;
        }
        return;
    }
    if let Some(clip) = clip
        && enter_frac < leave_frac
        && enter_frac > NEVER_UPDATED
        && enter_frac < out.fraction
    {
        out.fraction = if enter_frac < 0.0 { 0.0 } else { enter_frac };
        out.plane.normal = clip.normal;
        out.plane.dist = clip.dist;
        out.contents = b.contents;
        out.surface_name = Some(b.surface_name.clone());
        out.entity = b.entity;
    }
}
