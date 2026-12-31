//! `physics/physics-world.ts`: the game's half of vphysics on Rapier, the crate that the TypeScript's npm
//! package is built from.
//!
//! The simulation speaks Source units (inches, Z up); Rapier gets metres on the same axes, so gravity of
//! 600 in/s² is 15.24 m/s² and masses stay kilograms. Every number is narrowed to `f32` where JavaScript
//! hands it to WebAssembly and nowhere else. World brushes are convex hulls, displacements triangle meshes;
//! brush entities, the player and actors are kinematic bodies the game poses. A body whose velocity changes
//! sharply in a tick reports an impact.
//!
//! Every body keeps its hulls' plane sets in world space, so the game's box traces collide with the same
//! shapes (`trace_bodies`).

use super::brush_hulls::{brush_tex_info, brush_vertices};
use super::surface_props::{SurfaceData, SurfacePropsTable};
use crate::math::{Quat, angles_from_quat, hypot3, mat_from_quat, quat_from_angles, quat_rotate};
use crate::world::convex_trace::{Sweep, clip_box_to_plane_set};
use rapier3d::math::{Rotation, Vector};
use rapier3d::parry::shape::TriMeshFlags;
use rapier3d::prelude::{
    CCDSolver, CoefficientCombineRule, Collider, ColliderBuilder, ColliderHandle, ColliderSet, DefaultBroadPhase,
    GenericJoint, Group, ImpulseJointHandle, ImpulseJointSet, IntegrationParameters, InteractionGroups,
    InteractionTestMode, IslandManager, MassProperties, MultibodyJointSet, NarrowPhase, PhysicsPipeline,
    RevoluteJointBuilder, RigidBody, RigidBodyBuilder, RigidBodyHandle, RigidBodySet, RigidBodyType, RopeJointBuilder,
    SharedShape, SoftBodySet, SphericalJointBuilder,
};
use source_formats::bsp::{BspFile, DISP_SURF_NOPHYSICS_COLL, tex_info_material};
use source_formats::displacement::DisplacementSurface;
use source_formats::math::{QAngle, Vec3, js, vec3};
use source_sim::collision::convex::{ConvexHull, PlaneSet, convex_hull, hull_planes};
use source_sim::types::TraceResult;
use std::cell::{Ref, RefCell};
use std::sync::Arc;

/// vphysics METERS_PER_INCH.
pub const METRES_PER_UNIT: f64 = 0.0254;
pub const UNITS_PER_METRE: f64 = 1.0 / METRES_PER_UNIT;
/// `0.0254 ** 3`.
const CUBIC_METRES_PER_UNIT: f64 = 0.000016387064;

/// Collision groups, for membership and filter alike.
pub mod phys_group {
    pub const WORLD: u32 = 1 << 0;
    pub const PROP: u32 = 1 << 1;
    pub const PLAYER: u32 = 1 << 2;
    pub const BRUSH: u32 = 1 << 3;
    pub const DEBRIS: u32 = 1 << 4;
    pub const PORTAL_WALL_0: u32 = 1 << 5;
    pub const PORTAL_WALL_1: u32 = 1 << 6;
    pub const PORTAL_FRAME_0: u32 = 1 << 7;
    pub const PORTAL_FRAME_1: u32 = 1 << 8;
    pub const VPHYSICS_CLIP: u32 = 1 << 9;
    pub const NPC: u32 = 1 << 10;
    pub const HELD: u32 = 1 << 11;
}

pub const ALL_GROUPS: u32 = 0xffff;

/// What an ordinary prop collides with.
pub const PROP_FILTER: u32 = phys_group::WORLD
    | phys_group::PROP
    | phys_group::PLAYER
    | phys_group::BRUSH
    | phys_group::PORTAL_WALL_0
    | phys_group::PORTAL_WALL_1
    | phys_group::VPHYSICS_CLIP
    | phys_group::NPC
    | phys_group::HELD;

