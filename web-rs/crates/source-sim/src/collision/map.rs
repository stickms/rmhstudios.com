//! The map as a collision world (world/map-collision.ts).
//!
//! - Brushes: the BSP box trace. Walk the node tree splitting the swept box at each plane (CM_RecursiveHullCheck), and
//!   in each leaf clip the box against every brush through its sides (CM_ClipBoxToBrush), keeping the trace
//!   DIST_EPSILON off the surface.
//! - Displacements: swept box against triangle (CDispCollTree::SweepAABBTriIntersect), one-sided, over a BVH.
//! - Static props: convex hulls turned into plane sets with bevels, traced like brushes, over a BVH.
//! - Brush entity models: their own subtrees, traced in model space at their origin and angles; solidity and contents
//!   are set per model.
//!
//! Tracing takes `&self`. The one thing it writes, which brushes and convexes this trace has seen, is taken out of a
//! pool for the length of the call, so a filter may trace from inside a trace.

use super::bvh::AabbBvh;
use super::convex::{ConvexHull, box_points, convex_hull, hull_planes};
use super::{BrushModelState, CollisionWorld, MapWorld, TraceFilter};
use crate::constants::CONTENTS_SOLID;
use crate::types::{NO_ENTITY, TracePlane, TraceResult, WORLD_ENTITY};
use source_formats::bsp::{BspFile, DISP_SURF_NOHULL_COLL, DISP_SURF_NORAY_COLL};
use source_formats::displacement::{DisplacementSurface, build_displacements};
use source_formats::keyvalues::BspEntity;
use source_formats::math::{QAngle, Vec3, js, vec3};
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

mod disp;
use disp::Displacements;

/// DIST_EPSILON: traces stop 1/32 unit short of surfaces.
pub const DIST_EPSILON: f64 = 0.03125;
const NEVER_UPDATED: f64 = -9999.0;

pub const SOLID_NONE: i32 = 0;
pub const SOLID_BSP: i32 = 1;
pub const SOLID_BBOX: i32 = 2;
pub const SOLID_OBB: i32 = 3;
pub const SOLID_VPHYSICS: i32 = 6;

/// Brush entity classes that are solid by default. Every other one (triggers, respawn rooms, capture zones and so on)
/// is not.
const SOLID_BRUSH_CLASSES: [&str; 25] = [
    "func_door",
    "func_door_rotating",
    "func_brush",
    "func_wall",
    "func_wall_toggle",
    "func_breakable",
    "func_breakable_surf",
    "func_movelinear",
    "func_tracktrain",
    "func_tanktrain",
    "func_train",
    "func_rotating",
    "func_button",
    "func_rot_button",
    "func_physbox",
    "func_physbox_multiplayer",
    "func_plat",
    "func_platrot",
    "func_conveyor",
    "func_lod",
    "func_forcefield",
    "func_respawnroomvisualizer",
    "func_reflective_glass",
    "func_monitor",
    "func_pushable",
];

/// Row-major 3x3.
type Matrix = [f64; 9];
const IDENTITY: Matrix = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

/// AngleMatrix: the columns are forward, left and up.
pub fn angle_matrix(a: QAngle) -> [f64; 9] {
    let d = std::f64::consts::PI / 180.0;
    let sy = js::sin(a.y * d);
    let cy = js::cos(a.y * d);
    let sp = js::sin(a.x * d);
    let cp = js::cos(a.x * d);
    let sr = js::sin(a.z * d);
    let cr = js::cos(a.z * d);
    [
        cp * cy,
        sr * sp * cy + cr * -sy,
        cr * sp * cy + -sr * -sy,
        cp * sy,
        sr * sp * sy + cr * cy,
        cr * sp * sy + -sr * cy,
        -sp,
        sr * cp,
        cr * cp,
    ]
}

/// How to build a [`MapCollision`].
pub struct MapCollisionOptions {
    /// Displacements already built (shared with the renderer); built from the map when `None`.
    pub displacements: Option<Vec<Option<DisplacementSurface>>>,
    /// Place brush entities from the entity lump: origin from "origin", solidity from the class (func_brush "Solidity"
    /// 1 is never solid), respawn room visualizers inert until the game gives them a team. Angles are not applied.
    pub place_brush_entities: bool,
}

impl Default for MapCollisionOptions {
    fn default() -> Self {
        MapCollisionOptions { displacements: None, place_brush_entities: true }
    }
}

