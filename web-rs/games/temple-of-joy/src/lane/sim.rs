//! The rigid bodies of the lane: one ball, ten cylinders and a room of boxes. Our own solver, because Rapier alone was
//! 147 KB compressed (0.30; 350 KB for 0.36) and the whole game may weigh 200. Scale, masses, frictions,
//! restitutions, damping and the 1/60 s step are `BowlLane.tsx`'s. Contacts are solved by impulses in four substeps,
//! tuned against Rapier's counts (`rapier.ts`, `tests.rs`). No continuous detection: the ball, 21 cm and more across,
//! moves 5 cm a substep at most.

use super::geometry::{
    BALL_MASS, DECK_DEPTH, GUTTER_DROP, GUTTER_WIDTH, LANE_LENGTH, LANE_WIDTH, PIN_HEIGHT, PIN_MASS, PIN_RADIUS,
};
use super::vec::{Q, V};

pub const STEP: f64 = 1.0 / 60.0;
const SUBSTEPS: usize = 4;
const ITERATIONS: usize = 4;
const GRAVITY: f64 = 9.81;
/// `predictionDistance` and `allowedLinearError` of the React world.
const PREDICTION: f64 = 0.002;
const SLOP: f64 = 0.001;
/// How much of the restitution tells. Rapier's soft contacts lose most of it, and with all of it a strike came 28
/// times in 126 where Rapier gives 11.
const BOUNCINESS: f64 = 0.25;
/// Below this closing speed nothing bounces.
const BOUNCE: f64 = 0.5;
/// A body slower than this for half a second sleeps until something moving touches it.
const SLEEP_SPEED: f64 = 0.03;
const SLEEP_SPIN: f64 = 0.3;
const SLEEP_AFTER: f64 = 0.5;
const UP: V = V(0.0, 1.0, 0.0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Ball(f64),
    /// Its axis is y.
    Cylinder {
        half: f64,
        radius: f64,
    },
}

#[derive(Clone, Debug)]
pub struct Body {
    pub shape: Shape,
    pub at: V,
    pub turn: Q,
    pub velocity: V,
    pub spin: V,
    /// A force held until it is changed, in newtons.
    pub force: V,
    pub asleep: bool,
    still_for: f64,
    inverse_mass: f64,
    /// About the body's own axes.
    inverse_inertia: V,
    linear_damping: f64,
    angular_damping: f64,
    friction: f64,
    restitution: f64,
}

impl Body {
    pub fn ball(radius: f64, at: V) -> Self {
        let inertia = 1.0 / (0.4 * BALL_MASS * radius * radius);
        Body::new(Shape::Ball(radius), at, BALL_MASS, V(inertia, inertia, inertia), (0.06, 0.32), (0.22, 0.12))
    }

    pub fn pin(at: V) -> Self {
        let (r, h) = (PIN_RADIUS, PIN_HEIGHT);
        let along = 1.0 / (PIN_MASS * r * r / 2.0);
        let across = 1.0 / (PIN_MASS * (3.0 * r * r + h * h) / 12.0);
        let shape = Shape::Cylinder { half: h / 2.0, radius: r };
        Body::new(shape, at, PIN_MASS, V(across, along, across), (0.12, 0.2), (0.32, 0.34))
    }

    fn new(shape: Shape, at: V, mass: f64, inverse_inertia: V, damping: (f64, f64), surface: (f64, f64)) -> Self {
        Body {
            shape,
            at,
            turn: Q::default(),
            velocity: V::default(),
            spin: V::default(),
            force: V::default(),
            asleep: false,
            still_for: 0.0,
            inverse_mass: 1.0 / mass,
            inverse_inertia,
            linear_damping: damping.0,
            angular_damping: damping.1,
            friction: surface.0,
            restitution: surface.1,
        }
    }

    pub fn wake(&mut self) {
        self.asleep = false;
        self.still_for = 0.0;
    }

    fn inertia(&self, impulse: V) -> V {
        let local = self.turn.back(impulse);
        let i = self.inverse_inertia;
        self.turn.turn(V(local.0 * i.0, local.1 * i.1, local.2 * i.2))
    }

