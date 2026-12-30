//! Client ragdolls (render/entities/ragdoll.ts): a body handed to physics when it dies, from the pose it is in, with
//! the killing blow's push on the part that was hit, then left to settle against the world.
//!
//! The bodies come from the model's .phy (`ragdoll` extras); a model without falls back to its hitbox bones joined
//! loosely. The solver is position-based: Verlet particles kept rigid by shape matching. Every solid has particles at
//! its bone origin (the joint), at the far end and the side of its hitbox; the best rigid fit of its particles gives
//! its rotation; joint limits clamp the child's rotation from its parent about each axis; joints and tips collide with
//! the world through a box trace. Fixed 1/60 s steps; a ragdoll that stops moving sleeps. Bones that are not solids
//! keep their pose under their parent.

use super::common::World;
use super::math::{
    Mat4, QUAT_IDENTITY, Quat, SOURCE_UNIT, V3, add, cross, decompose, dot, invert, length, mat_from, mul, position, quat_axis, quat_conj, quat_mul, quat_normalize, quat_slerp, rotate, scale, src_to_three,
    sub, three_to_src, transform_point,
};
use super::model_asset::{RagdollConstraint, RagdollDesc, RagdollSolid};
use super::model_instance::ModelInstance;
use source_formats::math::Vec3;

/// Seconds per step.
pub const RAGDOLL_STEP: f64 = 1.0 / 60.0;
/// Steps at most per frame.
const MAX_STEPS: u32 = 2;
const ITERATIONS: usize = 6;
/// Fraction of a joint-limit violation corrected per pass.
const LIMIT_STIFFNESS: f64 = 0.4;
const DAMPING: f64 = 0.996;
/// Sliding speed kept by a part touching the world, per contact.
const CONTACT_KEEP: f64 = 0.55;
const MIN_RADIUS: f64 = 1.5;
const MAX_RADIUS: f64 = 7.0;
const TRACE_SHARE: f64 = 0.8;
/// Asleep after moving less than this (Source units per step) for `SLEEP_TIME` seconds, or after `MAX_SIM`.
const SLEEP_SPEED: f64 = 0.03;
const SLEEP_TIME: f64 = 0.6;
const MAX_SIM: f64 = 8.0;
/// Ragdolls simulating at once.
pub const MAX_AWAKE: usize = 6;
/// Loose limits (degrees) for a model published without its .phy data.
const FALLBACK_LIMITS: [[f64; 2]; 3] = [[-25.0, 25.0], [-50.0, 50.0], [-50.0, 50.0]];
const PUSH_ALL: f64 = 0.6;
const PUSH_HIT: f64 = 1.6;
const MAX_PUSH: f64 = 1500.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct RagdollOptions {
    /// sv_gravity, Source units/s².
    pub gravity: f64,
    /// Every part's starting velocity (Source units/s).
    pub velocity: Vec3,
}

struct Body {
    bone: usize,
    name: String,
    parent: Option<usize>,
    /// Particle indices; the first is the bone origin.
    parts: Vec<usize>,
    /// Each part's starting offset from the starting centroid.
    rest: Vec<V3>,
    c0: V3,
    /// World rotation since the start.
    q: Quat,
    /// The bone's starting world matrix and rotation.
    b0: Mat4,
    o0: Quat,
    /// The child's bind-pose rotation relative to its parent body.
    bind_rel: Quat,
    /// Radians.
    limits: [[f64; 2]; 3],
}

#[derive(Clone, Copy)]
struct Particle {
    p: V3,
    old: V3,
    /// Inverse mass.
    w: f64,
    /// Collision radius (Source units), 0 for none.
    radius: f64,
}

fn depth(inst: &ModelInstance, bone: usize) -> usize {
    std::iter::successors(inst.asset.parents[bone], |&p| inst.asset.parents[p]).count()
}