/// How a static prop is added.
#[derive(Clone, Debug, Default)]
pub struct StaticPropOptions {
    /// The box for SOLID_BBOX (the model's hull_min and hull_max), and the fallback when the hulls are empty.
    pub mins: Option<Vec3>,
    pub maxs: Option<Vec3>,
    /// The contents the prop reports (CONTENTS_SOLID when `None`).
    pub contents: Option<u32>,
    /// The surface name reported on hits (the model's $surfaceprop).
    pub surface_name: Option<String>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Plane {
    n: [f64; 3],
    d: f64,
    /// 0 to 2 for an axial plane, 3 for any other.
    axis: usize,
}

#[derive(Clone, Debug)]
struct BrushModel {
    head: i32,
    /// dmodel_t's own bounds.
    mins: Vec3,
    maxs: Vec3,
    local: [f64; 6],
    world: [f64; 6],
    origin: Vec3,
    angles: QAngle,
    matrix: Matrix,
    rotated: bool,
    solid: bool,
    /// −1 for the brushes' own contents.
    contents: i32,
    entity: i32,
    brushes: OnceCell<Vec<usize>>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Brush {
    first: usize,
    count: usize,
    contents: i32,
}

#[derive(Clone, Copy, Debug)]
struct Convex {
    first: usize,
    count: usize,
    owner: usize,
    bounds: [f64; 6],
}

#[derive(Default)]
struct Props {
    planes: Vec<[f64; 4]>,
    bevel: Vec<bool>,
    convexes: Vec<Convex>,
    contents: Vec<u32>,
    surface: Vec<Option<Arc<str>>>,
    bvh: OnceCell<AabbBvh>,
    /// Hulls by the bits of their points.
    hulls: HashMap<Vec<u64>, Option<ConvexHull>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum SurfKind {
    #[default]
    None,
    BrushSide,
    Prop,
    Disp,
}

/// Which brushes and convexes a trace has already clipped against.
#[derive(Default)]
struct Seen {
    count: u64,
    brush: Vec<u64>,
    convex: Vec<u64>,
}

/// One trace's state, in the current frame (the world's, or a model's own).
struct Trace {
    s: [f64; 3],
    e: [f64; 3],
    ext: [f64; 3],
    is_point: bool,
    mask: u32,
    contents_override: i32,
    fraction: f64,
    start_solid: bool,
    all_solid: bool,
    normal: [f64; 3],
    dist: f64,
    contents: i32,
    kind: SurfKind,
    index: usize,
    entity: i32,
    seen: Seen,
}

impl Trace {
    fn set_frame(&mut self, s: [f64; 3], e: [f64; 3], ext: [f64; 3]) {
        self.s = s;
        self.e = e;
        self.ext = ext;
    }