    fn reach(&self) -> f64 {
        match self.shape {
            Shape::Ball(r) => r,
            Shape::Cylinder { half, radius } => (half * half + radius * radius).sqrt(),
        }
    }
}

struct Fixed {
    min: V,
    max: V,
    friction: f64,
    restitution: f64,
}

/// Boards, gutters, kerbs and the back of the pit. The floors go deeper than the drawn slabs, which looks no
/// different from above and lets nothing through.
fn room() -> [Fixed; 6] {
    let half = LANE_WIDTH / 2.0;
    let edge = half + GUTTER_WIDTH;
    let (near, far) = (-1.0, LANE_LENGTH + DECK_DEPTH + 1.0);
    let floor = |x0, x1, top, friction, restitution| Fixed {
        min: V(x0, -1.0, near),
        max: V(x1, top, far),
        friction,
        restitution,
    };
    // Rapier's own, for what the React scene gives none: friction 0.5, no bounce.
    let kerb = |x0, x1| Fixed {
        min: V(x0, -GUTTER_DROP - 0.1, near),
        max: V(x1, GUTTER_DROP + 0.1, far),
        friction: 0.5,
        restitution: 0.0,
    };
    let back = LANE_LENGTH + DECK_DEPTH + 0.6;
    [
        floor(-half, half, 0.0, 0.2, 0.08),
        floor(-edge, -half, -GUTTER_DROP, 0.42, 0.02),
        floor(half, edge, -GUTTER_DROP, 0.42, 0.02),
        kerb(-edge - 0.08, -edge),
        kerb(edge, edge + 0.08),
        Fixed {
            min: V(-edge - 0.1, -0.1, back - 0.1),
            max: V(edge + 0.1, 1.9, back + 0.1),
            friction: 0.5,
            restitution: 0.0,
        },
    ]
}

/// A touch: `a` is pushed along `normal`, `b` (none for the room) against it.
struct Touch {
    a: usize,
    b: Option<usize>,
    at: V,
    normal: V,
    depth: f64,
}

struct Solve {
    touch: Touch,
    ra: V,
    rb: V,
    tangent: [V; 2],
    mass: [f64; 3],
    target: f64,
    friction: f64,
    pushed: f64,
    rubbed: [f64; 2],
}

/// The point of the box `min..max` nearest to `p`, the way out, and how deep `p` is (negative: how far off).
fn from_box(p: V, min: V, max: V) -> (V, V, f64) {
    let near = V(p.0.clamp(min.0, max.0), p.1.clamp(min.1, max.1), p.2.clamp(min.2, max.2));
    let off = p - near;
    let distance = off.len();
    if distance > 1e-9 {
        return (near, off * (1.0 / distance), -distance);
    }
    // Inside: out by the nearest face.
    let faces = [
        (p.0 - min.0, V(-1.0, 0.0, 0.0)),
        (max.0 - p.0, V(1.0, 0.0, 0.0)),
        (p.1 - min.1, V(0.0, -1.0, 0.0)),
        (max.1 - p.1, UP),
        (p.2 - min.2, V(0.0, 0.0, -1.0)),
        (max.2 - p.2, V(0.0, 0.0, 1.0)),
    ];
    let (depth, normal) =
        faces.into_iter().fold((f64::MAX, UP), |best, face| if face.0 < best.0 { face } else { best });
    (p + normal * depth, normal, depth)
}

/// The same for a solid cylinder, in the world.
fn from_cylinder(p: V, body: &Body, half: f64, radius: f64) -> (V, f64) {
    let local = body.turn.back(p - body.at);
    let out = V(local.0, 0.0, local.2);
    let radial = out.len();
    let side = out.unit_or(V(1.0, 0.0, 0.0));
    let near = side * radial.min(radius) + V(0.0, local.1.clamp(-half, half), 0.0);
    let off = local - near;
    let distance = off.len();
    let (normal, depth) = if distance > 1e-9 {
        (off * (1.0 / distance), -distance)
    } else if radius - radial < half - local.1.abs() {
        (side, radius - radial)
    } else {
        (V(0.0, 1.0_f64.copysign(local.1), 0.0), half - local.1.abs())
    };
    (body.turn.turn(normal), depth)
}

