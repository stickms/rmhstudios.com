//! `sim/__fixtures__/box-world.ts`: convex brushes traced as CM_ClipBoxToBrush does. The movement,
//! weapon and match tests run in it, here and in the crates that build on this one.

use crate::collision::{BrushModelState, CollisionWorld, MapWorld, TraceFilter};
use crate::constants::{CONTENTS_SOLID, CONTENTS_WATER};
use crate::game::v::js;
use crate::game::v::{QAngle, Vec3, vec3};
use crate::types::{NO_ENTITY, TraceResult, WORLD_ENTITY};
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
    let p = |x, y, z, dist| BrushPlane { normal: vec3(x, y, z), dist };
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
    brush.planes.push(BrushPlane { normal: n, dist: n.x * x0 + n.z * z0 });
    brush
}

/// A water volume: CONTENTS_WATER, not solid to players.
pub fn water_brush(mins: Vec3, maxs: Vec3) -> Brush {
    Brush { contents: CONTENTS_WATER, surface_name: "water".into(), ..box_brush(mins, maxs) }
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
            if b.maxs.x < lox || b.mins.x > hix || b.maxs.y < loy || b.mins.y > hiy || b.maxs.z < loz || b.mins.z > hiz
            {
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
        out.end_pos =
            vec3(start.x + (end.x - start.x) * f, start.y + (end.y - start.y) * f, start.z + (end.z - start.z) * f);
    }

    fn trace_line(&self, start: Vec3, end: Vec3, mask: u32, filter: Option<TraceFilter<'_>>, out: &mut TraceResult) {
        self.trace_hull(start, end, Vec3::ZERO, Vec3::ZERO, mask, filter, out);
    }

    fn point_contents(&self, p: Vec3) -> u32 {
        let mut contents = 0;
        for b in &self.brushes {
            let outside =
                b.planes.iter().any(|pl| p.x * pl.normal.x + p.y * pl.normal.y + p.z * pl.normal.z - pl.dist > 0.0);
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

struct BoxModel {
    mins: Vec3,
    maxs: Vec3,
    origin: Vec3,
    solid: bool,
    contents: Option<u32>,
    entity: i32,
}

/// Still box brushes and box-shaped brush models that the game moves (turning is ignored): a map for the tests,
/// the same as `traces/brush-world.ts`.
pub struct BrushWorld {
    still: BoxWorld,
    models: Vec<BoxModel>,
}

impl BrushWorld {
    /// `models` are the bounds of models 1 and up; model 0 is the world.
    pub fn new(brushes: Vec<Brush>, models: &[(Vec3, Vec3)]) -> Self {
        let model = |&(mins, maxs): &(Vec3, Vec3)| BoxModel {
            mins,
            maxs,
            origin: Vec3::ZERO,
            solid: true,
            contents: None,
            entity: 0,
        };
        let world = (Vec3::ZERO, Vec3::ZERO);
        Self { still: BoxWorld::new(brushes), models: std::iter::once(&world).chain(models).map(model).collect() }
    }

    fn bounds(&self, i: usize) -> (Vec3, Vec3) {
        let m = &self.models[i];
        (m.origin + m.mins, m.origin + m.maxs)
    }
}

impl CollisionWorld for BrushWorld {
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
        self.still.trace_hull(start, end, mins, maxs, mask, filter, out);
        for i in 1..self.models.len() {
            if out.all_solid {
                break;
            }
            let m = &self.models[i];
            let contents = m.contents.unwrap_or(1);
            if !m.solid || contents & mask == 0 || filter.is_some_and(|f| !f(m.entity, mask)) {
                continue;
            }
            let (a, b) = self.bounds(i);
            let mut brush = box_brush(a, b);
            brush.contents = contents;
            let mut t = TraceResult::default();
            BoxWorld::new(vec![brush]).trace_hull(start, end, mins, maxs, mask, None, &mut t);
            out.start_solid |= t.start_solid;
            out.all_solid |= t.all_solid;
            if t.fraction < out.fraction || t.all_solid {
                out.fraction = t.fraction;
                out.entity = m.entity;
                out.contents = t.contents;
                out.plane = t.plane;
                out.end_pos = t.end_pos;
            }
        }
    }

    fn trace_line(&self, start: Vec3, end: Vec3, mask: u32, filter: Option<TraceFilter<'_>>, out: &mut TraceResult) {
        self.trace_hull(start, end, Vec3::ZERO, Vec3::ZERO, mask, filter, out);
    }

    fn point_contents(&self, point: Vec3) -> u32 {
        (1..self.models.len()).fold(self.still.point_contents(point), |c, i| {
            if self.models[i].solid && self.point_in_model(i, point) {
                c | self.models[i].contents.unwrap_or(1)
            } else {
                c
            }
        })
    }
}

impl MapWorld for BrushWorld {
    fn model_count(&self) -> usize {
        self.models.len()
    }
    fn set_model_transform(&mut self, model: usize, origin: Vec3, _: QAngle) {
        self.models[model].origin = origin;
    }
    fn model_transform(&self, model: usize) -> (Vec3, QAngle) {
        (self.models[model].origin, Vec3::ZERO)
    }
    fn set_model_solid(&mut self, model: usize, solid: bool) {
        self.models[model].solid = solid;
    }
    fn is_model_solid(&self, model: usize) -> bool {
        self.models[model].solid
    }
    fn set_model_contents(&mut self, model: usize, contents: Option<u32>) {
        self.models[model].contents = contents;
    }
    fn set_model_entity(&mut self, model: usize, entity: i32) {
        self.models[model].entity = entity;
    }
    fn point_in_model(&self, model: usize, p: Vec3) -> bool {
        let (a, b) = self.bounds(model);
        (0..3).all(|i| p.get(i) >= a.get(i) && p.get(i) <= b.get(i))
    }
    fn box_touches_model(&self, model: usize, mins: Vec3, maxs: Vec3) -> bool {
        let (a, b) = self.bounds(model);
        (0..3).all(|i| mins.get(i) < b.get(i) && maxs.get(i) > a.get(i))
    }
    fn model_bounds(&self, model: usize) -> (Vec3, Vec3) {
        (self.models[model].mins, self.models[model].maxs)
    }
    fn capture_model_state(&self) -> BrushModelState {
        BrushModelState {
            origin: self.models.iter().map(|m| m.origin).collect(),
            angles: vec![Vec3::ZERO; self.models.len()],
            solid: self.models.iter().map(|m| m.solid).collect(),
            contents: self.models.iter().map(|m| m.contents).collect(),
            entity: self.models.iter().map(|m| m.entity).collect(),
        }
    }
    fn restore_model_state(&mut self, state: &BrushModelState) -> bool {
        if state.origin.len() != self.models.len() {
            return false;
        }
        for (i, m) in self.models.iter_mut().enumerate() {
            (m.origin, m.solid, m.contents, m.entity) =
                (state.origin[i], state.solid[i], state.contents[i], state.entity[i]);
        }
        true
    }
}
