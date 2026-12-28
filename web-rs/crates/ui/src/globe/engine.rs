//! The globe's physics and rotation (`lib/globe/engine.ts`). One step: ripples age and the wobble springs back, the
//! dough advances, a settle rides its spring or the globe coasts, the destinations are projected and one in the reticle
//! is locked, a hold or the idle drift moves it, and the dwell ring fills. The ripple, wobble and dough are drawn only:
//! they never reach the hit test.

use std::f64::consts::PI;

use super::dough::Dough;
use super::fluid::{
    DECELERATION, RIPPLE_LIFE, Spring, VelocityTracker, decay, project_distance, ripple_wave, smoothstep, spring,
    spring_step, unproject_sphere,
};
use super::math::{acos, exp, hypot, hypot3};
use super::points::Point;
use super::trackball::{Mat3, Quat, drag_rotvec, from_rotvec, matrix_of, mul, normalize, rotvec_of, to_front};

const DEG: f64 = PI / 180.0;

/// Deg/s of spin per pixel scrolled under a docked globe, and the most a scroll can give.
const SCROLL_SPIN: f64 = 4.0;
pub const SCROLL_SPIN_MAX: f64 = 220.0;
/// Idle drift, deg/s, until the visitor first takes hold.
pub const IDLE_SPIN: f64 = 5.5;
/// How long an ambient globe that was let go of sits still before it may drift again, ms.
pub const AMBIENT_RESUME_MS: f64 = 4000.0;
/// The hold required after an exploratory approach, and after a decisive flick.
pub const DWELL_MS: f64 = 620.0;
const DWELL_MIN_MS: f64 = 260.0;
const BROWSING_SPEED: f64 = 150.0;
const DECISIVE_SPEED: f64 = 620.0;
/// The ring drains faster than it fills, so a mis-lock costs nothing.
const DRAIN_SCALE: f64 = 0.42;
const MAX_SPIN: f64 = 900.0;
/// Perspective, as a multiple of the stage's width.
pub const PERSP: f64 = 3.1;
/// Foreshortening at depth `z` on the unit sphere.
pub fn k_at(z: f64) -> f64 {
    PERSP / (PERSP - z * 0.5)
}
/// The reticle's radius on the unit sphere.
pub const RETICLE: f64 = 0.26;
pub const MAX_RIPPLES: usize = 3;
const WOBBLE_DEG: f64 = 5.5;
const WOBBLE_REST: f64 = 0.02;
/// A pointer that has not moved for this long is stationary.
const STATIONARY_MS: f64 = 110.0;

fn settle_spring() -> Spring {
    spring(0.62, 0.1, 1.0)
}

#[derive(Clone, Copy)]
struct Ripple {
    b: [f64; 3],
    t0: f64,
}

#[derive(Clone, Copy, Default)]
struct Wobble {
    yaw: f64,
    v_yaw: f64,
    pitch: f64,
    v_pitch: f64,
}

fn apply(m: &Mat3, b: [f64; 3]) -> [f64; 3] {
    [
        m[0] * b[0] + m[1] * b[1] + m[2] * b[2],
        m[3] * b[0] + m[4] * b[1] + m[5] * b[2],
        m[6] * b[0] + m[7] * b[1] + m[8] * b[2],
    ]
}

/// `q` turned by the view-space rotation vector `v`.
fn turn(q: &mut Quat, v: [f64; 3]) {
    if v != [0.0; 3] {
        *q = normalize(mul(from_rotvec(v[0], v[1], v[2]), *q));
    }
}

/// The orientation that brings body point `b` to dead centre from `q` by the shortest turn (no twist).
fn facing(q: Quat, b: [f64; 3]) -> Quat {
    let [x, y, z] = apply(&matrix_of(q), b);
    normalize(mul(to_front(x, y, z), q))
}