/// The ragdoll a model has: its .phy's, else its hitbox bones joined loosely; `None` when neither.
pub fn ragdoll_desc_for(inst: &ModelInstance) -> Option<RagdollDesc> {
    if let Some(r) = inst.asset.ragdoll.as_ref().filter(|r| !r.solids.is_empty() && !r.constraints.is_empty()) {
        return Some(r.clone());
    }
    let boxes = &inst.asset.model.hitbox_sets.first()?.hitboxes;
    let mut seen: Vec<(String, usize, f64)> = Vec::new();
    for h in boxes {
        let name = h.bone_name.to_lowercase();
        let Some(bone) = inst.bone(&name) else { continue };
        if seen.iter().any(|s| s.0 == name) {
            continue;
        }
        let volume = ((h.max.x - h.min.x) * (h.max.y - h.min.y) * (h.max.z - h.min.z)).abs();
        seen.push((name, bone, volume));
    }
    if seen.len() < 2 {
        return None;
    }
    // Parents first.
    seen.sort_by_key(|s| depth(inst, s.1));
    let total: f64 = seen.iter().map(|s| s.2).sum();
    let total = if total != 0.0 { total } else { 1.0 };
    let solids = seen
        .iter()
        .map(|(name, _, v)| RagdollSolid { bone: name.clone(), mass: (70.0 * v / total).max(1.0) })
        .collect();
    let mut constraints = Vec::new();
    for (i, s) in seen.iter().enumerate() {
        let mut at = inst.asset.parents[s.1];
        while let Some(b) = at {
            let name = inst.asset.bone_names[b].to_lowercase();
            if let Some(parent) = seen.iter().position(|s| s.0 == name).filter(|&p| p != i) {
                let [x, y, z] = FALLBACK_LIMITS;
                constraints.push(RagdollConstraint { parent, child: i, x, y, z });
                break;
            }
            at = inst.asset.parents[b];
        }
    }
    Some(RagdollDesc { solids, constraints })
}

/// The bind-pose rotation of every bone in model space.
fn bind_rotations(inst: &ModelInstance) -> Vec<Quat> {
    let mut out = vec![QUAT_IDENTITY; inst.asset.bone_names.len()];
    for &i in &inst.asset.order {
        let own = inst.asset.rest_quat[i].map(f64::from);
        out[i] = inst.asset.parents[i].map_or(own, |p| quat_mul(out[p], own));
    }
    out
}

/// Euler angles of a rotation in three's XYZ order.
fn euler_xyz(q: Quat) -> [f64; 3] {
    let m = mat_from([0.0; 3], q).0;
    let (m11, m12, m13) = (m[0], m[4], m[8]);
    let (m22, m23) = (m[5], m[9]);
    let (m32, m33) = (m[6], m[10]);
    let y = m13.clamp(-1.0, 1.0).asin();
    if m13.abs() < 0.999_999_9 {
        [(-m23).atan2(m33), y, (-m12).atan2(m11)]
    } else {
        [m32.atan2(m22), y, 0.0]
    }
}

fn from_euler_xyz([x, y, z]: [f64; 3]) -> Quat {
    let (s1, c1) = (x / 2.0).sin_cos();
    let (s2, c2) = (y / 2.0).sin_cos();
    let (s3, c3) = (z / 2.0).sin_cos();
    [
        s1 * c2 * c3 + c1 * s2 * s3,
        c1 * s2 * c3 - s1 * c2 * s3,
        c1 * c2 * s3 + s1 * s2 * c3,
        c1 * c2 * c3 - s1 * s2 * s3,
    ]
}

/// The rotation part of A (Müller et al. 2016), refining `q` from its last value. `a` is row major.
pub fn extract_rotation(q: &mut Quat, a: &[[f64; 3]; 3], iterations: usize) {
    let col = |c: usize| [a[0][c], a[1][c], a[2][c]];
    let cols = [col(0), col(1), col(2)];
    for _ in 0..iterations {
        let m = mat_from([0.0; 3], *q).0;
        let r = [[m[0], m[1], m[2]], [m[4], m[5], m[6]], [m[8], m[9], m[10]]];
        let mut omega = [0.0; 3];
        let mut d = 0.0;
        for i in 0..3 {
            omega = add(omega, cross(r[i], cols[i]));
            d += dot(r[i], cols[i]);
        }
        let omega = scale(omega, 1.0 / (d.abs() + 1e-9));
        let w = length(omega);
        if w < 1e-9 {
            break;
        }
        *q = quat_normalize(quat_mul(quat_axis(scale(omega, 1.0 / w), w), *q));
    }
}

pub struct Ragdoll {
    bodies: Vec<Body>,
    particles: Vec<Particle>,
    gravity: f64,
    acc: f64,
    still: f64,
    sim_time: f64,
    pub asleep: bool,
}

/// Puts the oldest awake ragdolls to sleep beyond `MAX_AWAKE`; `dolls` come oldest first.
pub fn limit_awake<'a>(dolls: impl Iterator<Item = &'a mut Ragdoll>) {
    let awake: Vec<&mut Ragdoll> = dolls.filter(|d| !d.asleep).collect();
    let over = awake.len().saturating_sub(MAX_AWAKE);
    for d in awake.into_iter().take(over) {
        d.sleep();
    }
}

