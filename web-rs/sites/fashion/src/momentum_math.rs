//! The momentum field's rigid bodies (`components/venture-fx/webgl/momentum-math.ts`): spheres for collision, each
//! with a velocity, an orientation and a spin, in a box.

/// Closing speed below which a contact is resting, not a bounce.
const REST_SPEED: f64 = 0.35;
const SLEEP_EPS: f64 = 0.05;
const SLEEP_AFTER: f64 = 0.5;
/// Stiffness of the hand's spring.
const DRAG_STIFFNESS: f64 = 22.0;
/// Fastest a throw may leave the hand.
const MAX_SPEED: f64 = 30.0;
const SUBSTEP: f64 = 1.0 / 120.0;
/// Per-substep spin kept at a resting contact.
const ROLL: f64 = 0.97;

pub type V = [f64; 3];

fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scaled(a: V, k: f64) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[derive(Clone, Copy)]
pub struct Body {
    pub p: V,
    pub v: V,
    /// Orientation quaternion (x, y, z, w).
    pub q: [f64; 4],
    pub w: V,
    pub r: f64,
    pub m: f64,
    /// Where the tether pulls it.
    pub home: V,
    /// Seconds it has been (nearly) still.
    idle: f64,
}

pub struct World {
    pub gravity: V,
    pub tether: f64,
    pub drag: f64,
    pub spin_drag: f64,
    pub restitution: f64,
    pub friction: f64,
    /// Half extents of the box.
    pub bounds: V,
}

/// A moving sphere that shoves what it meets.
#[derive(Clone, Copy, Default)]
pub struct Pointer {
    pub active: bool,
    pub p: V,
    pub v: V,
    pub r: f64,
}

impl Body {
    pub fn new(r: f64) -> Self {
        let m = (r * r * r).max(1e-6);
        Self { p: [0.0; 3], v: [0.0; 3], q: [0.0, 0.0, 0.0, 1.0], w: [0.0; 3], r, m, home: [0.0; 3], idle: 0.0 }
    }

    fn asleep(&self) -> bool {
        self.idle >= SLEEP_AFTER
    }

    /// An impulse at a point of the world: off centre it also spins the body.
    pub fn impulse(&mut self, j: V, at: V) {
        self.v = add(self.v, scaled(j, 1.0 / self.m));
        let inertia = 0.4 * self.m * self.r * self.r;
        self.w = add(self.w, scaled(cross(sub(at, self.p), j), 1.0 / inertia));
    }

    fn rotate(&mut self, dt: f64) {
        let [wx, wy, wz] = self.w;
        let [qx, qy, qz, qw] = self.q;
        let h = 0.5 * dt;
        let n = [
            qx + h * (wx * qw + wy * qz - wz * qy),
            qy + h * (wy * qw + wz * qx - wx * qz),
            qz + h * (wz * qw + wx * qy - wy * qx),
            qw + h * (-wx * qx - wy * qy - wz * qz),
        ];
        let len = n.iter().map(|c| c * c).sum::<f64>().sqrt();
        let len = if len == 0.0 { 1.0 } else { len };
        self.q = n.map(|c| c / len);
    }
}

pub fn wake(bodies: &mut [Body]) {
    for b in bodies {
        b.idle = 0.0;
    }
}