pub struct Engine {
    pub q: Quat,
    pub w: [f64; 3],
    /// The drawn rotation, row-major: the real one plus the wobble.
    pub draw_m: Mat3,
    points: Vec<Point>,
    /// Each destination's true projection (view space, unit sphere), after `step`.
    pub view: Vec<[f64; 3]>,
    /// The destination inside the reticle.
    pub lock: Option<usize>,
    /// The dwell ring, 0 to 1, and whether it is full.
    pub fill: f64,
    pub ready: bool,
    pub dough: Dough,
    /// True while the dough is deformed.
    pub soft: bool,
    /// A docked globe drifts until taken hold of, and drifts again after `AMBIENT_RESUME_MS`.
    pub ambient: bool,
    pub touched: bool,
    /// A fine pointer rests on the globe: the drift pauses.
    pub hovering: bool,
    pub dragging: bool,
    pub held: bool,
    ripples: Vec<Ripple>,
    wobble: Option<Wobble>,
    settle: Option<Quat>,
    grab_at: (f64, f64),
    spin_v: [VelocityTracker; 3],
    turned: [f64; 3],
    peak_speed: f64,
    dwell: f64,
    last_move_at: f64,
    last: f64,
    dirty: bool,
    lock_was: Option<usize>,
}

pub struct Stepped {
    /// What is drawn changed.
    pub painted: bool,
    /// Step again next frame.
    pub busy: bool,
}

fn point(p: &Point) -> [f64; 3] {
    [p.bx, p.by, p.bz]
}

impl Engine {
    pub fn new(points: Vec<Point>) -> Self {
        let q = super::trackball::IDENTITY;
        let mut engine = Self {
            q,
            w: [0.0; 3],
            draw_m: matrix_of(q),
            view: vec![[0.0; 3]; points.len()],
            points,
            lock: None,
            fill: 0.0,
            ready: false,
            dough: Dough::default(),
            soft: false,
            ambient: true,
            touched: false,
            hovering: false,
            dragging: false,
            held: false,
            ripples: Vec::new(),
            wobble: None,
            settle: None,
            grab_at: (0.0, 0.0),
            spin_v: Default::default(),
            turned: [0.0; 3],
            peak_speed: 0.0,
            dwell: DWELL_MS,
            last_move_at: 0.0,
            last: 0.0,
            dirty: true,
            lock_was: None,
        };
        engine.project(matrix_of(q));
        engine
    }

    pub fn points(&self) -> &[Point] {
        &self.points
    }

    fn project(&mut self, m: Mat3) {
        let mut lock_d = f64::INFINITY;
        self.lock = None;
        for (i, (p, out)) in self.points.iter().zip(&mut self.view).enumerate() {
            *out = apply(&m, point(p));
            let [x, y, z] = *out;
            if z <= 0.0 {
                continue;
            }
            let d = hypot(x, y);
            if d < RETICLE && d < lock_d {
                lock_d = d;
                self.lock = Some(i);
            }
        }
    }

    /// Something outside changed what is drawn: repaint on the next step.
    pub fn invalidate(&mut self) {
        self.dirty = true;
    }

    /// Turns at once so destination `i` faces the viewer.
    pub fn orient(&mut self, i: usize) {
        let Some(p) = self.points.get(i) else { return };
        self.q = facing(self.q, point(p));
        self.w = [0.0; 3];
        self.settle = None;
        self.dirty = true;
    }

    /// Glides until destination `i` faces the viewer.
    pub fn face(&mut self, i: usize) {
        let Some(p) = self.points.get(i) else { return };
        self.settle = Some(facing(self.q, point(p)));
        self.w = [0.0; 3];
        self.touched = true;
        self.dirty = true;
    }

    /// A poke at (x, y) radii from the centre: it rocks the ball (most at the limb), shoves the dough and starts a
    /// ripple kept in body space, so the wave travels with the surface.
    pub fn strike(&mut self, x: f64, y: f64, now: f64) {
        let Some(hit) = unproject_sphere(x, y, PERSP) else { return };
        let kick = wobble_spring().1;
        let w = self.wobble.get_or_insert_with(Wobble::default);
        w.v_yaw -= hit[0] * WOBBLE_DEG * kick;
        w.v_pitch += hit[1] * WOBBLE_DEG * kick;
        self.dough.nudge(-hit[0] * 8.0, hit[1] * 8.0, 1.1);
        let m = matrix_of(self.q);
        // The transpose un-rotates.
        let b = [
            m[0] * hit[0] + m[3] * hit[1] + m[6] * hit[2],
            m[1] * hit[0] + m[4] * hit[1] + m[7] * hit[2],
            m[2] * hit[0] + m[5] * hit[1] + m[8] * hit[2],
        ];
        while self.ripples.len() >= MAX_RIPPLES {
            self.ripples.remove(0);
        }
        self.ripples.push(Ripple { b, t0: now });
        self.dirty = true;
    }