impl Ragdoll {
    /// A ragdoll of the instance in its current pose, or `None` when the model has no bodies to simulate.
    /// `bone_velocity` adds a solid's velocity from the animation, by bone name.
    pub fn new(
        inst: &mut ModelInstance,
        opts: RagdollOptions,
        bone_velocity: &dyn Fn(&str) -> Option<Vec3>,
    ) -> Option<Ragdoll> {
        let desc = ragdoll_desc_for(inst)?;
        inst.update_matrices();
        let n = desc.solids.len();
        let solid_bones: Vec<usize> = desc.solids.iter().map(|s| inst.bone(&s.bone)).collect::<Option<_>>()?;
        let mut parents = vec![None; n];
        let mut limits = vec![[[-std::f64::consts::PI, std::f64::consts::PI]; 3]; n];
        for c in &desc.constraints {
            if c.child >= n || c.parent >= n || parents[c.child].is_some() {
                continue;
            }
            parents[c.child] = Some(c.parent);
            limits[c.child] = [c.x, c.y, c.z].map(|l| l.map(f64::to_radians));
        }
        // Particles: an origin per solid, then a tip and a side per solid.
        let blank = Particle { p: [0.0; 3], old: [0.0; 3], w: 0.0, radius: 0.0 };
        let mut particles = vec![blank; n * 3];
        let mut radii = vec![0.0; n];
        for i in 0..n {
            let bone = solid_bones[i];
            let m = inst.world[bone];
            let name = inst.asset.bone_names[bone].to_lowercase();
            let boxed = inst
                .asset
                .model
                .hitbox_sets
                .first()
                .and_then(|s| s.hitboxes.iter().find(|h| h.bone_name.to_lowercase() == name));
            let s = length([m.0[0], m.0[1], m.0[2]]);
            let s = if s != 0.0 { s } else { 1.0 };
            let (tip, side, radius) = match boxed {
                Some(h) => {
                    let (lo, hi) = ([h.min.x, h.min.y, h.min.z], [h.max.x, h.max.y, h.max.z]);
                    let c: V3 = std::array::from_fn(|k| (lo[k] + hi[k]) / 2.0);
                    let half: V3 = std::array::from_fn(|k| (hi[k] - lo[k]).abs() / 2.0);
                    let mut order = [0usize, 1, 2];
                    order.sort_by(|&a, &b| half[b].total_cmp(&half[a]));
                    let [a1, a2, a3] = order;
                    let mut plus = c;
                    let mut minus = c;
                    plus[a1] += half[a1];
                    minus[a1] -= half[a1];
                    let far = if length(plus) >= length(minus) { plus } else { minus };
                    let mut side = c;
                    side[a2] += half[a2];
                    let radius = half[a2].min(half[a3] * 1.5) * s / SOURCE_UNIT;
                    (transform_point(&m, far), transform_point(&m, side), radius)
                }
                None => {
                    let d = 4.0 * SOURCE_UNIT / s;
                    (transform_point(&m, [d, 0.0, 0.0]), transform_point(&m, [0.0, d, 0.0]), 3.0)
                }
            };
            radii[i] = radius.clamp(MIN_RADIUS, MAX_RADIUS);
            particles[i].p = position(&m);
            particles[n + i].p = tip;
            particles[n + i].radius = radii[i];
            particles[2 * n + i].p = side;
        }
        // A joint is as wide as the narrower of its two parts.
        for i in 0..n {
            particles[i].radius = parents[i].map_or(radii[i], |p| radii[i].min(radii[p]));
        }
        let mut mass = vec![0.0; n * 3];
        for i in 0..n {
            let m = desc.solids[i].mass.max(0.5) / 3.0;
            mass[i] += m;
            mass[n + i] += m;
            mass[2 * n + i] += m;
        }
        let k = SOURCE_UNIT * RAGDOLL_STEP;
        for (j, part) in particles.iter_mut().enumerate() {
            part.w = 1.0 / mass[j];
            let bv = bone_velocity(&desc.solids[j % n].bone).unwrap_or(Vec3 { x: 0.0, y: 0.0, z: 0.0 });
            let v = [opts.velocity.x + bv.x, opts.velocity.y + bv.y, opts.velocity.z + bv.z];
            // Source (x, y, z) is the renderer's (y, z, x), metres per step.
            part.old = sub(part.p, [v[1] * k, v[2] * k, v[0] * k]);
        }
        let binds = bind_rotations(inst);
        let mut bodies = Vec::with_capacity(n);
        for i in 0..n {
            let bone = solid_bones[i];
            let mut parts = vec![i, n + i, 2 * n + i];
            parts.extend((0..n).filter(|&c| parents[c] == Some(i)));
            let b0 = inst.world[bone];
            let o0 = decompose(&b0).1;
            let bind_rel = parents[i]
                .map_or(QUAT_IDENTITY, |p| quat_mul(quat_conj(binds[solid_bones[p]]), binds[bone]));
            let mut body = Body {
                bone,
                name: desc.solids[i].bone.clone(),
                parent: parents[i],
                parts,
                rest: Vec::new(),
                c0: [0.0; 3],
                q: QUAT_IDENTITY,
                b0,
                o0,
                bind_rel,
                limits: limits[i],
            };
            body.c0 = centroid(&particles, &body.parts);
            body.rest = body.parts.iter().map(|&j| sub(particles[j].p, body.c0)).collect();
            bodies.push(body);
        }
        Some(Ragdoll {
            bodies,
            particles,
            gravity: opts.gravity * SOURCE_UNIT,
            acc: 0.0,
            still: 0.0,
            sim_time: 0.0,
            asleep: false,
        })
    }