/// Four points of each end of a cylinder, the first of them the furthest towards `towards`.
fn rims(body: &Body, half: f64, radius: f64, towards: impl Fn(V) -> V) -> [V; 8] {
    let axis = body.turn.turn(UP);
    let mut points = [V::default(); 8];
    for (end, four) in [-1.0, 1.0].into_iter().zip(points.as_chunks_mut::<4>().0) {
        let centre = body.at + axis * (half * end);
        let wanted = towards(centre);
        let flat = wanted - axis * wanted.dot(axis);
        let d = flat.unit_or(body.turn.turn(V(1.0, 0.0, 0.0))) * radius;
        let e = axis.cross(d);
        for (point, off) in four.iter_mut().zip([d, -d, e, -e]) {
            *point = centre + off;
        }
    }
    points
}

/// The nearest points of two axes, as how far along each from its middle.
fn nearest(a: V, u: V, half_a: f64, b: V, v: V, half_b: f64) -> (f64, f64) {
    let r = a - b;
    let (d, c, f) = (u.dot(v), u.dot(r), v.dot(r));
    let denom = 1.0 - d * d;
    let s = if denom > 1e-6 {
        ((d * f - c) / denom).clamp(-half_a, half_a)
    } else {
        // Side by side: the middle of what they share.
        let along = -c;
        ((-half_a).max(along - half_b) + half_a.min(along + half_b)) / 2.0
    };
    (s, (d * s + f).clamp(-half_b, half_b))
}

#[derive(Default)]
pub struct World {
    /// None where a pin was taken away.
    pub bodies: Vec<Option<Body>>,
}

impl World {
    /// Whether nothing moves and nothing will.
    pub fn at_rest(&self) -> bool {
        self.bodies.iter().flatten().all(|body| body.asleep)
    }

    /// One step of 1/60 s.
    pub fn step(&mut self) {
        let h = STEP / SUBSTEPS as f64;
        let room = room();
        for _ in 0..SUBSTEPS {
            for body in self.bodies.iter_mut().flatten().filter(|body| !body.asleep) {
                body.velocity += (V(0.0, -GRAVITY, 0.0) + body.force * body.inverse_mass) * h;
                body.velocity = body.velocity * (1.0 / (1.0 + h * body.linear_damping));
                body.spin = body.spin * (1.0 / (1.0 + h * body.angular_damping));
            }
            let mut solves = self.prepare(self.touches(&room), &room, h);
            for _ in 0..ITERATIONS {
                for solve in &mut solves {
                    self.solve(solve);
                }
            }
            for body in self.bodies.iter_mut().flatten().filter(|body| !body.asleep) {
                body.at += body.velocity * h;
                body.turn = body.turn.spun(body.spin, h);
            }
        }
        for body in self.bodies.iter_mut().flatten().filter(|body| !body.asleep) {
            let still = body.velocity.len() < SLEEP_SPEED && body.spin.len() < SLEEP_SPIN && body.force == V::default();
            body.still_for = if still { body.still_for + STEP } else { 0.0 };
            if body.still_for >= SLEEP_AFTER {
                body.asleep = true;
                body.velocity = V::default();
                body.spin = V::default();
            }
        }
    }