    /// Takes hold at (x, y). A press is a poke that does not let go.
    pub fn grab(&mut self, x: f64, y: f64, now: f64) {
        self.strike(x, y, now);
        self.grab_at = (x, y);
        self.dough.grab(x, y);
        self.dragging = true;
        self.held = true;
        if self.settle.is_none() {
            self.peak_speed = 0.0;
        }
        self.w = [0.0; 3];
        self.settle = None;
        self.touched = true;
        self.last_move_at = now;
        self.turned = [0.0; 3];
        for v in &mut self.spin_v {
            v.reset();
            v.add(0.0, now);
        }
    }

    /// The held pointer is now at (x, y).
    pub fn drag_to(&mut self, x: f64, y: f64, now: f64) {
        if !self.dragging {
            return;
        }
        self.last_move_at = now;
        let v = drag_rotvec(self.grab_at.0, self.grab_at.1, x, y);
        self.grab_at = (x, y);
        turn(&mut self.q, v);
        for ((acc, v), tracker) in self.turned.iter_mut().zip(v).zip(&mut self.spin_v) {
            *acc += v;
            tracker.add(*acc, now);
        }
        let speed = hypot3(self.spin_v[0].get(), self.spin_v[1].get(), self.spin_v[2].get());
        self.peak_speed = self.peak_speed.max(speed);
        self.dirty = true;
    }

    /// Lets go. With `commit` and the ring full on a lock, returns that destination: the caller navigates. Otherwise
    /// the globe is thrown, and settles on a destination its projected rest would put in the reticle.
    pub fn release(&mut self, commit: bool) -> Option<usize> {
        if !self.dragging {
            return None;
        }
        self.dragging = false;
        self.held = false;
        self.dough.release();
        if commit && self.ready && self.lock.is_some() {
            return self.lock;
        }
        for (w, v) in self.w.iter_mut().zip(&self.spin_v) {
            *w = v.get();
        }
        let speed = hypot3(self.w[0], self.w[1], self.w[2]);
        if speed > MAX_SPIN {
            self.w = self.w.map(|w| w * MAX_SPIN / speed);
        }
        let spin = speed.min(MAX_SPIN);
        let coast = if spin > 1e-6 { project_distance(spin, DECELERATION) / spin } else { 0.0 };
        let mut projected = self.q;
        turn(&mut projected, self.w.map(|w| w * coast));
        let m = matrix_of(projected);
        let mut best = None;
        let mut best_d = RETICLE;
        for p in &self.points {
            let [x, y, z] = apply(&m, point(p));
            if z <= 0.0 {
                continue;
            }
            let d = hypot(x, y);
            if d < best_d {
                best_d = d;
                best = Some(point(p));
            }
        }
        self.settle = best.map(|b| facing(projected, b));
        self.dirty = true;
        None
    }

    /// The hold ended without a release: the ring drains; the globe is not thrown.
    pub fn drop_hold(&mut self) {
        if !self.dragging && !self.held {
            return;
        }
        self.dragging = false;
        self.held = false;
        self.dough.release();
    }

    /// The page scrolled by `dy` px under a docked globe.
    pub fn scroll(&mut self, dy: f64) {
        if dy == 0.0 || self.dragging || self.settle.is_some() {
            return;
        }
        self.w[1] = (self.w[1] + dy * SCROLL_SPIN).clamp(-SCROLL_SPIN_MAX, SCROLL_SPIN_MAX);
    }

    /// The globe was put down at `now`.
    pub fn rested(&mut self, now: f64) {
        self.last_move_at = now;
    }

    /// May the idle drift advance?
    pub fn drifts(&self) -> bool {
        !self.touched && !self.hovering
    }

    /// Ms until an ambient globe that was let go of may drift again, or 0.
    pub fn let_go_in(&self, now: f64) -> f64 {
        if !self.ambient || !self.touched {
            return 0.0;
        }
        (self.last_move_at + AMBIENT_RESUME_MS + 1.0 - now).max(0.0)
    }

