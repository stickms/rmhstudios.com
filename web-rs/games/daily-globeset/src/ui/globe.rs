//! The globe (`GlobeSetGlobe.tsx`): a sphere turned by the finger, which coasts, and the cage drawn under the cards.

use kit::Cx;

use crate::engine::globe::{self as geo, PITCH_LIMIT, PITCH_RUBBER, ROT_PER_PX};

/// Below this the coast has stopped.
const REST_DEG_PER_S: f64 = 4.0;
/// Fraction of the remaining turn covered in a frame, towards a focused card.
const GLIDE: f64 = 0.16;
/// Pointer travel below which a gesture is still a press.
const TAP_SLOP: f64 = 8.0;
/// `DECELERATION.normal`, for each millisecond.
const DECELERATION: f64 = 0.998;
const WINDOW_MS: f64 = 100.0;

#[derive(Default)]
pub struct Globe {
    pub yaw: f64,
    pub pitch: f64,
    /// The turn the gyroscope gives on top, while it drives the globe.
    attitude: Option<[f64; 4]>,
    vel: (f64, f64),
    glide: Option<(f64, f64)>,
    dragging: bool,
    moved: f64,
    last: Option<(f64, f64)>,
    then: f64,
    samples: Vec<(f64, f64, f64)>,
}

/// `rubberBandClamp`.
fn rubber(value: f64, limit: f64) -> f64 {
    let band = |x: f64| x.signum() * (x.abs() * PITCH_RUBBER * 0.55) / (PITCH_RUBBER + 0.55 * x.abs());
    if value < -limit {
        -limit + band(value + limit)
    } else if value > limit {
        limit + band(value - limit)
    } else {
        value
    }
}

impl Globe {
    /// Where a direction of the sphere shows.
    pub fn view(&self, n: geo::Vec3) -> geo::Vec3 {
        let v = geo::to_view(n, self.yaw, self.pitch);
        self.attitude.map_or(v, |q| geo::rotate(q, v))
    }