fn collide(a: &mut Body, b: &mut Body, restitution: f64, friction: f64) {
    let mut n = sub(b.p, a.p);
    let dist2 = dot(n, n);
    let reach = a.r + b.r;
    if dist2 >= reach * reach {
        return;
    }
    let mut dist = dist2.sqrt();
    if dist < 1e-9 {
        n = [1.0, 0.0, 0.0];
        dist = 0.0;
    } else {
        n = scaled(n, 1.0 / dist);
    }
    let (ia, ib) = (1.0 / a.m, 1.0 / b.m);
    let sum = ia + ib;
    let pen = reach - dist;
    a.p = sub(a.p, scaled(n, pen * (ia / sum)));
    b.p = add(b.p, scaled(n, pen * (ib / sum)));
    let vn = dot(sub(b.v, a.v), n);
    if vn >= 0.0 {
        return;
    }
    let resting = vn > -REST_SPEED;
    if !resting {
        a.idle = 0.0;
        b.idle = 0.0;
    }
    let j = (-(1.0 + if resting { 0.0 } else { restitution }) * vn) / sum;
    if resting {
        a.w = scaled(a.w, ROLL);
        b.w = scaled(b.w, ROLL);
    }
    let c = add(a.p, scaled(n, a.r));
    a.impulse(scaled(n, -j), c);
    b.impulse(scaled(n, j), c);
    if friction <= 0.0 {
        return;
    }
    // Friction against the slip of the two surfaces at the contact, spin included.
    let ra = scaled(n, a.r);
    let rb = sub(c, b.p);
    let slip = sub(add(b.v, cross(b.w, rb)), add(a.v, cross(a.w, ra)));
    let t = sub(slip, scaled(n, dot(slip, n)));
    let len = dot(t, t).sqrt();
    if len > 1e-6 {
        let jt = (friction * j).min(len / (3.5 * sum));
        let u = scaled(t, jt / len);
        a.impulse(u, c);
        b.impulse(scaled(u, -1.0), c);
    }
}

fn shove(b: &mut Body, p: &Pointer, restitution: f64) {
    let mut n = sub(b.p, p.p);
    let reach = b.r + p.r;
    let d2 = dot(n, n);
    if d2 >= reach * reach {
        return;
    }
    let d = d2.sqrt();
    let d = if d == 0.0 { 1e-9 } else { d };
    n = scaled(n, 1.0 / d);
    b.p = add(b.p, scaled(n, reach - d));
    let vn = dot(sub(b.v, p.v), n);
    if vn < 0.0 {
        b.idle = 0.0;
        let j = -(1.0 + restitution) * vn * b.m;
        let at = sub(b.p, scaled(n, b.r));
        b.impulse(scaled(n, j), at);
    }
}

fn walls(b: &mut Body, bounds: V, restitution: f64) {
    for (axis, half) in bounds.into_iter().enumerate() {
        let max = (half - b.r).max(0.0);
        let mut touched = false;
        if b.p[axis] > max {
            b.p[axis] = max;
            touched = true;
            if b.v[axis] > 0.0 {
                b.v[axis] = if b.v[axis] < REST_SPEED { 0.0 } else { -b.v[axis] * restitution };
            }
        } else if b.p[axis] < -max {
            b.p[axis] = -max;
            touched = true;
            if b.v[axis] < 0.0 {
                b.v[axis] = if b.v[axis] > -REST_SPEED { 0.0 } else { -b.v[axis] * restitution };
            }
        }
        if touched && b.v[axis] == 0.0 {
            b.w = scaled(b.w, ROLL);
        }
    }
}

fn substep(bodies: &mut [Body], dt: f64, o: &World, drag: Option<(usize, V)>, pointer: &Pointer) {
    let lin = (-o.drag * dt).exp();
    let ang = (-o.spin_drag * dt).exp();
    let mut from = Vec::with_capacity(bodies.len());
    for (i, b) in bodies.iter_mut().enumerate() {
        let held = drag.filter(|d| d.0 == i);
        if held.is_none() && b.asleep() {
            b.v = [0.0; 3];
            b.w = [0.0; 3];
            from.push(b.p);
            continue;
        }
        if let Some((_, to)) = held {
            b.idle = 0.0;
            b.v = sub(to, b.p).map(|d| (d * DRAG_STIFFNESS).clamp(-MAX_SPEED, MAX_SPEED));
        } else {
            let force = add(o.gravity, scaled(sub(b.home, b.p), o.tether));
            b.v = scaled(add(b.v, scaled(force, dt)), lin);
        }
        b.w = scaled(b.w, ang);
        from.push(b.p);
        b.p = add(b.p, scaled(b.v, dt));
        b.rotate(dt);
    }
    for i in 0..bodies.len() {
        let (head, tail) = bodies.split_at_mut(i + 1);
        for b in tail {
            collide(&mut head[i], b, o.restitution, o.friction);
        }
    }
    if pointer.active {
        for (i, b) in bodies.iter_mut().enumerate() {
            if drag.is_none_or(|d| d.0 != i) {
                shove(b, pointer, o.restitution);
            }
        }
    }
    for (b, from) in bodies.iter_mut().zip(from) {
        walls(b, o.bounds, o.restitution);
        if b.asleep() {
            continue;
        }
        // How far it really moved: a body nestled in a pile never reads a velocity of zero.
        let moved = scaled(sub(b.p, from), 1.0 / dt);
        let energy = dot(moved, moved) + dot(b.w, b.w);
        let away = if o.tether > 0.0 { dot(sub(b.home, b.p), sub(b.home, b.p)) } else { 0.0 };
        b.idle = if energy < SLEEP_EPS && away < 1e-3 { b.idle + dt } else { 0.0 };
    }
}