    fn add_velocity(&mut self, j: usize, v: V3) {
        let k = SOURCE_UNIT * RAGDOLL_STEP;
        self.particles[j].old = sub(self.particles[j].old, [v[1] * k, v[2] * k, v[0] * k]);
    }

    /// The killing blow: `force` on everything, and harder on the part nearest `at` or on `bone` when named.
    pub fn push(&mut self, force: Vec3, at: Option<Vec3>, bone: Option<&str>) {
        let mut f = [force.x, force.y, force.z];
        let len = length(f);
        if len > MAX_PUSH {
            f = scale(f, MAX_PUSH / len);
        }
        let mut hit = bone.and_then(|b| {
            let b = b.to_lowercase();
            self.bodies.iter().position(|body| body.name == b)
        });
        if hit.is_none()
            && let Some(at) = at
        {
            let d = |b: &Body| three_to_src(self.particles[b.parts[0]].p).distance_sqr(at);
            hit = (0..self.bodies.len()).min_by(|&a, &b| d(&self.bodies[a]).total_cmp(&d(&self.bodies[b])));
        }
        for j in 0..self.particles.len() {
            self.add_velocity(j, scale(f, PUSH_ALL));
        }
        if let Some(hit) = hit {
            let own: Vec<usize> = self.bodies[hit].parts.iter().take(3).copied().collect();
            for j in own {
                self.add_velocity(j, scale(f, PUSH_HIT));
            }
        }
        self.wake();
    }

    pub fn wake(&mut self) {
        if self.asleep {
            self.asleep = false;
            self.still = 0.0;
        }
    }

    pub fn sleep(&mut self) {
        self.asleep = true;
    }

    /// Advances the physics and poses the bones; nothing while asleep.
    pub fn update(&mut self, inst: &mut ModelInstance, world: Option<&dyn World>, dt: f64) {
        if self.asleep {
            return;
        }
        self.acc = (self.acc + dt).min(RAGDOLL_STEP * f64::from(MAX_STEPS));
        let mut steps = 0;
        while self.acc >= RAGDOLL_STEP && steps < MAX_STEPS {
            self.acc -= RAGDOLL_STEP;
            steps += 1;
            self.step(world, RAGDOLL_STEP);
        }
        if steps > 0 {
            self.write_pose(inst);
        }
        self.sim_time += dt;
        if self.sim_time > MAX_SIM {
            self.sleep();
        }
    }

    fn step(&mut self, world: Option<&dyn World>, h: f64) {
        let g = self.gravity * h * h;
        for part in &mut self.particles {
            let v = scale(sub(part.p, part.old), DAMPING);
            part.old = part.p;
            part.p = add(part.p, [v[0], v[1] - g, v[2]]);
        }
        for _ in 0..ITERATIONS {
            for b in &mut self.bodies {
                match_shape(&mut self.particles, b);
            }
            for i in 0..self.bodies.len() {
                if self.bodies[i].parent.is_some() {
                    self.limit(i);
                }
            }
        }
        for b in &mut self.bodies {
            match_shape(&mut self.particles, b);
        }
        self.collide(world);
        let fastest = self.particles.iter().map(|p| length(sub(p.p, p.old))).fold(0.0, f64::max);
        if fastest / SOURCE_UNIT < SLEEP_SPEED {
            self.still += h;
            if self.still >= SLEEP_TIME {
                self.sleep();
            }
        } else {
            self.still = 0.0;
        }
    }