    /// CM_ClipBoxToBrush over a plane set (brush sides or a prop hull). `surface` `None` means the index of the plane.
    #[allow(clippy::too_many_arguments)]
    fn clip_convex(
        &mut self,
        planes: &[[f64; 4]],
        bevel: &[bool],
        first: usize,
        count: usize,
        contents: i32,
        kind: SurfKind,
        surface: Option<usize>,
    ) {
        if count == 0 {
            return;
        }
        let mut enterfrac = NEVER_UPDATED;
        let mut leavefrac = 1.0;
        let mut clip = 0;
        let mut getout = false;
        let mut startout = false;
        let [sx, sy, sz] = self.s;
        let [ex, ey, ez] = self.e;
        let [hx, hy, hz] = self.ext;
        for i in first..first + count {
            let [nx, ny, nz, d] = planes[i];
            let dist = if self.is_point {
                // Bevel planes only exist for box sweeps.
                if bevel[i] {
                    continue;
                }
                d
            } else {
                // Push the plane out by the box's support distance.
                d + (nx * hx).abs() + (ny * hy).abs() + (nz * hz).abs()
            };
            let d1 = nx * sx + ny * sy + nz * sz - dist;
            let d2 = nx * ex + ny * ey + nz * ez - dist;
            if d1 > 0.0 {
                startout = true;
                if d2 > 0.0 {
                    return; // completely in front of this face
                }
            } else {
                if d2 <= 0.0 {
                    continue; // does not cross the plane
                }
                getout = true;
            }
            if d1 > d2 {
                // Enter.
                let mut f = d1 - DIST_EPSILON;
                if f < 0.0 {
                    f = 0.0;
                }
                f /= d1 - d2;
                if f > enterfrac {
                    enterfrac = f;
                    clip = i;
                }
            } else {
                // Leave.
                let f = (d1 + DIST_EPSILON) / (d1 - d2);
                if f < leavefrac {
                    leavefrac = f;
                }
            }
        }

        if !startout {
            // The start was inside the brush.
            self.start_solid = true;
            self.contents = contents;
            if !getout {
                self.all_solid = true;
                self.fraction = 0.0;
            }
            return;
        }
        if enterfrac < leavefrac && enterfrac > NEVER_UPDATED && enterfrac < self.fraction {
            if enterfrac < 0.0 {
                enterfrac = 0.0;
            }
            let p = planes[clip];
            self.fraction = enterfrac;
            self.normal = [p[0], p[1], p[2]];
            self.dist = p[3];
            self.contents = contents;
            self.kind = kind;
            self.index = surface.unwrap_or(clip);
            self.entity = NO_ENTITY; // resolved by the caller
        }
    }
}

/// The map's collision: see the module's words.
pub struct MapCollision {
    planes: Vec<Plane>,
    node_plane: Vec<usize>,
    node_children: Vec<i32>,
    /// First and count into `leaf_brushes`.
    leafs: Vec<(usize, usize)>,
    leaf_brushes: Vec<usize>,
    brushes: Vec<Brush>,
    side_planes: Vec<[f64; 4]>,
    side_bevel: Vec<bool>,
    side_tex_info: Vec<i16>,
    /// SURF_* flags and material name of each texinfo.
    tex_info: Vec<(u32, Option<Arc<str>>)>,
    models: Vec<BrushModel>,
    displacements: Displacements,
    props: Props,
    seen: RefCell<Vec<Seen>>,
}

fn arr(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

impl MapCollision {
    pub fn new(bsp: &BspFile, options: MapCollisionOptions) -> Self {
        let planes: Vec<Plane> = (0..bsp.planes.count)
            .map(|i| {
                let n: [f64; 3] = std::array::from_fn(|k| bsp.planes.normal[i * 3 + k] as f64);
                // Trust the axial type only when the normal really is axial.
                let t = bsp.planes.kind[i];
                let axis = match t {
                    0..=2 if n[t as usize] == 1.0 => t as usize,
                    _ => 3,
                };
                Plane { n, d: bsp.planes.dist[i] as f64, axis }
            })
            .collect();
        let brushes = (0..bsp.brushes.count)
            .map(|i| Brush {
                first: bsp.brushes.first_side[i] as usize,
                count: bsp.brushes.num_sides[i].max(0) as usize,
                contents: bsp.brushes.contents[i],
            })
            .collect();
        let sides = bsp.brush_sides.count;
        let mut side_planes = Vec::with_capacity(sides);
        let mut side_bevel = Vec::with_capacity(sides);
        for s in 0..sides {
            let p = planes[bsp.brush_sides.plane_num[s] as usize];
            side_planes.push([p.n[0], p.n[1], p.n[2], p.d]);
            side_bevel.push(bsp.brush_sides.bevel[s] != 0);
        }
        let tex_info = bsp
            .tex_info
            .iter()
            .map(|t| {
                let name = usize::try_from(t.tex_data).ok().and_then(|i| bsp.tex_data.get(i));
                (t.flags as u32, name.filter(|d| !d.name.is_empty()).map(|d| Arc::from(d.name.as_str())))
            })
            .collect();

        let models = bsp
            .models
            .iter()
            .map(|md| BrushModel {
                head: md.head_node,
                mins: md.mins,
                maxs: md.maxs,
                // Grown by 1 unit: dmodel_t bounds are rounded and do not include bevels.
                local: [
                    md.mins.x - 1.0,
                    md.mins.y - 1.0,
                    md.mins.z - 1.0,
                    md.maxs.x + 1.0,
                    md.maxs.y + 1.0,
                    md.maxs.z + 1.0,
                ],
                world: [0.0; 6],
                origin: Vec3::ZERO,
                angles: Vec3::ZERO,
                matrix: IDENTITY,
                rotated: false,
                solid: true,
                contents: -1,
                entity: WORLD_ENTITY,
                brushes: OnceCell::new(),
            })
            .collect();

        let surfaces = options.displacements.unwrap_or_else(|| build_displacements(bsp));
        let mut map = MapCollision {
            planes,
            node_plane: bsp.nodes.plane_num.iter().map(|&p| p as usize).collect(),
            node_children: bsp.nodes.children.clone(),
            leafs: (0..bsp.leafs.count)
                .map(|i| (bsp.leafs.first_leaf_brush[i] as usize, bsp.leafs.num_leaf_brushes[i] as usize))
                .collect(),
            leaf_brushes: bsp.leaf_brushes.iter().map(|&b| b as usize).collect(),
            brushes,
            side_planes,
            side_bevel,
            side_tex_info: bsp.brush_sides.tex_info.clone(),
            tex_info,
            models,
            displacements: Displacements::new(surfaces),
            props: Props::default(),
            seen: RefCell::new(Vec::new()),
        };
        for m in &mut map.models {
            update_model_bounds(m);
        }
        if options.place_brush_entities {
            map.place_brush_entities(&bsp.entities);
        }
        map
    }

    /// The displacement surfaces used for collision (`None` where a base face was malformed).
    pub fn displacements(&self) -> &[Option<DisplacementSurface>] {
        &self.displacements.surfaces
    }

    fn place_brush_entities(&mut self, entities: &[BspEntity]) {
        for e in entities {
            let Some(m) = brush_model_index(e) else { continue };
            if m == 0 || m >= self.models.len() {
                continue;
            }
            let cls = e.classname().to_lowercase();
            if let Some(o) = e.get("origin") {
                self.set_model_transform(m, parse_vec3(o), Vec3::ZERO);
            }
            let mut solid = SOLID_BRUSH_CLASSES.contains(&cls.as_str());
            if cls == "func_brush" && e.get("Solidity") == Some("1") {
                solid = false;
            }
            self.models[m].solid = solid;
            if cls == "func_respawnroomvisualizer" {
                self.models[m].contents = 0;
            }
        }
    }

    /// Adds a static prop. `hulls` are convex vertex sets in model space (xyz triples, as PHY convexes give them).
    /// SOLID_VPHYSICS uses them, SOLID_BBOX uses `mins` and `maxs` as an oriented box, SOLID_NONE adds nothing.
    /// Returns the prop's index, or `None` when nothing was added.
    pub fn add_static_prop(
        &mut self,
        hulls: Option<&[Vec<f64>]>,
        origin: Vec3,
        angles: QAngle,
        solid_type: i32,
        options: &StaticPropOptions,
    ) -> Option<usize> {
        if solid_type == SOLID_NONE {
            return None;
        }
        let mut sets: Vec<Vec<f64>> = Vec::new();
        if solid_type != SOLID_BBOX {
            sets.extend(hulls.unwrap_or_default().iter().filter(|h| h.len() >= 12).cloned());
        }
        if sets.is_empty()
            && let (Some(mins), Some(maxs)) = (options.mins, options.maxs)
        {
            sets.push(box_points(mins, maxs));
        }
        if sets.is_empty() {
            return None;
        }

        let props = &mut self.props;
        let prop = props.contents.len();
        props.contents.push(options.contents.unwrap_or(CONTENTS_SOLID));
        props.surface.push(options.surface_name.as_deref().filter(|n| !n.is_empty()).map(Arc::from));
        let r = angle_matrix(angles);
        let mut added = 0;
        for set in &sets {
            let key = set.iter().map(|v| v.to_bits()).collect();
            let Some(hull) = props.hulls.entry(key).or_insert_with(|| convex_hull(set)) else { continue };
            // The hull to world space. Planes and bevels are made there, so the axial bevels are world-axial.
            let mut wp = vec![0.0; hull.points.len()];
            for (w, p) in wp.as_chunks_mut::<3>().0.iter_mut().zip(hull.points.as_chunks::<3>().0) {
                let (x, y, z) = (p[0], p[1], p[2]);
                w[0] = r[0] * x + r[1] * y + r[2] * z + origin.x;
                w[1] = r[3] * x + r[4] * y + r[5] * z + origin.y;
                w[2] = r[6] * x + r[7] * y + r[8] * z + origin.z;
            }
            let ps = hull_planes(&ConvexHull { points: wp.clone(), triangles: hull.triangles.clone() });
            let mut bounds =
                [f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
            for p in wp.as_chunks::<3>().0 {
                for k in 0..3 {
                    if p[k] < bounds[k] {
                        bounds[k] = p[k];
                    }
                    if p[k] > bounds[3 + k] {
                        bounds[3 + k] = p[k];
                    }
                }
            }
            props.convexes.push(Convex { first: props.planes.len(), count: ps.planes.len(), owner: prop, bounds });
            props.planes.extend_from_slice(&ps.planes);
            props.bevel.extend_from_slice(&ps.bevel);
            added += 1;
        }
        if added == 0 {
            props.contents.pop();
            props.surface.pop();
            return None;
        }
        props.bvh = OnceCell::new();
        Some(prop)
    }

    /// The number of static props added.
    pub fn static_prop_count(&self) -> usize {
        self.props.contents.len()
    }

    fn prop_bvh(&self) -> &AabbBvh {
        self.props.bvh.get_or_init(|| {
            let mins: Vec<[f64; 3]> =
                self.props.convexes.iter().map(|c| std::array::from_fn(|k| c.bounds[k] - 1.0)).collect();
            let maxs: Vec<[f64; 3]> =
                self.props.convexes.iter().map(|c| std::array::from_fn(|k| c.bounds[3 + k] + 1.0)).collect();
            AabbBvh::new(&mins, &maxs, 2)
        })
    }

    /// The brushes of a model, each once, in order.
    pub fn model_brushes(&self, model: usize) -> &[usize] {
        let Some(m) = self.models.get(model) else { return &[] };
        m.brushes.get_or_init(|| {
            let mut out = Vec::new();
            let mut stack = vec![m.head];
            while let Some(n) = stack.pop() {
                if n < 0 {
                    let (first, count) = self.leafs[(-1 - n) as usize];
                    out.extend_from_slice(&self.leaf_brushes[first..first + count]);
                } else {
                    let n = n as usize;
                    stack.push(self.node_children[n * 2]);
                    stack.push(self.node_children[n * 2 + 1]);
                }
            }
            out.sort_unstable();
            out.dedup();
            out
        })
    }

    fn start_trace(&self, mask: u32, ext: [f64; 3]) -> Trace {
        let mut seen = self.seen.borrow_mut().pop().unwrap_or_default();
        seen.brush.resize(self.brushes.len(), 0);
        seen.convex.resize(self.props.convexes.len(), 0);
        seen.count += 1;
        Trace {
            s: [0.0; 3],
            e: [0.0; 3],
            ext: [0.0; 3],
            is_point: ext[0] < 1e-6 && ext[1] < 1e-6 && ext[2] < 1e-6,
            mask,
            contents_override: -1,
            fraction: 1.0,
            start_solid: false,
            all_solid: false,
            normal: [0.0; 3],
            dist: 0.0,
            contents: 0,
            kind: SurfKind::None,
            index: 0,
            entity: NO_ENTITY,
            seen,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trace(
        &self,
        start: Vec3,
        end: Vec3,
        offset: [f64; 3],
        ext: [f64; 3],
        mask: u32,
        filter: Option<TraceFilter<'_>>,
        out: &mut TraceResult,
    ) {
        // Centre the box (Ray_t::Init: m_Start is the box's centre, m_Extents its half size).
        let [sx, sy, sz] = arr(start);
        let [ex, ey, ez] = arr(end);
        let ws = [sx + offset[0], sy + offset[1], sz + offset[2]];
        let we = [ex + offset[0], ey + offset[1], ez + offset[2]];
        let [hx, hy, hz] = ext;
        let mut t = self.start_trace(mask, ext);

        // The world (model 0), in world space.
        if let Some(world) = self.models.first() {
            t.set_frame(ws, we, ext);
            let before = t.fraction;
            self.recursive_hull_check(&mut t, world.head, 0.0, 1.0, ws, we);
            if t.fraction < before || t.start_solid {
                t.entity = WORLD_ENTITY;
            }
        }

        // Displacements.
        if !t.all_solid && !self.displacements.is_empty() {
            self.displacements.trace(&mut t, ws, we, ext);
        }

        // Static props.
        if !t.all_solid && !self.props.convexes.is_empty() {
            let f0 = t.fraction;
            let ss = t.start_solid;
            let delta = [we[0] - ws[0], we[1] - ws[1], we[2] - ws[2]];
            self.prop_bvh().query(ws, delta, ext, |c| {
                if t.seen.convex[c] == t.seen.count {
                    return false;
                }
                t.seen.convex[c] = t.seen.count;
                let convex = self.props.convexes[c];
                let contents = self.props.contents[convex.owner];
                if contents & t.mask == 0 {
                    return false;
                }
                t.clip_convex(
                    &self.props.planes,
                    &self.props.bevel,
                    convex.first,
                    convex.count,
                    contents as i32,
                    SurfKind::Prop,
                    Some(c),
                );
                t.all_solid
            });
            if t.fraction < f0 || (t.start_solid && !ss) {
                t.entity = WORLD_ENTITY;
            }
        }

        // Brush entity models.
        if !t.all_solid {
            let min_x = js::min(ws[0], we[0]) - hx;
            let min_y = js::min(ws[1], we[1]) - hy;
            let min_z = js::min(ws[2], we[2]) - hz;
            let max_x = js::max(ws[0], we[0]) + hx;
            let max_y = js::max(ws[1], we[1]) + hy;
            let max_z = js::max(ws[2], we[2]) + hz;
            for m in 1..self.models.len() {
                if t.all_solid {
                    break;
                }
                let model = &self.models[m];
                if !model.solid {
                    continue;
                }
                let w = &model.world;
                if w[0] > max_x || w[1] > max_y || w[2] > max_z || w[3] < min_x || w[4] < min_y || w[5] < min_z {
                    continue;
                }
                let over = model.contents;
                if over >= 0 && (over as u32 & mask) == 0 {
                    continue;
                }
                if model.entity != WORLD_ENTITY
                    && let Some(f) = filter
                    && !f(model.entity, mask)
                {
                    continue;
                }
                self.trace_model_internal(&mut t, m, ws, we, ext);
            }
        }

        self.finish(t, start, end, out);
    }

    /// Traces against one brush model only, whether it is solid or not.
    #[allow(clippy::too_many_arguments)]
    pub fn trace_model(
        &self,
        model: usize,
        start: Vec3,
        end: Vec3,
        mins: Vec3,
        maxs: Vec3,
        mask: u32,
        out: &mut TraceResult,
    ) {
        let o = (mins + maxs) * 0.5;
        let h = maxs - o;
        let mut t = self.start_trace(mask, arr(h));
        let ws = arr(start + o);
        let we = arr(end + o);
        if model == 0 {
            if let Some(world) = self.models.first() {
                t.set_frame(ws, we, arr(h));
                self.recursive_hull_check(&mut t, world.head, 0.0, 1.0, ws, we);
                if t.fraction < 1.0 || t.start_solid {
                    t.entity = WORLD_ENTITY;
                }
            }
        } else if model < self.models.len() {
            self.trace_model_internal(&mut t, model, ws, we, arr(h));
        }
        self.finish(t, start, end, out);
    }

    fn trace_model_internal(&self, t: &mut Trace, m: usize, ws: [f64; 3], we: [f64; 3], ext: [f64; 3]) {
        let model = &self.models[m];
        let [ox, oy, oz] = arr(model.origin);
        let [hx, hy, hz] = ext;
        let f0 = t.fraction;
        let ss0 = t.start_solid;
        t.contents_override = model.contents;
        if !model.rotated {
            let s = [ws[0] - ox, ws[1] - oy, ws[2] - oz];
            let e = [we[0] - ox, we[1] - oy, we[2] - oz];
            t.set_frame(s, e, ext);
            self.recursive_hull_check(t, model.head, 0.0, 1.0, s, e);
            if t.fraction < f0 {
                // The plane back to the world: translate.
                t.dist += t.normal[0] * ox + t.normal[1] * oy + t.normal[2] * oz;
                t.entity = model.entity;
            }
        } else {
            // CM_TransformedBoxTrace: rotate the ray into the model's frame; the box becomes the AABB of the rotated
            // box (conservative for angles off the axes).
            let mm = &model.matrix;
            let lx0 = ws[0] - ox;
            let ly0 = ws[1] - oy;
            let lz0 = ws[2] - oz;
            let lx1 = we[0] - ox;
            let ly1 = we[1] - oy;
            let lz1 = we[2] - oz;
            // local = Mᵀ · world
            let s = [
                mm[0] * lx0 + mm[3] * ly0 + mm[6] * lz0,
                mm[1] * lx0 + mm[4] * ly0 + mm[7] * lz0,
                mm[2] * lx0 + mm[5] * ly0 + mm[8] * lz0,
            ];
            let e = [
                mm[0] * lx1 + mm[3] * ly1 + mm[6] * lz1,
                mm[1] * lx1 + mm[4] * ly1 + mm[7] * lz1,
                mm[2] * lx1 + mm[5] * ly1 + mm[8] * lz1,
            ];
            let lh = [
                mm[0].abs() * hx + mm[3].abs() * hy + mm[6].abs() * hz,
                mm[1].abs() * hx + mm[4].abs() * hy + mm[7].abs() * hz,
                mm[2].abs() * hx + mm[5].abs() * hy + mm[8].abs() * hz,
            ];
            t.set_frame(s, e, lh);
            self.recursive_hull_check(t, model.head, 0.0, 1.0, s, e);
            if t.fraction < f0 {
                let [a, b, c] = t.normal;
                let nx = mm[0] * a + mm[1] * b + mm[2] * c;
                let ny = mm[3] * a + mm[4] * b + mm[5] * c;
                let nz = mm[6] * a + mm[7] * b + mm[8] * c;
                t.normal = [nx, ny, nz];
                t.dist += nx * ox + ny * oy + nz * oz;
                t.entity = model.entity;
            }
        }
        if t.start_solid && !ss0 && t.entity == NO_ENTITY {
            t.entity = model.entity;
        }
        t.contents_override = -1;
    }

    fn finish(&self, t: Trace, start: Vec3, end: Vec3, out: &mut TraceResult) {
        let f = if t.all_solid { 0.0 } else { t.fraction };
        out.fraction = f;
        out.end_pos = if f == 1.0 {
            end
        } else {
            vec3(start.x + (end.x - start.x) * f, start.y + (end.y - start.y) * f, start.z + (end.z - start.z) * f)
        };
        out.start_solid = t.start_solid;
        out.all_solid = t.all_solid;
        out.plane = TracePlane { normal: vec3(t.normal[0], t.normal[1], t.normal[2]), dist: t.dist };
        out.contents = t.contents as u32;
        out.hit_group = 0;
        out.entity = if f < 1.0 || t.start_solid {
            if t.entity == NO_ENTITY { WORLD_ENTITY } else { t.entity }
        } else {
            NO_ENTITY
        };
        let tex = match t.kind {
            SurfKind::BrushSide => Some(self.side_tex_info[t.index] as i32),
            SurfKind::Disp => Some(self.displacements.tex_info(t.index)),
            _ => None,
        };
        let surface = tex.and_then(|i| usize::try_from(i).ok()).and_then(|i| self.tex_info.get(i));
        out.surface_flags = surface.map_or(0, |s| s.0);
        out.surface_name = match t.kind {
            SurfKind::Prop => self.props.surface[self.props.convexes[t.index].owner].clone(),
            _ => surface.and_then(|s| s.1.clone()),
        };
        self.seen.borrow_mut().push(t.seen);
    }

    /// CM_RecursiveHullCheck: splits the swept box down the tree.
    fn recursive_hull_check(&self, t: &mut Trace, num: i32, p1f: f64, p2f: f64, p1: [f64; 3], p2: [f64; 3]) {
        if t.fraction <= p1f || t.all_solid {
            return; // already hit something nearer
        }
        if num < 0 {
            self.trace_to_leaf(t, (-1 - num) as usize);
            return;
        }
        let num = num as usize;
        let pl = &self.planes[self.node_plane[num]];
        let (t1, t2, offset) = if pl.axis < 3 {
            (p1[pl.axis] - pl.d, p2[pl.axis] - pl.d, t.ext[pl.axis])
        } else {
            let [nx, ny, nz] = pl.n;
            (
                nx * p1[0] + ny * p1[1] + nz * p1[2] - pl.d,
                nx * p2[0] + ny * p2[1] + nz * p2[2] - pl.d,
                if t.is_point { 0.0 } else { (t.ext[0] * nx).abs() + (t.ext[1] * ny).abs() + (t.ext[2] * nz).abs() },
            )
        };
        let c0 = self.node_children[num * 2];
        let c1 = self.node_children[num * 2 + 1];
        if t1 >= offset && t2 >= offset {
            self.recursive_hull_check(t, c0, p1f, p2f, p1, p2);
            return;
        }
        if t1 < -offset && t2 < -offset {
            self.recursive_hull_check(t, c1, p1f, p2f, p1, p2);
            return;
        }
        // Put the cross point DIST_EPSILON on the near side.
        let (front, mut frac, mut frac2) = if t1 < t2 {
            let idist = 1.0 / (t1 - t2);
            (false, (t1 - offset - DIST_EPSILON) * idist, (t1 + offset + DIST_EPSILON) * idist)
        } else if t1 > t2 {
            let idist = 1.0 / (t1 - t2);
            (true, (t1 + offset + DIST_EPSILON) * idist, (t1 - offset - DIST_EPSILON) * idist)
        } else {
            (true, 1.0, 0.0)
        };
        frac = frac.clamp(0.0, 1.0);
        frac2 = frac2.clamp(0.0, 1.0);

        let d = [p2[0] - p1[0], p2[1] - p1[1], p2[2] - p1[2]];
        let at = |f: f64| [p1[0] + f * d[0], p1[1] + f * d[1], p1[2] + f * d[2]];
        let (near, far) = if front { (c0, c1) } else { (c1, c0) };
        let midf = p1f + (p2f - p1f) * frac;
        self.recursive_hull_check(t, near, p1f, midf, p1, at(frac));
        let midf = p1f + (p2f - p1f) * frac2;
        self.recursive_hull_check(t, far, midf, p2f, at(frac2), p2);
    }

    /// CM_TraceToLeaf: clips against each brush of the leaf once a trace.
    fn trace_to_leaf(&self, t: &mut Trace, leaf: usize) {
        let (first, count) = self.leafs[leaf];
        for &b in &self.leaf_brushes[first..first + count] {
            if t.seen.brush[b] == t.seen.count {
                continue;
            }
            t.seen.brush[b] = t.seen.count;
            let brush = self.brushes[b];
            let contents = if t.contents_override >= 0 { t.contents_override } else { brush.contents };
            if contents as u32 & t.mask == 0 {
                continue;
            }
            t.clip_convex(
                &self.side_planes,
                &self.side_bevel,
                brush.first,
                brush.count,
                contents,
                SurfKind::BrushSide,
                None,
            );
            if t.all_solid {
                return;
            }
        }
    }

    /// Whether a point (in the model's frame) is inside a brush, by its sides.
    fn point_in_brush(&self, b: usize, x: f64, y: f64, z: f64) -> bool {
        let brush = self.brushes[b];
        brush.count > 0
            && !self.side_planes[brush.first..brush.first + brush.count]
                .iter()
                .any(|p| p[0] * x + p[1] * y + p[2] * z - p[3] > 0.0)
    }

    /// The contents at a point from one model's tree: the OR of the brushes holding it.
    fn model_point_contents(&self, head: i32, x: f64, y: f64, z: f64) -> i32 {
        let mut n = head;
        while n >= 0 {
            let pl = &self.planes[self.node_plane[n as usize]];
            let d = pl.n[0] * x + pl.n[1] * y + pl.n[2] * z - pl.d;
            n = self.node_children[n as usize * 2 + if d >= 0.0 { 0 } else { 1 }];
        }
        let (first, count) = self.leafs[(-1 - n) as usize];
        let mut contents = 0;
        for &b in &self.leaf_brushes[first..first + count] {
            if self.point_in_brush(b, x, y, z) {
                contents |= self.brushes[b].contents;
            }
        }
        contents
    }

    fn to_local(model: &BrushModel, x: f64, y: f64, z: f64) -> [f64; 3] {
        let lx = x - model.origin.x;
        let ly = y - model.origin.y;
        let lz = z - model.origin.z;
        if !model.rotated {
            return [lx, ly, lz];
        }
        let m = &model.matrix;
        [m[0] * lx + m[3] * ly + m[6] * lz, m[1] * lx + m[4] * ly + m[7] * lz, m[2] * lx + m[5] * ly + m[8] * lz]
    }

    fn movable(&mut self, model: usize) -> Option<&mut BrushModel> {
        if model == 0 { None } else { self.models.get_mut(model) }
    }
}

/// Recomputes a model's bounds in the world (TransformAABB when rotated).
fn update_model_bounds(model: &mut BrushModel) {
    let l = model.local;
    let o = arr(model.origin);
    if !model.rotated {
        model.world = std::array::from_fn(|k| l[k] + o[k % 3]);
        return;
    }
    let m = &model.matrix;
    let cx = (l[0] + l[3]) * 0.5;
    let cy = (l[1] + l[4]) * 0.5;
    let cz = (l[2] + l[5]) * 0.5;
    let hx = (l[3] - l[0]) * 0.5;
    let hy = (l[4] - l[1]) * 0.5;
    let hz = (l[5] - l[2]) * 0.5;
    for r in 0..3 {
        let wc = m[r * 3] * cx + m[r * 3 + 1] * cy + m[r * 3 + 2] * cz + o[r];
        let wh = m[r * 3].abs() * hx + m[r * 3 + 1].abs() * hy + m[r * 3 + 2].abs() * hz;
        model.world[r] = wc - wh;
        model.world[3 + r] = wc + wh;
    }
}

/// `Number(word) || 0`, as BspEntity.getVec3 reads a component.
fn js_number(word: &str) -> f64 {
    let v = match word.get(..2) {
        Some("0x" | "0X") => u64::from_str_radix(&word[2..], 16).map(|v| v as f64).ok(),
        _ if word.bytes().all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b)) => word.parse().ok(),
        _ => match word {
            "Infinity" | "+Infinity" => Some(f64::INFINITY),
            "-Infinity" => Some(f64::NEG_INFINITY),
            _ => None,
        },
    };
    v.filter(|v: &f64| !v.is_nan() && *v != 0.0).unwrap_or(0.0)
}

fn parse_vec3(v: &str) -> Vec3 {
    let mut words = v.split_whitespace().map(js_number);
    let x = words.next().unwrap_or(0.0);
    let y = words.next().unwrap_or(0.0);
    let z = words.next().unwrap_or(0.0);
    vec3(x, y, z)
}

/// The N of a "*N" model key (`parseInt` of what follows the star).
fn brush_model_index(e: &BspEntity) -> Option<usize> {
    let rest = e.get("model")?.strip_prefix('*')?.trim_start();
    let rest = rest.strip_prefix('+').unwrap_or(rest);
    let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    rest[..digits].parse().ok()
}

impl CollisionWorld for MapCollision {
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
        let o = (mins + maxs) * 0.5;
        self.trace(start, end, arr(o), arr(maxs - o), mask, filter, out);
    }

    fn trace_line(&self, start: Vec3, end: Vec3, mask: u32, filter: Option<TraceFilter<'_>>, out: &mut TraceResult) {
        self.trace(start, end, [0.0; 3], [0.0; 3], mask, filter, out);
    }

    /// The world plus the solid brush models where they are.
    fn point_contents(&self, p: Vec3) -> u32 {
        let Some(world) = self.models.first() else { return 0 };
        let mut contents = self.model_point_contents(world.head, p.x, p.y, p.z);
        for model in self.models.iter().skip(1) {
            if !model.solid {
                continue;
            }
            let w = &model.world;
            if p.x < w[0] || p.y < w[1] || p.z < w[2] || p.x > w[3] || p.y > w[4] || p.z > w[5] {
                continue;
            }
            let [x, y, z] = Self::to_local(model, p.x, p.y, p.z);
            let c = self.model_point_contents(model.head, x, y, z);
            if c != 0 {
                contents |= if model.contents >= 0 { model.contents } else { c };
            }
        }
        contents as u32
    }
}

impl MapWorld for MapCollision {
    fn model_count(&self) -> usize {
        self.models.len()
    }

    /// Moves and turns a brush model. Model 0 is the static world.
    fn set_model_transform(&mut self, model: usize, origin: Vec3, angles: QAngle) {
        let Some(m) = self.movable(model) else { return };
        m.origin = origin;
        m.angles = angles;
        m.rotated = angles.x != 0.0 || angles.y != 0.0 || angles.z != 0.0;
        m.matrix = if m.rotated { angle_matrix(angles) } else { IDENTITY };
        update_model_bounds(m);
    }

    fn model_transform(&self, model: usize) -> (Vec3, QAngle) {
        self.models.get(model).map_or((Vec3::ZERO, Vec3::ZERO), |m| (m.origin, m.angles))
    }

    fn set_model_solid(&mut self, model: usize, solid: bool) {
        if let Some(m) = self.movable(model) {
            m.solid = solid;
        }
    }

    fn is_model_solid(&self, model: usize) -> bool {
        self.models.get(model).is_some_and(|m| m.solid)
    }

    fn set_model_contents(&mut self, model: usize, contents: Option<u32>) {
        if let Some(m) = self.movable(model) {
            m.contents = contents.map_or(-1, |c| c as i32);
        }
    }

    fn set_model_entity(&mut self, model: usize, entity: i32) {
        if let Some(m) = self.movable(model) {
            m.entity = entity;
        }
    }

    /// Whether the point is inside any brush of the model where it is. Solidity does not matter.
    fn point_in_model(&self, model: usize, p: Vec3) -> bool {
        let Some(m) = self.models.get(model) else { return false };
        let [x, y, z] = Self::to_local(m, p.x, p.y, p.z);
        self.model_brushes(model).iter().any(|&b| self.point_in_brush(b, x, y, z))
    }

    /// Whether the world box touches any brush of the model (a trigger is the union of its brushes). For a rotated
    /// model the box is taken as the AABB of its rotation into model space. Solidity does not matter.
    fn box_touches_model(&self, model: usize, mins: Vec3, maxs: Vec3) -> bool {
        let Some(m) = self.models.get(model) else { return false };
        let w = &m.world;
        if mins.x > w[3] || mins.y > w[4] || mins.z > w[5] || maxs.x < w[0] || maxs.y < w[1] || maxs.z < w[2] {
            return false;
        }
        let mut hx = (maxs.x - mins.x) * 0.5;
        let mut hy = (maxs.y - mins.y) * 0.5;
        let mut hz = (maxs.z - mins.z) * 0.5;
        let [cx, cy, cz] = Self::to_local(m, (mins.x + maxs.x) * 0.5, (mins.y + maxs.y) * 0.5, (mins.z + maxs.z) * 0.5);
        if m.rotated {
            let r = &m.matrix;
            let lx = r[0].abs() * hx + r[3].abs() * hy + r[6].abs() * hz;
            let ly = r[1].abs() * hx + r[4].abs() * hy + r[7].abs() * hz;
            let lz = r[2].abs() * hx + r[5].abs() * hy + r[8].abs() * hz;
            (hx, hy, hz) = (lx, ly, lz);
        }
        self.model_brushes(model).iter().any(|&b| {
            let brush = self.brushes[b];
            // Every side must overlap; touching counts as outside.
            brush.count > 0
                && self.side_planes[brush.first..brush.first + brush.count].iter().all(|p| {
                    let [nx, ny, nz, d] = *p;
                    nx * cx + ny * cy + nz * cz - d - (nx.abs() * hx + ny.abs() * hy + nz.abs() * hz) < 0.0
                })
        })
    }

    /// The model's own bounds (dmodel_t mins and maxs).
    fn model_bounds(&self, model: usize) -> (Vec3, Vec3) {
        self.models.get(model).map_or((Vec3::ZERO, Vec3::ZERO), |m| (m.mins, m.maxs))
    }

    fn capture_model_state(&self) -> BrushModelState {
        BrushModelState {
            origin: self.models.iter().map(|m| m.origin).collect(),
            angles: self.models.iter().map(|m| m.angles).collect(),
            solid: self.models.iter().map(|m| m.solid).collect(),
            contents: self.models.iter().map(|m| (m.contents != -1).then_some(m.contents as u32)).collect(),
            entity: self.models.iter().map(|m| m.entity).collect(),
        }
    }

    fn restore_model_state(&mut self, s: &BrushModelState) -> bool {
        let n = self.models.len();
        if [s.origin.len(), s.angles.len(), s.solid.len(), s.contents.len(), s.entity.len()] != [n; 5] {
            return false;
        }
        for (i, m) in self.models.iter_mut().enumerate() {
            m.origin = s.origin[i];
            m.angles = s.angles[i];
            m.rotated = m.angles.x != 0.0 || m.angles.y != 0.0 || m.angles.z != 0.0;
            m.matrix = if m.rotated { angle_matrix(m.angles) } else { IDENTITY };
            m.solid = s.solid[i];
            m.contents = s.contents[i].map_or(-1, |c| c as i32);
            m.entity = s.entity[i];
            update_model_bounds(m);
        }
        true
    }
}