    /// The radial swell of body point `b` from the live ripples.
    pub fn wave_at(&self, p: &Point, now: f64) -> f64 {
        self.ripples
            .iter()
            .map(|r| {
                let c = (p.bx * r.b[0] + p.by * r.b[1] + p.bz * r.b[2]).clamp(-1.0, 1.0);
                ripple_wave((now - r.t0) / 1000.0, acos(c))
            })
            .sum()
    }

    /// The live ripples for the shader, in view space: (x, y, z, age in seconds) each, age -1 for an empty slot.
    pub fn ripples_into(&self, out: &mut [f32; MAX_RIPPLES * 4], now: f64) {
        for (i, o) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            match self.ripples.get(i) {
                Some(r) => {
                    let v = apply(&self.draw_m, r.b);
                    *o = [v[0] as f32, v[1] as f32, v[2] as f32, ((now - r.t0) / 1000.0) as f32];
                }
                None => *o = [0.0, 0.0, 0.0, -1.0],
            }
        }
    }

    pub fn rippling(&self) -> bool {
        !self.ripples.is_empty()
    }

    /// Advances to `now` (ms). `tick` is the seconds of idle drift due, or 0.
    pub fn step(&mut self, now: f64, tick: f64, focus_inside: bool) -> Stepped {
        let dt = if self.last != 0.0 { ((now - self.last) / 1000.0).min(0.05) } else { 1.0 / 60.0 };
        self.last = now;
        let stationary = now - self.last_move_at > STATIONARY_MS;

        // 1. Ripples age; the wobble springs back.
        if !self.ripples.is_empty() {
            self.ripples.retain(|r| (now - r.t0) / 1000.0 < RIPPLE_LIFE);
            self.dirty = true;
        }
        if let Some(wob) = &mut self.wobble {
            let s = wobble_spring().0;
            (wob.yaw, wob.v_yaw) = spring_step(wob.yaw, wob.v_yaw, 0.0, s, dt);
            (wob.pitch, wob.v_pitch) = spring_step(wob.pitch, wob.v_pitch, 0.0, s, dt);
            if [wob.yaw, wob.pitch, wob.v_yaw, wob.v_pitch].iter().all(|v| v.abs() < WOBBLE_REST) {
                self.wobble = None;
            }
            self.dirty = true;
        }

        // 2. The dough. A drag carries the material under the finger with the finger's own motion.
        if self.dragging {
            let vx = if stationary { 0.0 } else { self.spin_v[1].get() * DEG };
            let vy = if stationary { 0.0 } else { -self.spin_v[0].get() * DEG };
            self.dough.drag(self.grab_at.0, self.grab_at.1, vx, vy);
        }
        self.soft = self.dough.step(dt);
        if self.soft {
            self.dirty = true;
        }

        // 3. A settle: the error to the target as a rotation vector, each component on the one spring.
        if !self.dragging
            && let Some(target) = self.settle
        {
            let inverse = [target[0], -target[1], -target[2], -target[3]];
            let mut error = rotvec_of(mul(self.q, inverse));
            let mut rest = true;
            let s = settle_spring();
            for (e, w) in error.iter_mut().zip(&mut self.w) {
                (*e, *w) = spring_step(*e, *w, 0.0, s, dt);
                rest &= e.abs() < 0.05 && w.abs() < 2.0;
            }
            if rest {
                self.q = target;
                self.w = [0.0; 3];
                self.settle = None;
            } else {
                self.q = normalize(mul(from_rotvec(error[0], error[1], error[2]), target));
            }
            self.dirty = true;
        }

        // 4. The free coast, on friction.
        if !self.dragging && self.settle.is_none() {
            let speed = hypot3(self.w[0], self.w[1], self.w[2]);
            if speed > 0.0 {
                if speed < 1.0 {
                    self.w = [0.0; 3];
                } else {
                    let v = self.w.map(|w| w * dt);
                    turn(&mut self.q, v);
                    let k = decay(dt * 1000.0);
                    self.w = self.w.map(|w| w * k);
                }
                self.dirty = true;
            }
        }

        // 5. Project.
        self.project(matrix_of(self.q));

        // 6. Move in response: an ambient globe lets go; a hold eases the lock to centre; an untouched globe drifts.
        if self.ambient
            && self.touched
            && !self.dragging
            && self.settle.is_none()
            && self.w == [0.0; 3]
            && self.fill == 0.0
            && now - self.last_move_at > AMBIENT_RESUME_MS
            && !focus_inside
        {
            self.touched = false;
        }
        let mut moved = false;
        let lock = self.lock.filter(|_| self.touched && self.settle.is_none() && stationary && self.held);
        if let Some(i) = lock {
            let [x, y, z] = self.view[i];
            let v = rotvec_of(to_front(x, y, z));
            if hypot3(v[0], v[1], v[2]) > 0.05 {
                let k = 1.0 - exp(-9.0 * dt);
                turn(&mut self.q, v.map(|v| v * k));
                moved = true;
            }
        } else if self.drifts() && tick > 0.0 {
            turn(&mut self.q, [0.0, IDLE_SPIN * tick, 0.0]);
            moved = true;
        }
        if moved {
            self.dirty = true;
            self.project(matrix_of(self.q));
        }

        // The drawn rotation: the real one plus the wobble.
        let painted = self.dirty;
        if painted {
            let mut drawn = self.q;
            if let Some(wob) = self.wobble {
                turn(&mut drawn, [wob.pitch, wob.yaw, 0.0]);
            }
            self.draw_m = matrix_of(drawn);
            self.dirty = false;
        }

        // 7. The dwell ring. A destination arriving in the reticle starts from empty; losing the lock only drains.
        let speed = hypot3(self.w[0], self.w[1], self.w[2]);
        self.peak_speed = self.peak_speed.max(speed);
        if self.lock != self.lock_was {
            if self.lock.is_some() {
                self.fill = 0.0;
                let confidence = smoothstep(BROWSING_SPEED, DECISIVE_SPEED, self.peak_speed);
                self.dwell = DWELL_MS + (DWELL_MIN_MS - DWELL_MS) * confidence;
            }
            self.lock_was = self.lock;
            self.ready = false;
        }
        let holding = self.held && self.lock.is_some();
        let change = dt * 1000.0 / if holding { self.dwell } else { -self.dwell * DRAIN_SCALE };
        self.fill = (self.fill + change).clamp(0.0, 1.0);
        self.ready = self.fill >= 1.0;

        let busy = self.dragging
            || self.held
            || self.settle.is_some()
            || speed > 0.0
            || !self.ripples.is_empty()
            || self.wobble.is_some()
            || self.soft
            || self.fill != 0.0;
        if !busy {
            self.last = 0.0;
        }
        Stepped { painted, busy }
    }
}