    /// Clamps the child's rotation from its parent to the joint's limits, about its own axes.
    fn limit(&mut self, i: usize) {
        let Some(p) = self.bodies[i].parent else { return };
        let parent = quat_mul(self.bodies[p].q, self.bodies[p].o0);
        let b = &self.bodies[i];
        let child = quat_mul(b.q, b.o0);
        let relative = quat_mul(quat_conj(parent), child);
        let deviation = quat_mul(quat_conj(b.bind_rel), relative);
        let e = euler_xyz(deviation);
        let clamped: [f64; 3] = std::array::from_fn(|k| e[k].min(b.limits[k][1]).max(b.limits[k][0]));
        if clamped == e {
            return;
        }
        // Target child world = parent · bind_rel · D'; the correction turns the child about its joint.
        let target = quat_mul(quat_mul(quat_mul(parent, b.bind_rel), from_euler_xyz(clamped)), quat_conj(b.o0));
        let correction = quat_slerp(quat_mul(target, quat_conj(b.q)), QUAT_IDENTITY, 1.0 - LIMIT_STIFFNESS);
        let pivot = self.particles[b.parts[0]].p;
        for &j in b.parts.iter().skip(1) {
            let part = &mut self.particles[j];
            part.p = add(pivot, rotate(correction, sub(part.p, pivot)));
        }
        self.bodies[i].q = quat_mul(correction, self.bodies[i].q);
    }

    /// Joints and tips against the world: the step's move traced as a box of the part's radius.
    fn collide(&mut self, world: Option<&dyn World>) {
        let Some(world) = world else { return };
        for part in &mut self.particles {
            if part.radius <= 0.0 {
                continue;
            }
            let Some(tr) =
                world.trace_box(three_to_src(part.old), three_to_src(part.p), part.radius * TRACE_SHARE)
            else {
                continue;
            };
            if tr.start_solid || tr.fraction >= 1.0 {
                continue;
            }
            let n = tr.normal;
            // Back onto the surface, a hair off it.
            let on = Vec3 {
                x: tr.end_pos.x + n.x * 0.05,
                y: tr.end_pos.y + n.y * 0.05,
                z: tr.end_pos.z + n.z * 0.05,
            };
            part.p = src_to_three(on);
            // Drop what goes into the surface, keep some of the slide.
            let normal = [n.y, n.z, n.x];
            let mut v = sub(part.p, part.old);
            let vn = dot(v, normal);
            if vn < 0.0 {
                v = sub(v, scale(normal, vn));
            }
            part.old = sub(part.p, scale(v, CONTACT_KEEP));
        }
    }

    /// Solid bones to their bodies; the others keep their pose under their parent.
    fn write_pose(&mut self, inst: &mut ModelInstance) {
        let asset = inst.asset.clone();
        let base = mul(&inst.root, &inst.frame);
        let mut world = vec![Mat4::IDENTITY; asset.bone_names.len()];
        for &i in &asset.order {
            let parent = asset.parents[i].map_or(base, |p| world[p]);
            let Some(b) = self.bodies.iter().find(|b| b.bone == i) else {
                world[i] = mul(&parent, &mat_from(inst.pos[i].map(f64::from), inst.quat[i].map(f64::from)));
                continue;
            };
            let c = centroid(&self.particles, &b.parts);
            // World = T(c) · R · T(−c0) · B0.
            let turn = mat_from(sub(c, rotate(b.q, b.c0)), b.q);
            world[i] = mul(&turn, &b.b0);
            let local = mul(&invert(&parent), &world[i]);
            let (pos, quat, _) = decompose(&local);
            inst.pos[i] = pos.map(|v| v as f32);
            inst.quat[i] = quat.map(|v| v as f32);
        }
        inst.update_matrices();
    }

    /// A Source point near the body's middle.
    pub fn centre(&self) -> Vec3 {
        three_to_src(self.particles[self.bodies[0].parts[0]].p)
    }
}

fn centroid(particles: &[Particle], parts: &[usize]) -> V3 {
    let mut out = [0.0; 3];
    let mut mass = 0.0;
    for &j in parts {
        let m = 1.0 / particles[j].w;
        out = add(out, scale(particles[j].p, m));
        mass += m;
    }
    scale(out, 1.0 / mass)
}

/// Shape matching: the body's best rigid fit to its particles, which then move onto it.
fn match_shape(particles: &mut [Particle], b: &mut Body) {
    let c = centroid(particles, &b.parts);
    let mut a = [[0.0; 3]; 3];
    for (&j, rest) in b.parts.iter().zip(&b.rest) {
        let d = scale(sub(particles[j].p, c), 1.0 / particles[j].w);
        for row in 0..3 {
            for col in 0..3 {
                a[row][col] += d[row] * rest[col];
            }
        }
    }
    extract_rotation(&mut b.q, &a, 6);
    for (&j, &rest) in b.parts.iter().zip(&b.rest) {
        particles[j].p = add(c, rotate(b.q, rest));
    }
}