fn groups(membership: u32, filter: u32) -> InteractionGroups {
    InteractionGroups::new(
        Group::from_bits_retain(membership & 0xffff),
        Group::from_bits_retain(filter & 0xffff),
        InteractionTestMode::And,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyKind {
    Dynamic,
    Kinematic,
    Fixed,
}

/// A body of a [`PhysicsWorld`]. It names the same body for ever, removed or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BodyId(u32);

pub struct BodyInit {
    /// Who owns it, as traces and impacts report.
    pub entity: i32,
    pub kind: BodyKind,
    /// Convex vertex sets, model space, Source units.
    pub hulls: Vec<Vec<f32>>,
    pub origin: Vec3,
    pub angles: QAngle,
    /// kg; for a dynamic body only, 10 when `None`.
    pub mass: Option<f64>,
    pub damping: f64,
    pub rot_damping: f64,
    pub inertia: f64,
    pub surface: String,
    pub membership: Option<u32>,
    pub filter: Option<u32>,
    pub start_asleep: bool,
    /// CONTENTS_* a trace sees.
    pub contents: u32,
    /// Traces pass through it.
    pub no_trace: bool,
}

impl BodyInit {
    pub fn new(entity: i32, kind: BodyKind, hulls: Vec<Vec<f32>>, origin: Vec3, angles: QAngle) -> Self {
        BodyInit {
            entity,
            kind,
            hulls,
            origin,
            angles,
            mass: None,
            damping: 0.0,
            rot_damping: 0.0,
            inertia: 0.0,
            surface: "default".into(),
            membership: None,
            filter: None,
            start_asleep: false,
            contents: 1,
            no_trace: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImpactEvent {
    pub entity: i32,
    /// The change of speed, units/s.
    pub speed: f64,
    pub surface: Arc<str>,
    pub sound: String,
    pub pos: Vec3,
}

struct HullPlanes {
    set: PlaneSet,
    mins: Vec3,
    maxs: Vec3,
}

struct PlaneCache {
    /// Position and rotation the sets were made for.
    pose: [f32; 7],
    sets: Vec<HullPlanes>,
    mins: Vec3,
    maxs: Vec3,
}

/// The game's view of a rigid body.
pub struct PhysBody {
    handle: RigidBodyHandle,
    colliders: Vec<ColliderHandle>,
    pub kind: BodyKind,
    pub entity: i32,
    pub mass: f64,
    pub surface: Arc<SurfaceData>,
    pub contents: u32,
    pub no_trace: bool,
    pub membership: u32,
    pub filter: u32,
    hulls: Vec<ConvexHull>,
    /// Half the diagonal of the hulls' bounds.
    pub radius: f64,
    /// The centre and half extents of the hulls' bounds, model space.
    local_center: Vec3,
    local_half: Vec3,
    planes: RefCell<PlaneCache>,
    prev_vel: Vec3,
    /// The player carries it.
    pub held: bool,
    pub removed: bool,
}

struct StaticPiece {
    collider: ColliderHandle,
    mins: Vec3,
    maxs: Vec3,
}

/// Static pieces a portal took out of the world's group.
#[derive(Debug, Default)]
pub struct Regrouped(Vec<usize>);

/// A fixed box that can be taken away again.
#[derive(Debug)]
pub struct StaticBox(ColliderHandle);

fn metres(v: Vec3) -> Vector {
    Vector::new((v.x * METRES_PER_UNIT) as f32, (v.y * METRES_PER_UNIT) as f32, (v.z * METRES_PER_UNIT) as f32)
}

fn units(v: Vector) -> Vec3 {
    let u = |c: f32| f64::from(c) * UNITS_PER_METRE;
    vec3(u(v.x), u(v.y), u(v.z))
}

fn narrow(v: Vec3) -> Vector {
    Vector::new(v.x as f32, v.y as f32, v.z as f32)
}

/// As JavaScript hands a quaternion over: unnormalised only when it has no length.
fn rotation(q: Quat) -> Option<Rotation> {
    let q = raw_rotation(q);
    (q.length_squared() > 0.0).then(|| q.normalize())
}

fn raw_rotation(q: Quat) -> Rotation {
    Rotation::from_xyzw(q.x as f32, q.y as f32, q.z as f32, q.w as f32)
}

fn wide(q: &Rotation) -> Quat {
    Quat { x: f64::from(q.x), y: f64::from(q.y), z: f64::from(q.z), w: f64::from(q.w) }
}

const DEG: f64 = std::f64::consts::PI / 180.0;

fn bounds_of(points: impl IntoIterator<Item = Vec3>) -> (Vec3, Vec3) {
    let inf = f64::INFINITY;
    points.into_iter().fold((vec3(inf, inf, inf), vec3(-inf, -inf, -inf)), |(lo, hi), p| {
        (
            vec3(js::min(lo.x, p.x), js::min(lo.y, p.y), js::min(lo.z, p.z)),
            vec3(js::max(hi.x, p.x), js::max(hi.y, p.y), js::max(hi.z, p.z)),
        )
    })
}

fn triples(points: &[f64]) -> impl Iterator<Item = Vec3> + '_ {
    points.as_chunks::<3>().0.iter().map(|p| vec3(p[0], p[1], p[2]))
}

fn apart(amin: Vec3, amax: Vec3, bmin: Vec3, bmax: Vec3) -> bool {
    amin.x > bmax.x || amax.x < bmin.x || amin.y > bmax.y || amax.y < bmin.y || amin.z > bmax.z || amax.z < bmin.z
}

/// The corners of a box, xyz triples, x fastest.
pub fn box_hull(mins: Vec3, maxs: Vec3) -> Vec<f32> {
    source_sim::collision::convex::box_points(mins, maxs).into_iter().map(|v| v as f32).collect()
}

fn hull_volume(h: &ConvexHull) -> f64 {
    let p = &h.points;
    let mut c = Vec3::ZERO;
    let n = (p.len() / 3) as f64;
    for q in triples(p) {
        c += q;
    }
    c = vec3(c.x / n, c.y / n, c.z / n);
    let at = |i: usize| vec3(p[i * 3] - c.x, p[i * 3 + 1] - c.y, p[i * 3 + 2] - c.z);
    let mut v = 0.0;
    for t in h.triangles.as_chunks::<3>().0 {
        let (a, b, q) = (at(t[0]), at(t[1]), at(t[2]));
        v += a.x * (b.y * q.z - b.z * q.y) - a.y * (b.x * q.z - b.z * q.x) + a.z * (b.x * q.y - b.y * q.x);
    }
    v.abs() / 6.0
}

pub struct PhysicsWorldOptions {
    /// Units/s².
    pub gravity: f64,
    /// Solver steps to a tick.
    pub substeps: usize,
    pub tick_interval: f64,
}

pub struct PhysicsWorld {
    bodies: RigidBodySet,
    colliders: ColliderSet,
    islands: IslandManager,
    broad_phase: DefaultBroadPhase,
    narrow_phase: NarrowPhase,
    impulse_joints: ImpulseJointSet,
    multibody_joints: MultibodyJointSet,
    soft_bodies: SoftBodySet,
    ccd_solver: CCDSolver,
    pipeline: PhysicsPipeline,
    parameters: IntegrationParameters,
    gravity_m: Vector,
    pub tick: f64,
    pub substeps: usize,
    /// Units/s².
    pub gravity: f64,
    static_body: RigidBodyHandle,
    static_pieces: Vec<StaticPiece>,
    /// Every body ever made; `live` are those not removed, in the order they were made.
    all: Vec<PhysBody>,
    live: Vec<BodyId>,
    impacts: Vec<ImpactEvent>,
}

impl std::ops::Index<BodyId> for PhysicsWorld {
    type Output = PhysBody;
    fn index(&self, b: BodyId) -> &PhysBody {
        &self.all[b.0 as usize]
    }
}

impl std::ops::IndexMut<BodyId> for PhysicsWorld {
    fn index_mut(&mut self, b: BodyId) -> &mut PhysBody {
        &mut self.all[b.0 as usize]
    }
}

/// `RigidBodyDesc`'s mass properties: none of its own.
fn no_mass() -> MassProperties {
    MassProperties::with_principal_inertia_frame(Vector::ZERO, 0.0, Vector::ZERO, Rotation::IDENTITY)
}

impl PhysicsWorld {
    pub fn new(options: &PhysicsWorldOptions) -> Self {
        let substeps = options.substeps.max(1);
        let parameters = IntegrationParameters {
            dt: (options.tick_interval / substeps as f64) as f32,
            num_solver_iterations: 4,
            ..IntegrationParameters::default()
        };
        let mut pipeline = PhysicsPipeline::new();
        pipeline.counters.disable();
        let mut bodies = RigidBodySet::new();
        let static_body = bodies.insert(RigidBodyBuilder::fixed().additional_mass_properties(no_mass()));
        PhysicsWorld {
            bodies,
            colliders: ColliderSet::new(),
            islands: IslandManager::new(),
            broad_phase: DefaultBroadPhase::new(),
            narrow_phase: NarrowPhase::new(),
            impulse_joints: ImpulseJointSet::new(),
            multibody_joints: MultibodyJointSet::new(),
            soft_bodies: SoftBodySet::new(),
            ccd_solver: CCDSolver::new(),
            pipeline,
            parameters,
            gravity_m: Vector::new(0.0, 0.0, (-options.gravity * METRES_PER_UNIT) as f32),
            tick: options.tick_interval,
            substeps,
            gravity: options.gravity,
            static_body,
            static_pieces: Vec::new(),
            all: Vec::new(),
            live: Vec::new(),
            impacts: Vec::new(),
        }
    }

    // ─── Static world ───

    fn insert(&mut self, collider: impl Into<Collider>, parent: RigidBodyHandle) -> ColliderHandle {
        self.colliders.insert_with_parent(collider, parent, &mut self.bodies)
    }

    fn add_static(&mut self, shape: SharedShape, surface: &SurfaceData, mins: Vec3, maxs: Vec3) {
        let collider = ColliderBuilder::new(shape)
            .friction(surface.movement.friction as f32)
            .restitution(surface.elasticity as f32)
            .collision_groups(groups(phys_group::WORLD, ALL_GROUPS));
        let collider = self.insert(collider, self.static_body);
        self.static_pieces.push(StaticPiece { collider, mins, maxs });
    }

    fn add_static_convex(&mut self, points: &[f32], surface: &SurfaceData) -> bool {
        let wide: Vec<f64> = points.iter().map(|&p| f64::from(p)).collect();
        let (mins, maxs) = bounds_of(triples(&wide));
        let m: Vec<Vector> = triples(&wide).map(metres).collect();
        let Some(shape) = SharedShape::convex_hull(&m) else { return false };
        self.add_static(shape, surface, mins, maxs);
        true
    }

    /// The world's brushes with any of `contents_mask`. Returns how many hulls were added.
    pub fn add_world_brushes(
        &mut self,
        bsp: &BspFile,
        brushes: &[usize],
        contents_mask: u32,
        surfaces: &SurfacePropsTable,
        material_surface: impl Fn(&str) -> String,
    ) -> usize {
        let mut n = 0;
        for &b in brushes {
            if bsp.brushes.contents[b] as u32 & contents_mask == 0 {
                continue;
            }
            let Some(pts) = brush_vertices(bsp, b) else { continue };
            let ti = brush_tex_info(bsp, b);
            let name = if ti >= 0 { material_surface(tex_info_material(bsp, ti)) } else { "default".into() };
            if self.add_static_convex(&pts, &surfaces.get(&name)) {
                n += 1;
            }
        }
        n
    }

    /// Displacements as triangle meshes.
    pub fn add_displacements(
        &mut self,
        displacements: &[Option<DisplacementSurface>],
        surfaces: &SurfacePropsTable,
        material_surface: impl Fn(i32) -> String,
    ) -> usize {
        let mut n = 0;
        for d in displacements.iter().flatten() {
            if d.flags & DISP_SURF_NOPHYSICS_COLL != 0 {
                continue;
            }
            let m = |v: f32| (f64::from(v) * METRES_PER_UNIT) as f32;
            let v = d.positions.as_chunks::<3>().0.iter().map(|p| Vector::new(m(p[0]), m(p[1]), m(p[2]))).collect();
            let idx = d.indices.as_chunks::<3>().0.iter().map(|t| t.map(u32::from)).collect();
            let Ok(shape) = SharedShape::trimesh_with_flags(v, idx, TriMeshFlags::empty()) else { continue };
            let surf = surfaces.get(&material_surface(d.tex_info));
            let at = |p: [f64; 3]| vec3(p[0], p[1], p[2]);
            self.add_static(shape, &surf, at(d.mins), at(d.maxs));
            n += 1;
        }
        n
    }

    /// A static prop's hulls where it stands.
    pub fn add_static_hulls(
        &mut self,
        hulls: &[Vec<f64>],
        origin: Vec3,
        angles: QAngle,
        surface: &SurfaceData,
    ) -> usize {
        let q = quat_from_angles(angles);
        let mut n = 0;
        for h in hulls {
            let w: Vec<f32> = triples(h)
                .flat_map(|p| {
                    let p = quat_rotate(q, p) + origin;
                    [p.x as f32, p.y as f32, p.z as f32]
                })
                .collect();
            if self.add_static_convex(&w, surface) {
                n += 1;
            }
        }
        n
    }

    fn group_static(&mut self, piece: usize, membership: u32) {
        let handle = self.static_pieces[piece].collider;
        if let Some(c) = self.colliders.get_mut(handle) {
            c.set_collision_groups(groups(membership, ALL_GROUPS));
        }
    }

    /// Puts the static pieces whose bounds pass into another group (a portal's wall).
    pub fn regroup_static(&mut self, pick: impl Fn(Vec3, Vec3) -> bool, membership: u32) -> Regrouped {
        let hit: Vec<usize> = (0..self.static_pieces.len())
            .filter(|&i| pick(self.static_pieces[i].mins, self.static_pieces[i].maxs))
            .collect();
        for &i in &hit {
            self.group_static(i, membership);
        }
        Regrouped(hit)
    }

    /// Back to the world's group.
    pub fn restore_static(&mut self, pieces: Regrouped) {
        for i in pieces.0 {
            self.group_static(i, phys_group::WORLD);
        }
    }

    /// A fixed box turned by `rotation`.
    pub fn add_static_oriented_box(
        &mut self,
        centre: Vec3,
        half: Vec3,
        turned: Option<Quat>,
        membership: u32,
        filter: u32,
    ) -> StaticBox {
        let h = |v: f64| js::max(v * METRES_PER_UNIT, 1e-3) as f32;
        let mut c = ColliderBuilder::cuboid(h(half.x), h(half.y), h(half.z)).position(
            rapier3d::math::Pose::from_parts(metres(centre), turned.map_or(Rotation::IDENTITY, raw_rotation)),
        );
        c = c.collision_groups(groups(membership, filter));
        StaticBox(self.insert(c, self.static_body))
    }

    pub fn remove_static_box(&mut self, b: StaticBox) {
        self.colliders.remove(b.0, &mut self.islands, &mut self.bodies, &mut self.soft_bodies, true);
    }

    // ─── Bodies ───

    pub fn create_body(&mut self, init: BodyInit, surfaces: &SurfacePropsTable) -> Option<BodyId> {
        let dynamic = init.kind == BodyKind::Dynamic;
        let kind = match init.kind {
            BodyKind::Dynamic => RigidBodyType::Dynamic,
            BodyKind::Kinematic => RigidBodyType::KinematicPositionBased,
            BodyKind::Fixed => RigidBodyType::Fixed,
        };
        let pose = rapier3d::math::Pose::from_parts(metres(init.origin), raw_rotation(quat_from_angles(init.angles)));
        let mut desc = RigidBodyBuilder::new(kind).pose(pose);
        if dynamic {
            desc = desc
                .linear_damping(init.damping as f32)
                .angular_damping(js::max(init.rot_damping, 0.05) as f32)
                .can_sleep(true)
                .sleeping(init.start_asleep)
                .ccd_enabled(true);
        }
        let handle = self.bodies.insert(desc.additional_mass_properties(no_mass()));
        let surface = surfaces.get(&init.surface);
        let hulls: Vec<ConvexHull> = init
            .hulls
            .iter()
            .filter_map(|h| convex_hull(&h.iter().map(|&v| f64::from(v)).collect::<Vec<f64>>()))
            .collect();
        let vols: Vec<f64> = hulls.iter().map(|h| hull_volume(h) * CUBIC_METRES_PER_UNIT).collect();
        let total: f64 = vols.iter().fold(0.0, |t, v| t + v);
        let mass = if dynamic { js::max(init.mass.unwrap_or(10.0), 0.01) } else { 0.0 };
        let membership = init.membership.unwrap_or(if dynamic { phys_group::PROP } else { phys_group::BRUSH });
        let filter = init.filter.unwrap_or(if dynamic { PROP_FILTER } else { ALL_GROUPS });
        let (lmin, lmax) = bounds_of(hulls.iter().flat_map(|h| triples(&h.points)));
        let count = hulls.len();
        let mut colliders = Vec::with_capacity(count);
        let mut kept = Vec::with_capacity(count);
        for (hull, vol) in hulls.into_iter().zip(vols) {
            let m: Vec<Vector> = triples(&hull.points).map(metres).collect();
            let Some(shape) = SharedShape::convex_hull(&m) else { continue };
            let mut c = ColliderBuilder::new(shape)
                .friction(surface.movement.friction as f32)
                .restitution(js::min(surface.elasticity, 1.0) as f32)
                .restitution_combine_rule(CoefficientCombineRule::Multiply)
                .collision_groups(groups(membership, filter));
            if dynamic {
                let share = if total > 0.0 { vol / total } else { 1.0 / count as f64 };
                c = c.mass((mass * share) as f32);
            }
            colliders.push(self.insert(c, handle));
            kept.push(hull);
        }
        if colliders.is_empty() {
            self.remove_rigid_body(handle);
            return None;
        }
        if dynamic && init.inertia > 1.0 {
            // The .phy's multiplier: the extra principal inertia on top of the shape's.
            let rb = &mut self.bodies[handle];
            let local = rb.mass_properties().local_mprops;
            let pi = local.principal_inertia();
            let k = init.inertia - 1.0;
            let more = |v: f32| (f64::from(v) * k) as f32;
            rb.set_additional_mass_properties(
                MassProperties::with_principal_inertia_frame(
                    local.local_com,
                    0.0,
                    Vector::new(more(pi.x), more(pi.y), more(pi.z)),
                    local.principal_inertia_local_frame,
                ),
                true,
            );
        }
        let size = lmax - lmin;
        let id = BodyId(self.all.len() as u32);
        self.all.push(PhysBody {
            handle,
            colliders,
            kind: init.kind,
            entity: init.entity,
            mass,
            surface,
            contents: init.contents,
            no_trace: init.no_trace,
            membership,
            filter,
            hulls: kept,
            radius: hypot3(size) / 2.0,
            local_center: vec3((lmin.x + lmax.x) / 2.0, (lmin.y + lmax.y) / 2.0, (lmin.z + lmax.z) / 2.0),
            local_half: vec3(size.x / 2.0, size.y / 2.0, size.z / 2.0),
            planes: RefCell::new(PlaneCache {
                pose: [f32::NAN; 7],
                sets: Vec::new(),
                mins: Vec3::ZERO,
                maxs: Vec3::ZERO,
            }),
            prev_vel: Vec3::ZERO,
            held: false,
            removed: false,
        });
        self.live.push(id);
        Some(id)
    }

    /// A kinematic box that traces pass through: the player's hull or an actor's.
    pub fn create_kinematic_box(
        &mut self,
        entity: i32,
        (mins, maxs): (Vec3, Vec3),
        origin: Vec3,
        (membership, filter): (u32, u32),
        surfaces: &SurfacePropsTable,
    ) -> BodyId {
        let init = BodyInit {
            membership: Some(membership),
            filter: Some(filter),
            no_trace: true,
            ..BodyInit::new(entity, BodyKind::Kinematic, vec![box_hull(mins, maxs)], origin, Vec3::ZERO)
        };
        self.create_body(init, surfaces).expect("a box has a hull")
    }

    fn remove_rigid_body(&mut self, handle: RigidBodyHandle) {
        self.bodies.remove(
            handle,
            &mut self.islands,
            &mut self.colliders,
            &mut self.impulse_joints,
            &mut self.multibody_joints,
            &mut self.soft_bodies,
            true,
        );
    }

    pub fn remove_body(&mut self, b: BodyId) {
        if self[b].removed {
            return;
        }
        self[b].removed = true;
        self.live.retain(|&l| l != b);
        self.remove_rigid_body(self[b].handle);
        // The rest stays readable; the shapes are not read again.
        let body = &mut self[b];
        body.hulls = Vec::new();
        body.planes.get_mut().sets = Vec::new();
    }

    /// The bodies not removed, oldest first.
    pub fn live(&self) -> &[BodyId] {
        &self.live
    }

    fn rb(&self, b: BodyId) -> Option<&RigidBody> {
        self.bodies.get(self[b].handle)
    }

    fn rb_mut(&mut self, b: BodyId) -> Option<&mut RigidBody> {
        self.bodies.get_mut(self.all[b.0 as usize].handle)
    }

    pub fn origin(&self, b: BodyId) -> Vec3 {
        self.rb(b).map_or(Vec3::ZERO, |r| units(r.translation()))
    }

    pub fn quat(&self, b: BodyId) -> Quat {
        self.rb(b).map_or(Quat::IDENTITY, |r| wide(r.rotation()))
    }

    pub fn angles(&self, b: BodyId) -> QAngle {
        angles_from_quat(self.quat(b))
    }

    /// The world-space centre of the hulls' bounds.
    pub fn center(&self, b: BodyId) -> Vec3 {
        self.origin(b) + quat_rotate(self.quat(b), self[b].local_center)
    }

    /// Units/s.
    pub fn velocity(&self, b: BodyId) -> Vec3 {
        self.rb(b).map_or(Vec3::ZERO, |r| units(r.linvel()))
    }

    /// deg/s about the world's axes.
    pub fn angular_velocity(&self, b: BodyId) -> Vec3 {
        let deg = |v: f32| (f64::from(v) * 180.0) / std::f64::consts::PI;
        self.rb(b).map_or(Vec3::ZERO, |r| {
            let w = r.angvel();
            vec3(deg(w.x), deg(w.y), deg(w.z))
        })
    }

    pub fn set_velocity(&mut self, b: BodyId, v: Vec3, wake: bool) {
        if let Some(r) = self.rb_mut(b) {
            r.set_linvel(metres(v), wake);
        }
    }

    pub fn set_angular_velocity(&mut self, b: BodyId, w: Vec3, wake: bool) {
        if let Some(r) = self.rb_mut(b) {
            r.set_angvel(narrow(w * DEG), wake);
        }
    }

    /// Teleports it. `None` keeps the rotation.
    pub fn set_pose(&mut self, b: BodyId, origin: Vec3, q: Option<Quat>) {
        let kinematic = self[b].kind == BodyKind::Kinematic;
        let t = metres(origin);
        let q = q.and_then(rotation);
        let Some(r) = self.rb_mut(b) else { return };
        if kinematic {
            r.set_next_kinematic_translation(t);
            if let Some(q) = q {
                r.set_next_kinematic_rotation(q);
            }
        }
        r.set_translation(t, true);
        if let Some(q) = q {
            r.set_rotation(q, true);
        }
    }

    pub fn set_pose_angles(&mut self, b: BodyId, origin: Vec3, angles: QAngle) {
        self.set_pose(b, origin, Some(quat_from_angles(angles)));
    }

    /// Where a mover is to be after the coming step.
    pub fn set_kinematic_target(&mut self, b: BodyId, origin: Vec3, angles: QAngle) {
        let q = rotation(quat_from_angles(angles));
        let Some(r) = self.rb_mut(b) else { return };
        r.set_next_kinematic_translation(metres(origin));
        if let Some(q) = q {
            r.set_next_kinematic_rotation(q);
        }
    }

    /// kg·units/s.
    pub fn apply_impulse(&mut self, b: BodyId, impulse: Vec3) {
        if let Some(r) = self.rb_mut(b) {
            r.apply_impulse(metres(impulse), true);
        }
    }

    pub fn apply_impulse_at(&mut self, b: BodyId, impulse: Vec3, point: Vec3) {
        if let Some(r) = self.rb_mut(b) {
            r.apply_impulse_at_point(metres(impulse), metres(point), true);
        }
    }

    pub fn apply_angular_impulse(&mut self, b: BodyId, w: Vec3) {
        let k = DEG * METRES_PER_UNIT * METRES_PER_UNIT;
        if let Some(r) = self.rb_mut(b) {
            r.apply_torque_impulse(narrow(w * k), true);
        }
    }

    pub fn wake(&mut self, b: BodyId) {
        if let Some(r) = self.rb_mut(b) {
            r.wake_up(true);
        }
    }

    pub fn sleep(&mut self, b: BodyId) {
        if let Some(r) = self.rb_mut(b) {
            r.sleep();
        }
    }

    pub fn is_sleeping(&self, b: BodyId) -> bool {
        self.rb(b).is_some_and(RigidBody::is_sleeping)
    }

    /// EnableMotion(false) freezes a body in place.
    pub fn set_motion_enabled(&mut self, b: BodyId, on: bool) {
        if self[b].kind != BodyKind::Dynamic {
            return;
        }
        if let Some(r) = self.rb_mut(b) {
            r.set_body_type(if on { RigidBodyType::Dynamic } else { RigidBodyType::Fixed }, true);
        }
    }

    pub fn is_motion_enabled(&self, b: BodyId) -> bool {
        self[b].kind == BodyKind::Dynamic && self.rb(b).is_some_and(|r| r.body_type() == RigidBodyType::Dynamic)
    }

    pub fn set_gravity_enabled(&mut self, b: BodyId, on: bool) {
        if let Some(r) = self.rb_mut(b) {
            r.set_gravity_scale(if on { 1.0 } else { 0.0 }, true);
        }
    }

    pub fn set_groups(&mut self, b: BodyId, membership: u32, filter: u32) {
        let body = &mut self.all[b.0 as usize];
        body.membership = membership;
        body.filter = filter;
        for &c in &body.colliders {
            if let Some(c) = self.colliders.get_mut(c) {
                c.set_collision_groups(groups(membership, filter));
            }
        }
    }

    /// Where the game has the body now: a kinematic one is where it was just put.
    fn pose(&self, b: BodyId) -> (Vector, Rotation) {
        let Some(r) = self.rb(b) else { return (Vector::ZERO, Rotation::IDENTITY) };
        let p = if self[b].kind == BodyKind::Kinematic { r.next_position() } else { r.position() };
        (p.translation, p.rotation)
    }

    /// The plane sets in world space, made again when the body moved.
    fn plane_sets(&self, b: BodyId) -> Ref<'_, PlaneCache> {
        let (t, r) = self.pose(b);
        let pose = [t.x, t.y, t.z, r.x, r.y, r.z, r.w];
        let body = &self[b];
        if body.planes.borrow().pose != pose {
            let q = wide(&r);
            let o = units(t);
            let sets: Vec<HullPlanes> = body
                .hulls
                .iter()
                .map(|h| {
                    let points: Vec<f64> = triples(&h.points)
                        .flat_map(|p| {
                            let p = quat_rotate(q, p) + o;
                            [p.x, p.y, p.z]
                        })
                        .collect();
                    let (mins, maxs) = bounds_of(triples(&points));
                    HullPlanes { set: hull_planes(&ConvexHull { points, triangles: h.triangles.clone() }), mins, maxs }
                })
                .collect();
            let (mins, maxs) = bounds_of(sets.iter().flat_map(|s| [s.mins, s.maxs]));
            *body.planes.borrow_mut() = PlaneCache { pose, sets, mins, maxs };
        }
        body.planes.borrow()
    }

    /// The world box of the turned local bounds: cheap, a little loose.
    pub fn fast_bounds(&self, b: BodyId) -> (Vec3, Vec3) {
        let (t, r) = self.pose(b);
        let m = mat_from_quat(wide(&r));
        let (c, h) = (self[b].local_center, self[b].local_half);
        let u = |v: f32| f64::from(v) * UNITS_PER_METRE;
        let cx = m[0] * c.x + m[1] * c.y + m[2] * c.z + u(t.x);
        let cy = m[3] * c.x + m[4] * c.y + m[5] * c.z + u(t.y);
        let cz = m[6] * c.x + m[7] * c.y + m[8] * c.z + u(t.z);
        let ex = m[0].abs() * h.x + m[1].abs() * h.y + m[2].abs() * h.z;
        let ey = m[3].abs() * h.x + m[4].abs() * h.y + m[5].abs() * h.z;
        let ez = m[6].abs() * h.x + m[7].abs() * h.y + m[8].abs() * h.z;
        (vec3(cx - ex, cy - ey, cz - ez), vec3(cx + ex, cy + ey, cz + ez))
    }

    // ─── Joints ───

    fn local_point(&self, b: Option<BodyId>, p: Vec3) -> (RigidBodyHandle, Vector) {
        match b {
            Some(b) => (self[b].handle, metres(quat_rotate(self.quat(b).inverse(), p - self.origin(b)))),
            None => (self.static_body, metres(p)),
        }
    }

    fn join(&mut self, a: RigidBodyHandle, b: RigidBodyHandle, joint: GenericJoint) -> ImpulseJointHandle {
        self.impulse_joints.insert(a, b, joint, true)
    }

    /// A ball socket at a world point between a body and another, or the world.
    pub fn add_ball_joint(&mut self, a: BodyId, b: Option<BodyId>, anchor: Vec3) {
        let (ha, la) = self.local_point(Some(a), anchor);
        let (hb, lb) = self.local_point(b, anchor);
        self.join(ha, hb, SphericalJointBuilder::new().local_anchor1(la).local_anchor2(lb).into());
    }

    /// A hinge about a world axis through a world point.
    pub fn add_hinge_joint(&mut self, a: BodyId, b: Option<BodyId>, anchor: Vec3, axis: Vec3) {
        let (ha, la) = self.local_point(Some(a), anchor);
        let (hb, lb) = self.local_point(b, anchor);
        let axis = narrow(quat_rotate(self.quat(a).inverse(), axis));
        if let Some(axis) = axis.try_normalize() {
            self.join(ha, hb, RevoluteJointBuilder::new(axis).local_anchor1(la).local_anchor2(lb).into());
        }
    }

    /// A rope: two points stay within `length`.
    pub fn add_length_joint(&mut self, a: BodyId, b: Option<BodyId>, pa: Vec3, pb: Vec3, length: f64) {
        let (ha, la) = self.local_point(Some(a), pa);
        let (hb, lb) = self.local_point(b, pb);
        let length = (js::max(length, 1.0) * METRES_PER_UNIT) as f32;
        self.join(ha, hb, RopeJointBuilder::new(length).local_anchor1(la).local_anchor2(lb).into());
    }

    // ─── Stepping ───

    /// One game tick: the solver's steps, then impacts.
    pub fn step(&mut self) {
        for i in 0..self.live.len() {
            let b = self.live[i];
            if self[b].kind == BodyKind::Dynamic && !self.is_sleeping(b) {
                self[b].prev_vel = self.velocity(b);
            }
        }
        for _ in 0..self.substeps {
            self.pipeline.step(
                self.gravity_m,
                &self.parameters,
                &mut self.islands,
                &mut self.broad_phase,
                &mut self.narrow_phase,
                &mut self.bodies,
                &mut self.colliders,
                &mut self.impulse_joints,
                &mut self.multibody_joints,
                &mut self.soft_bodies,
                &mut self.ccd_solver,
                &(),
                &(),
            );
        }
        let g = self.gravity * self.tick;
        for i in 0..self.live.len() {
            let b = self.live[i];
            if self[b].kind != BodyKind::Dynamic || self.is_sleeping(b) || self[b].held {
                continue;
            }
            let v = self.velocity(b);
            let p = self[b].prev_vel;
            let (dx, dy, dz) = (v.x - p.x, v.y - p.y, v.z - p.z + g);
            let speed = (dx * dx + dy * dy + dz * dz).sqrt();
            // vphysics' impact sounds begin around 70 in/s.
            if speed > 70.0 {
                let s = &self[b].surface;
                self.impacts.push(ImpactEvent {
                    entity: self[b].entity,
                    speed,
                    surface: s.name.clone(),
                    sound: if speed > 300.0 { &s.impact_hard } else { &s.impact_soft }.clone(),
                    pos: self.center(b),
                });
            }
        }
    }

    pub fn drain_impacts(&mut self) -> Vec<ImpactEvent> {
        std::mem::take(&mut self.impacts)
    }

    // ─── The game's traces ───

    /// Clips a box sweep against every body that traces see. `skip` passes entities through.
    pub fn trace_bodies(&self, s: &Sweep, skip: impl Fn(i32) -> bool, out: &mut TraceResult) {
        let (lo, hi) = bounds_of([s.start, s.end]);
        let smin = vec3(lo.x + s.mins.x - 1.0, lo.y + s.mins.y - 1.0, lo.z + s.mins.z - 1.0);
        let smax = vec3(hi.x + s.maxs.x + 1.0, hi.y + s.maxs.y + 1.0, hi.z + s.maxs.z + 1.0);
        for &id in &self.live {
            let b = &self[id];
            if b.no_trace || b.kind == BodyKind::Fixed || skip(b.entity) {
                continue;
            }
            let (mins, maxs) = self.fast_bounds(id);
            if apart(mins, maxs, smin, smax) {
                continue;
            }
            let cache = self.plane_sets(id);
            if apart(cache.mins, cache.maxs, smin, smax) {
                continue;
            }
            let surface = (!b.surface.name.is_empty()).then_some(&b.surface.name);
            for h in &cache.sets {
                if apart(h.mins, h.maxs, smin, smax) {
                    continue;
                }
                if b.kind == BodyKind::Dynamic {
                    // A box already inside a moving prop is not held by it: the player walks out, and the
                    // solver pushes the prop away.
                    let mut t = TraceResult { fraction: out.fraction, ..TraceResult::default() };
                    if clip_box_to_plane_set(&h.set, s, b.entity, b.contents, surface, &mut t) && !t.start_solid {
                        t.start_solid = out.start_solid;
                        t.all_solid = out.all_solid;
                        *out = t;
                    }
                    continue;
                }
                clip_box_to_plane_set(&h.set, s, b.entity, b.contents, surface, out);
                if out.all_solid {
                    return;
                }
            }
        }
    }

    /// The dynamic bodies whose loose bounds meet a box.
    pub fn bodies_in_box(&self, mins: Vec3, maxs: Vec3) -> Vec<BodyId> {
        let near = |&b: &BodyId| {
            self[b].kind == BodyKind::Dynamic && {
                let (lo, hi) = self.fast_bounds(b);
                !apart(lo, hi, mins, maxs)
            }
        };
        self.live.iter().copied().filter(near).collect()
    }
}