/// The wobble's under-damped spring, and the velocity that kicks it to one degree.
fn wobble_spring() -> (Spring, f64) {
    let s = spring(0.78, 0.62, 1.0);
    let omega = (s.stiffness / s.mass).sqrt();
    let zeta = s.damping / (2.0 * (s.stiffness * s.mass).sqrt());
    (s, omega * (1.0 - zeta * zeta).max(0.01).sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::globe::points::place_points;

    const FRAME: f64 = 1000.0 / 60.0;

    fn run(e: &mut Engine, from: f64, ms: f64) -> (f64, bool) {
        let (mut t, mut busy) = (from, false);
        while t < from + ms {
            busy = e.step(t, 0.0, false).busy;
            t += FRAME;
        }
        (t, busy)
    }

    fn settle(e: &mut Engine, from: f64) -> f64 {
        let mut t = from;
        for _ in 0..60 * 30 {
            t += FRAME;
            if !e.step(t, 0.0, false).busy {
                return t;
            }
        }
        panic!("the globe never came to rest");
    }

    fn front() -> Engine {
        Engine::new(vec![Point { bx: 0.0, by: 0.0, bz: 1.0 }])
    }

    fn speed(e: &Engine) -> f64 {
        hypot3(e.w[0], e.w[1], e.w[2])
    }

    fn close(a: f64, b: f64, within: f64) {
        assert!((a - b).abs() < within, "{a} is not {b}");
    }

    #[test]
    fn places_destinations_deterministically_on_the_unit_sphere() {
        let a = place_points(5);
        assert!(a == place_points(5));
        for p in a {
            close(hypot3(p.bx, p.by, p.bz), 1.0, 1e-10);
        }
    }

    #[test]
    fn is_at_rest_when_nothing_has_touched_it() {
        assert!(!Engine::new(place_points(5)).step(1000.0, 0.0, false).busy);
    }

    #[test]
    fn a_drag_keeps_the_point_under_the_finger() {
        let mut e = front();
        e.grab(0.0, 0.0, 0.0);
        e.drag_to(0.3, 0.0, 16.0);
        e.step(32.0, 0.0, false);
        close(e.view[0][0], 0.3, 1e-5);
        close(e.view[0][1], 0.0, 1e-5);
    }

    #[test]
    fn a_release_throws_it_and_it_comes_to_rest_by_itself() {
        let mut e = Engine::new(Vec::new());
        e.grab(-0.4, 0.0, 0.0);
        let mut t = 0.0;
        for i in 1..=6 {
            t = f64::from(i) * 16.0;
            e.drag_to(-0.4 + f64::from(i) * 0.1, 0.0, t);
            e.step(t, 0.0, false);
        }
        assert_eq!(e.release(true), None);
        let at_release = speed(&e);
        assert!(at_release > 50.0);
        let (t, busy) = run(&mut e, t, 200.0);
        assert!(busy && speed(&e) < at_release);
        settle(&mut e, t);
        assert_eq!(speed(&e), 0.0);
    }

    #[test]
    fn locks_the_destination_inside_the_reticle() {
        let mut e = Engine::new(place_points(5));
        e.orient(2);
        e.step(0.0, 0.0, false);
        assert_eq!(e.lock, Some(2));
        assert!(hypot(e.view[2][0], e.view[2][1]) < RETICLE);
    }

    #[test]
    fn nothing_navigates_without_a_deliberate_hold() {
        let mut e = Engine::new(place_points(5));
        e.orient(1);
        e.step(0.0, 0.0, false);
        e.grab(0.0, 0.0, 0.0);
        let (t, _) = run(&mut e, 16.0, DWELL_MS / 3.0);
        assert!(e.fill > 0.0 && !e.ready);
        assert_eq!(e.release(true), None);
        let drained = settle(&mut e, t);
        assert_eq!(e.fill, 0.0);
        e.grab(0.0, 0.0, drained);
        run(&mut e, drained + 16.0, DWELL_MS + 200.0);
        assert!(e.ready);
        assert_eq!(e.release(true), Some(1));
    }

    #[test]
    fn a_cancelled_press_never_navigates() {
        let mut e = Engine::new(place_points(5));
        e.orient(0);
        e.step(0.0, 0.0, false);
        e.grab(0.0, 0.0, 0.0);
        run(&mut e, 16.0, DWELL_MS + 200.0);
        assert!(e.ready);
        assert_eq!(e.release(false), None);
    }

    #[test]
    fn keyboard_focus_glides_to_the_destination() {
        let mut e = Engine::new(place_points(5));
        e.face(4);
        settle(&mut e, 0.0);
        close(e.view[4][2], 1.0, 1e-3);
        assert_eq!(e.lock, Some(4));
    }

    #[test]
    fn a_scroll_kicks_the_spin_about_the_vertical_bounded() {
        let mut e = Engine::new(Vec::new());
        e.scroll(30.0);
        assert_eq!(e.w[1], 120.0);
        e.scroll(100_000.0);
        assert_eq!((e.w[0], e.w[1]), (0.0, SCROLL_SPIN_MAX));
        settle(&mut e, 0.0);
    }

    #[test]
    fn drifts_until_taken_hold_of_and_again_once_let_go() {
        let mut e = front();
        e.step(0.0, 1.0, false);
        close(e.view[0][0].asin().to_degrees(), IDLE_SPIN, 1e-3);
        e.grab(0.0, 0.0, 100.0);
        e.release(false);
        let rest = settle(&mut e, 100.0);
        let before = e.view[0][0];
        e.step(rest + 16.0, 1.0, false);
        close(e.view[0][0], before, 1e-6);
        assert!(e.let_go_in(rest) > 0.0);
        let later = 100.0 + AMBIENT_RESUME_MS + 50.0;
        e.step(later, 0.0, false);
        e.step(later + 16.0, 1.0, false);
        assert!((e.view[0][0] - before).abs() > 1e-3);
    }

    #[test]
    fn an_open_globe_that_was_touched_does_not_drift_again() {
        let mut e = front();
        e.ambient = false;
        e.face(0);
        let rest = settle(&mut e, 0.0);
        let before = e.view[0][0];
        e.step(rest + AMBIENT_RESUME_MS * 2.0, 1.0, false);
        close(e.view[0][0], before, 1e-6);
    }

    #[test]
    fn a_poke_ripples_rocks_and_dents_and_all_of_it_dies_away() {
        let mut e = front();
        e.step(0.0, 0.0, false);
        e.strike(0.5, 0.2, 0.0);
        assert!(e.step(16.0, 0.0, false).busy);
        assert!(e.rippling() && e.soft);
        close(e.view[0][0], 0.0, 1e-10);
        close(e.view[0][1], 0.0, 1e-10);
        run(&mut e, 32.0, 120.0);
        assert!(e.draw_m[2].abs() + e.draw_m[5].abs() > 1e-4);
        let mut out = [0.0; 12];
        e.ripples_into(&mut out, 500.0);
        close(f64::from(out[3]), 0.5, 1e-5);
        assert_eq!(out[7], -1.0);
        let rest = settle(&mut e, 150.0);
        assert!(rest > RIPPLE_LIFE * 1000.0 && !e.rippling() && !e.soft);
        assert_eq!(e.wave_at(&Point { bx: 0.0, by: 0.0, bz: 1.0 }, rest), 0.0);
    }

    #[test]
    fn a_poke_off_the_ball_does_nothing() {
        let mut e = Engine::new(Vec::new());
        e.strike(1.4, 0.0, 0.0);
        assert!(!e.step(16.0, 0.0, false).busy);
    }

    /// The numbers the TypeScript engine gives for the same script (14 destinations).
    #[test]
    fn follows_the_typescript_engine() {
        let mut e = Engine::new(place_points(14));
        let mut t = 1000.0;
        let go = |e: &mut Engine, t: &mut f64, n: usize, tick: f64| {
            for _ in 0..n {
                *t += FRAME;
                e.step(*t, tick, false);
            }
        };
        let check = |e: &Engine, q: [f64; 4], w: [f64; 3], lock: Option<usize>, cell: [f64; 3]| {
            for (a, b) in e.q.iter().zip(q) {
                close(*a, b, 1e-4);
            }
            for (a, b) in e.w.iter().zip(w) {
                close(*a, b, 1e-2);
            }
            assert_eq!(e.lock, lock);
            for (a, b) in e.dough.field[1180 * 4..].iter().zip(cell) {
                close(f64::from(*a), b, 1e-4);
            }
        };
        go(&mut e, &mut t, 3, 0.1);
        check(&e, [0.999896, 0.0, 0.014398, 0.0], [0.0; 3], None, [0.0; 3]);
        e.grab(-0.3, 0.1, t);
        for i in 1..=8 {
            t += 16.0;
            e.drag_to(-0.3 + f64::from(i) * 0.08, 0.1 - f64::from(i) * 0.02, t);
            e.step(t, 0.0, false);
        }
        check(&e, [0.939315, 0.079972, 0.33353, -0.007007], [0.0; 3], None, [0.270543, -0.044452, -0.096552]);
        e.release(true);
        go(&mut e, &mut t, 12, 0.0);
        check(
            &e,
            [0.704715, 0.168692, 0.688984, -0.014826],
            [48.2595, 195.0327, -4.8045],
            None,
            [0.126413, -0.02021, -0.028353],
        );
        go(&mut e, &mut t, 300, 0.0);
        check(&e, [-0.104088, 0.239378, 0.965101, -0.021078], [0.0; 3], None, [0.002812, -0.000658, 0.000107]);
        e.face(5);
        go(&mut e, &mut t, 9, 0.0);
        check(
            &e,
            [-0.195091, 0.235209, 0.951632, -0.03182],
            [10.1562, 80.6769, 0.0],
            Some(5),
            [0.002489, -0.000583, 0.000095],
        );
        e.scroll(20.0);
        go(&mut e, &mut t, 400, 0.0);
        check(&e, [-0.293334, 0.22828, 0.927344, -0.043329], [0.0; 3], Some(5), [0.0; 3]);
    }
}