    /// The gyroscope's turn. When it ends, the point that faces the reader stays there; the roll is lost.
    pub fn tilt(&mut self, to: Option<[f64; 4]>) {
        if let (Some([x, y, z, w]), None) = (self.attitude, to) {
            let front = geo::rotate([-x, -y, -z, w], geo::Vec3 { x: 0.0, y: 0.0, z: 1.0 });
            let (yaw, pitch) = geo::face_front(geo::from_view(front, self.yaw, self.pitch));
            (self.yaw, self.pitch) = (geo::wrap_degrees(yaw), pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT));
        }
        self.attitude = to;
    }

    pub fn down<M>(&mut self, cx: &mut Cx<M>) {
        (self.dragging, self.moved, self.glide) = (true, 0.0, None);
        self.vel = (0.0, 0.0);
        self.last = cx.hands.at;
        self.then = cx.now;
        self.samples.clear();
        if let Some((x, y)) = self.last {
            self.samples.push((cx.now, x, y));
        }
    }

    /// The press that is ending was a drag.
    pub fn dragged(&self) -> bool {
        self.moved > TAP_SLOP
    }

    /// Turns until board place `at` faces the reader.
    pub fn face(&mut self, at: usize) {
        if self.dragging {
            return;
        }
        let (yaw, pitch) = geo::face_front(geo::slot(at));
        self.glide = Some((geo::wrap_degrees(yaw), pitch));
        self.vel = (0.0, 0.0);
    }

    pub fn moving(&self) -> bool {
        self.dragging
            || self.glide.is_some()
            || self.vel.0.hypot(self.vel.1) > REST_DEG_PER_S
            || self.pitch.abs() > PITCH_LIMIT
    }

    pub fn frame<M>(&mut self, cx: &mut Cx<M>) {
        let dt = ((cx.now - self.then) / 1000.0).clamp(0.0, 0.05);
        self.then = cx.now;
        if self.dragging {
            if let (Some((x, y)), Some((lx, ly))) = (cx.hands.at, self.last) {
                let (dx, dy) = (x - lx, y - ly);
                self.moved += dx.abs() + dy.abs();
                if dx != 0.0 || dy != 0.0 {
                    self.yaw = geo::wrap_degrees(self.yaw + dx * ROT_PER_PX);
                    // Dragging down tips the front face down, which is a negative pitch.
                    self.pitch = rubber(self.pitch - dy * ROT_PER_PX, PITCH_LIMIT);
                }
                self.last = Some((x, y));
                self.samples.push((cx.now, x, y));
                while self.samples.len() > 2 && self.samples[0].0 < cx.now - WINDOW_MS {
                    self.samples.remove(0);
                }
            } else {
                self.last = cx.hands.at;
            }
            if !cx.hands.down {
                self.dragging = false;
                if let (Some(&(t0, x0, y0)), Some(&(t1, x1, y1))) = (self.samples.first(), self.samples.last())
                    && t1 > t0
                {
                    let k = 1000.0 / (t1 - t0) * ROT_PER_PX;
                    self.vel = ((x1 - x0) * k, -(y1 - y0) * k);
                }
                // The click came before this frame: the next press starts anew.
                self.moved = 0.0;
            }
            return;
        }
        if let Some((yaw, pitch)) = self.glide {
            let dy = geo::wrap_degrees(yaw - self.yaw);
            let dp = pitch - self.pitch;
            if dy.abs() < 0.05 && dp.abs() < 0.05 {
                (self.yaw, self.pitch, self.glide) = (yaw, pitch, None);
            } else {
                self.yaw += dy * GLIDE;
                self.pitch += dp * GLIDE;
            }
            return;
        }
        if self.vel.0.hypot(self.vel.1) > REST_DEG_PER_S {
            self.yaw += self.vel.0 * dt;
            self.pitch += self.vel.1 * dt;
            let keep = DECELERATION.powf(dt * 1000.0);
            self.vel = (self.vel.0 * keep, self.vel.1 * keep);
        } else {
            self.vel = (0.0, 0.0);
        }
        // A pitch held past the limit springs back.
        let clamped = self.pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
        if clamped != self.pitch {
            self.pitch += (clamped - self.pitch) * 0.2;
            if (clamped - self.pitch).abs() < 0.02 {
                self.pitch = clamped;
            }
        }
    }

    /// The wireframe, from the same turn the cards are placed with, in the canvas's own ink.
    #[cfg(target_arch = "wasm32")]
    pub fn draw(&self, on: &kit::browser::Canvas) {
        use std::f64::consts::PI;

        let Some(ctx) = on.flat() else { return };
        let r = on.width / 2.0;
        let ink = kit::browser::window().get_computed_style(&on.element).ok().flatten();
        let ink = ink.and_then(|style| style.get_property_value("color").ok());
        let ink = ink.unwrap_or_else(|| "rgba(120,120,140,1)".to_owned());
        ctx.set_stroke_style_str(&ink);
        ctx.set_line_width(0.625);
        let put = |n: geo::Vec3| {
            let v = self.view(n);
            let k = geo::depth_scale(v.z);
            (r + v.x * r * k, r + v.y * r * k, v.z)
        };
        // Segment by segment, so that the far half is fainter than the near one.
        let stroke = |at: &dyn Fn(f64) -> geo::Vec3| {
            let mut a = put(at(0.0));
            for s in 1..=64 {
                let b = put(at(f64::from(s) / 64.0 * PI * 2.0));
                ctx.set_global_alpha(0.14 + 0.44 * geo::smoothstep(-1.0, 1.0, (a.2 + b.2) / 2.0));
                ctx.begin_path();
                ctx.move_to(a.0, a.1);
                ctx.line_to(b.0, b.1);
                ctx.stroke();
                a = b;
            }
        };
        for i in 1..=5 {
            let phi = f64::from(i) / 6.0 * PI;
            let (ring, y) = phi.sin_cos();
            stroke(&|th| geo::Vec3 { x: th.cos() * ring, y, z: th.sin() * ring });
        }
        for i in 0..8 {
            let lon = f64::from(i) / 8.0 * PI;
            stroke(&|th| geo::Vec3 { x: lon.cos() * th.sin(), y: th.cos(), z: lon.sin() * th.sin() });
        }
        ctx.set_global_alpha(1.0);
    }
}
