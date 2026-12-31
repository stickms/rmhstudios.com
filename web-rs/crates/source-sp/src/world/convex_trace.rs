//! `world/convex-trace.ts`: a swept box against a convex plane set (CM_ClipBoxToBrush) and against a box.
//! `out` changes only on a hit nearer than `out.fraction`.

use source_formats::math::Vec3;
use source_sim::collision::convex::PlaneSet;
use source_sim::types::TraceResult;
use std::sync::Arc;

const DIST_EPSILON: f64 = 0.03125;

/// One sweep: from, to, and the box.
#[derive(Clone, Copy, Debug)]
pub struct Sweep {
    pub start: Vec3,
    pub end: Vec3,
    pub mins: Vec3,
    pub maxs: Vec3,
}

/// True when `out` changed.
pub fn clip_box_to_plane_set(
    set: &PlaneSet,
    s: &Sweep,
    entity: i32,
    contents: u32,
    surface_name: Option<&Arc<str>>,
    out: &mut TraceResult,
) -> bool {
    let is_point = s.mins.is_zero() && s.maxs.is_zero();
    let mut enter_frac = -1.0;
    let mut leave_frac = 1.0;
    let mut start_out = false;
    let mut get_out = false;
    let mut hit = None;
    for (p, &bevel) in set.planes.iter().zip(&set.bevel) {
        if is_point && bevel {
            continue;
        }
        let [nx, ny, nz, mut dist] = *p;
        if !is_point {
            // Push the plane out by the corner that leads along the normal.
            let ox = if nx < 0.0 { s.maxs.x } else { s.mins.x };
            let oy = if ny < 0.0 { s.maxs.y } else { s.mins.y };
            let oz = if nz < 0.0 { s.maxs.z } else { s.mins.z };
            dist -= nx * ox + ny * oy + nz * oz;
        }
        let d1 = s.start.x * nx + s.start.y * ny + s.start.z * nz - dist;
        let d2 = s.end.x * nx + s.end.y * ny + s.end.z * nz - dist;
        if d2 > 0.0 {
            get_out = true;
        }
        if d1 > 0.0 {
            start_out = true;
        }
        if d1 > 0.0 && (d2 >= DIST_EPSILON || d2 >= d1) {
            return false;
        }
        if d1 <= 0.0 && d2 <= 0.0 {
            continue;
        }
        if d1 > d2 {
            let f = (d1 - DIST_EPSILON) / (d1 - d2);
            if f > enter_frac {
                enter_frac = f;
                hit = Some(p);
            }
        } else {
            let f = (d1 + DIST_EPSILON) / (d1 - d2);
            if f < leave_frac {
                leave_frac = f;
            }
        }
    }
    if !start_out {
        inside(s, get_out, entity, contents, out);
        return true;
    }
    if let Some(p) = hit
        && enters(enter_frac, leave_frac, out.fraction)
    {
        land(s, enter_frac, entity, contents, out);
        out.plane.normal = Vec3::new(p[0], p[1], p[2]);
        out.plane.dist = p[3];
        out.surface_name = surface_name.cloned();
        return true;
    }
    false
}

fn enters(enter: f64, leave: f64, fraction: f64) -> bool {
    enter < leave && enter > -1.0 && enter < fraction
}

fn inside(s: &Sweep, get_out: bool, entity: i32, contents: u32, out: &mut TraceResult) {
    out.start_solid = true;
    if !get_out {
        out.all_solid = true;
    }
    out.fraction = 0.0;
    out.entity = entity;
    out.contents = contents;
    out.end_pos = s.start;
}

fn land(s: &Sweep, enter: f64, entity: i32, contents: u32, out: &mut TraceResult) {
    let f = if enter < 0.0 { 0.0 } else { enter };
    out.fraction = f;
    out.end_pos = s.start.lerp(s.end, f);
    out.entity = entity;
    out.contents = contents;
    out.surface_flags = 0;
    out.hit_group = 0;
}

/// The box `bmin..bmax`, grown by the hull. True when `out` changed.
pub fn clip_box_to_aabb(
    bmin: Vec3,
    bmax: Vec3,
    s: &Sweep,
    entity: i32,
    contents: u32,
    out: &mut TraceResult,
) -> bool {
    let lo = bmin - s.maxs;
    let hi = bmax - s.mins;
    let mut enter_frac = -1.0;
    let mut leave_frac = 1.0;
    let mut start_out = false;
    let mut get_out = false;
    let mut hit = None;
    for plane in 0..6 {
        let axis = plane >> 1;
        let positive = plane & 1 == 0;
        let (d1, d2) = if positive {
            (s.start.get(axis) - hi.get(axis), s.end.get(axis) - hi.get(axis))
        } else {
            (lo.get(axis) - s.start.get(axis), lo.get(axis) - s.end.get(axis))
        };
        if d2 > 0.0 {
            get_out = true;
        }
        if d1 > 0.0 {
            start_out = true;
        }
        if d1 > 0.0 && (d2 >= DIST_EPSILON || d2 >= d1) {
            return false;
        }
        if d1 <= 0.0 && d2 <= 0.0 {
            continue;
        }
        if d1 > d2 {
            let f = (d1 - DIST_EPSILON) / (d1 - d2);
            if f > enter_frac {
                enter_frac = f;
                hit = Some((axis, positive));
            }
        } else {
            let f = (d1 + DIST_EPSILON) / (d1 - d2);
            if f < leave_frac {
                leave_frac = f;
            }
        }
    }
    if !start_out {
        inside(s, get_out, entity, contents, out);
        return true;
    }
    if let Some((axis, positive)) = hit
        && enters(enter_frac, leave_frac, out.fraction)
    {
        land(s, enter_frac, entity, contents, out);
        out.plane.normal = Vec3::ZERO;
        out.plane.normal.set(axis, if positive { 1.0 } else { -1.0 });
        out.plane.dist = if positive { hi.get(axis) } else { -lo.get(axis) };
        out.surface_name = None;
        return true;
    }
    false
}