    fn touches(&self, room: &[Fixed]) -> Vec<(Touch, Option<usize>)> {
        let mut all = Vec::new();
        for (a, body) in self.bodies.iter().enumerate() {
            let Some(body) = body else { continue };
            if !body.asleep {
                for (k, fixed) in room.iter().enumerate() {
                    let reach = body.reach() + PREDICTION;
                    let (_, _, depth) = from_box(body.at, fixed.min, fixed.max);
                    if depth < -reach {
                        continue;
                    }
                    let mut touch = |p: V, radius: f64| {
                        let (at, normal, depth) = from_box(p, fixed.min, fixed.max);
                        if depth + radius > -PREDICTION {
                            all.push((Touch { a, b: None, at, normal, depth: depth + radius }, Some(k)));
                        }
                    };
                    match body.shape {
                        Shape::Ball(r) => touch(body.at, r),
                        Shape::Cylinder { half, radius } => {
                            for p in rims(body, half, radius, |_| -UP) {
                                touch(p, 0.0);
                            }
                        }
                    }
                }
            }
            for (b, other) in self.bodies.iter().enumerate().skip(a + 1) {
                let Some(other) = other else { continue };
                let reach = body.reach() + other.reach() + PREDICTION;
                if (body.asleep && other.asleep) || (body.at - other.at).dot(body.at - other.at) > reach * reach {
                    continue;
                }
                pair(a, body, b, other, &mut all);
            }
        }
        all
    }

    fn prepare(&mut self, touches: Vec<(Touch, Option<usize>)>, room: &[Fixed], h: f64) -> Vec<Solve> {
        let mut solves = Vec::with_capacity(touches.len());
        for (touch, fixed) in touches {
            // What moves wakes what it touches.
            if let Some(b) = touch.b {
                let moving = |i: usize| {
                    let body = self.bodies[i].as_ref();
                    body.is_some_and(|body| !body.asleep && body.velocity.len() > SLEEP_SPEED)
                };
                let (a_moves, b_moves) = (moving(touch.a), moving(b));
                if let Some(body) = self.bodies[b].as_mut().filter(|body| body.asleep && a_moves) {
                    body.wake();
                }
                if let Some(body) = self.bodies[touch.a].as_mut().filter(|body| body.asleep && b_moves) {
                    body.wake();
                }
            }
            let Some(a) = self.bodies[touch.a].as_ref() else { continue };
            let b = touch.b.and_then(|b| self.bodies[b].as_ref());
            let other = fixed.map(|k| (room[k].friction, room[k].restitution));
            let (friction, restitution) = other.or(b.map(|b| (b.friction, b.restitution))).unwrap_or_default();
            let springy = BOUNCINESS * (a.restitution + restitution) / 2.0;
            let ra = touch.at - a.at;
            let rb = b.map(|b| touch.at - b.at).unwrap_or_default();
            let n = touch.normal;
            let t = n.cross(if n.0.abs() < 0.9 { V(1.0, 0.0, 0.0) } else { UP }).unit_or(UP);
            let tangent = [t, n.cross(t)];
            let mass = [n, tangent[0], tangent[1]].map(|d| {
                let own = |body: &Body, r: V| body.inverse_mass + body.inertia(r.cross(d)).cross(r).dot(d);
                let sum = [(Some(a), ra), (b, rb)]
                    .into_iter()
                    .filter_map(|(body, r)| body.filter(|body| !body.asleep).map(|body| own(body, r)))
                    .sum::<f64>();
                if sum > 0.0 { 1.0 / sum } else { 0.0 }
            });
            let mut solve = Solve {
                touch,
                ra,
                rb,
                tangent,
                mass,
                target: 0.0,
                friction: (a.friction + friction) / 2.0,
                pushed: 0.0,
                rubbed: [0.0; 2],
            };
            let closing = self.relative(&solve).dot(n);
            let depth = solve.touch.depth;
            solve.target = if depth < 0.0 {
                // Not there yet: it may close the gap and no more.
                depth / h
            } else {
                let bounce = if closing < -BOUNCE { -closing * springy } else { 0.0 };
                bounce.max((0.2 * (depth - SLOP) / h).clamp(0.0, 0.6))
            };
            solves.push(solve);
        }
        solves
    }

    fn relative(&self, solve: &Solve) -> V {
        let at = |i: usize, r: V| self.bodies[i].as_ref().map(|b| b.velocity + b.spin.cross(r)).unwrap_or_default();
        at(solve.touch.a, solve.ra) - solve.touch.b.map(|b| at(b, solve.rb)).unwrap_or_default()
    }