/// Advances the world by `dt` seconds (at most 1/20). The energy left, 0 once everything sleeps.
pub fn step(bodies: &mut [Body], dt: f64, o: &World, drag: Option<(usize, V)>, pointer: &Pointer) -> f64 {
    let total = dt.clamp(0.0, 0.05);
    let n = (total / SUBSTEP).ceil().max(1.0);
    for _ in 0..n as usize {
        substep(bodies, total / n, o, drag, pointer);
    }
    bodies.iter().filter(|b| !b.asleep()).map(|b| dot(b.v, b.v) + dot(b.w, b.w)).sum()
}

/// The one seeded RNG (`lib/core/rng.ts`).
pub fn mulberry32(seed: u32) -> impl FnMut() -> f64 {
    let mut s = seed;
    move || {
        s = s.wrapping_add(0x6d2b_79f5);
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// Starting places that do not overlap for bodies of these radii, from a seeded `rand`.
pub fn scatter(radii: &[f64], bounds: V, mut rand: impl FnMut() -> f64) -> Vec<V> {
    let mut placed: Vec<(V, f64)> = Vec::new();
    for &r in radii {
        let mut best = ([0.0; 3], f64::INFINITY);
        for _ in 0..40 {
            let x = (rand() * 2.0 - 1.0) * (bounds[0] - r).max(0.0);
            let y = (rand() * 2.0 - 1.0) * (bounds[1] - r).max(0.0);
            let z = (rand() * 2.0 - 1.0) * (bounds[2] - r).min(r).max(0.0);
            let overlap: f64 = placed
                .iter()
                .map(|(p, pr)| (pr + r - dot(sub(*p, [x, y, z]), sub(*p, [x, y, z])).sqrt()).max(0.0))
                .sum();
            if overlap < best.1 {
                best = ([x, y, z], overlap);
            }
            if overlap == 0.0 {
                break;
            }
        }
        placed.push((best.0, r));
    }
    placed.into_iter().map(|(p, _)| p).collect()
}

/// The velocity of a throw from the hand's samples `(time, place)` of the last 0.08s.
pub fn throw_velocity(samples: &[(f64, V)], now: f64) -> V {
    let mut recent = samples.iter().filter(|s| now - s.0 <= 0.08);
    let (Some(a), Some(b)) = (recent.next(), recent.next_back()) else { return [0.0; 3] };
    let dt = b.0 - a.0;
    if dt <= 1e-4 {
        return [0.0; 3];
    }
    let v = scaled(sub(b.1, a.1), 1.0 / dt);
    let speed = dot(v, v).sqrt();
    if speed > MAX_SPEED { scaled(v, MAX_SPEED / speed) } else { v }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers the TypeScript gives.
    #[test]
    fn the_seed_lays_the_tray_out_as_there() {
        let mut rand = mulberry32(7);
        assert_eq!([rand(), rand(), rand()], [0.011704753153026104, 0.06195825757458806, 0.97690763277933]);
        let spots = scatter(&[0.6, 0.54], [4.0, 2.8, 1.6], mulberry32(7));
        let there = [
            [-3.3204076785594223, -1.9273836666718123, 0.572289159335196],
            [1.377278643529862, 0.09693261376582085, -0.10203657690435648],
        ];
        for (a, b) in spots.iter().flatten().zip(there.iter().flatten()) {
            assert!((a - b).abs() < 1e-9, "{a} {b}");
        }
    }
}