    fn push(&mut self, solve: &Solve, impulse: V) {
        let (a, b) = (solve.touch.a, solve.touch.b);
        for (i, r, sign) in [(Some(a), solve.ra, 1.0), (b, solve.rb, -1.0)] {
            let Some(body) = i.and_then(|i| self.bodies[i].as_mut()).filter(|body| !body.asleep) else { continue };
            body.velocity += impulse * (sign * body.inverse_mass);
            body.spin += body.inertia(r.cross(impulse)) * sign;
        }
    }

    fn solve(&mut self, solve: &mut Solve) {
        let n = solve.touch.normal;
        let wanted = (solve.target - self.relative(solve).dot(n)) * solve.mass[0];
        let pushed = (solve.pushed + wanted).max(0.0);
        self.push(solve, n * (pushed - solve.pushed));
        solve.pushed = pushed;

        let slide = self.relative(solve);
        let mut rubbed = solve.rubbed;
        for (i, t) in solve.tangent.iter().enumerate() {
            rubbed[i] -= slide.dot(*t) * solve.mass[i + 1];
        }
        let most = solve.friction * solve.pushed;
        let size = (rubbed[0] * rubbed[0] + rubbed[1] * rubbed[1]).sqrt();
        if size > most {
            let k = if size > 0.0 { most / size } else { 0.0 };
            rubbed = [rubbed[0] * k, rubbed[1] * k];
        }
        let impulse =
            solve.tangent[0] * (rubbed[0] - solve.rubbed[0]) + solve.tangent[1] * (rubbed[1] - solve.rubbed[1]);
        self.push(solve, impulse);
        solve.rubbed = rubbed;
    }
}

fn pair(a: usize, body: &Body, b: usize, other: &Body, all: &mut Vec<(Touch, Option<usize>)>) {
    let mut add = |a: usize, b: usize, at: V, normal: V, depth: f64| {
        if depth > -PREDICTION {
            all.push((Touch { a, b: Some(b), at, normal, depth }, None));
        }
    };
    match (body.shape, other.shape) {
        (Shape::Ball(ra), Shape::Ball(rb)) => {
            let off = body.at - other.at;
            let n = off.unit_or(UP);
            add(a, b, other.at + n * rb, n, ra + rb - off.len());
        }
        (Shape::Ball(r), Shape::Cylinder { half, radius }) => {
            let (n, depth) = from_cylinder(body.at, other, half, radius);
            add(a, b, body.at - n * r, n, depth + r);
        }
        (Shape::Cylinder { .. }, Shape::Ball(_)) => pair(b, other, a, body, all),
        (Shape::Cylinder { half: ha, radius: ra }, Shape::Cylinder { half: hb, radius: rb }) => {
            let (u, v) = (body.turn.turn(UP), other.turn.turn(UP));
            let (s, t) = nearest(body.at, u, ha, other.at, v, hb);
            let (pa, pb) = (body.at + u * s, other.at + v * t);
            let off = pa - pb;
            // Side against side: both points within the lengths.
            if s.abs() < ha - 1e-4 && t.abs() < hb - 1e-4 {
                let n = off.unit_or(V(1.0, 0.0, 0.0));
                add(a, b, (pa - n * ra + pb + n * rb) * 0.5, n, ra + rb - off.len());
                return;
            }
            // An end is in it: the rims of each against the solid of the other.
            let towards = |from: V, axis_at: V, axis: V, half: f64| {
                axis_at + axis * (from - axis_at).dot(axis).clamp(-half, half) - from
            };
            for p in rims(body, ha, ra, |c| towards(c, other.at, v, hb)) {
                let (n, depth) = from_cylinder(p, other, hb, rb);
                add(a, b, p, n, depth);
            }
            for p in rims(other, hb, rb, |c| towards(c, body.at, u, ha)) {
                let (n, depth) = from_cylinder(p, body, ha, ra);
                add(b, a, p, n, depth);
            }
        }
    }
}
