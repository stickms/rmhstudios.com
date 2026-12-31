//! The globe field (`TempleGlobes.tsx` over `orbit.ts`): one to eight wireframe globes on one canvas, the sources
//! standing on them as pins, and the hand that strikes and turns them. The motion is kept here, `view` places the glass
//! and the pins, and `draw` strokes the cages.

use std::f64::consts::{PI, TAU};

use kit::js::short;
use kit::{Html, T, act, html};

use super::Msg;
use super::panels::glyph;
use crate::engine::State;
use crate::engine::data::SOURCES;
use crate::engine::numbers::{fmt_count, to_fixed};

const DEG: f64 = PI / 180.0;
/// The one perspective the cage and the pins are projected by, in stage widths.
const PERSP: f64 = 3.1;
const SOLO_RADIUS: f64 = 0.4;
const HUB_RADIUS: f64 = 0.285;
const RING_RADIUS: f64 = 0.392;
const SATELLITE_RADIUS: f64 = 0.104;
const MAX_GLOBES: usize = 8;
const MAX_PINS: usize = 16;
const PINS_PER_GLOBE: usize = 8;

const ROT_PER_PX: f64 = 0.42;
const PITCH_LIMIT: f64 = 58.0;
const DRAG_SLOP: f64 = 10.0;
const HIT_FORGIVENESS: f64 = 1.12;
const HUB_DRIFT: f64 = 5.0;
const SATELLITE_DRIFT: f64 = 13.0;
const RING_DRIFT: f64 = 2.4;
const SPIN_DECAY: f64 = 1.9;
const MAX_SPIN: f64 = 900.0;
const BOWLING_SPIN: f64 = 210.0;
const WOBBLE_DEG: f64 = 6.0;
const WOBBLE_REST: f64 = 0.02;
const RESIZE_RATE: f64 = 6.0;
/// `spring(0.78, 0.62)` of `lib/fluid.ts`: its frequency and its damping ratio.
const WOBBLE_OMEGA: f64 = TAU / 0.78;
const WOBBLE_ZETA: f64 = 1.0 - 0.62;

fn k_at(z: f64) -> f64 {
    PERSP / (PERSP - z * 0.5)
}

fn hub_radius(count: usize) -> f64 {
    if count > 1 { HUB_RADIUS } else { SOLO_RADIUS }
}

#[derive(Clone, Copy)]
struct Place {
    cx: f64,
    cy: f64,
    r: f64,
}

/// The one under-damped spring step (`springStep`), back to rest.
fn settle(value: f64, velocity: f64, dt: f64) -> (f64, f64) {
    let t = dt.min(0.064);
    let (zw, wd) = (WOBBLE_ZETA * WOBBLE_OMEGA, WOBBLE_OMEGA * (1.0 - WOBBLE_ZETA * WOBBLE_ZETA).sqrt());
    let e = (-zw * t).exp();
    let c2 = (velocity + zw * value) / wd;
    let (sin, cos) = (wd * t).sin_cos();
    (e * (value * cos + c2 * sin), e * ((c2 * wd - zw * value) * cos - (value * wd + zw * c2) * sin))
}

#[derive(Clone, Copy, Default)]
struct Wobble {
    yaw: f64,
    v_yaw: f64,
    pitch: f64,
    v_pitch: f64,
}

#[derive(Clone, Copy, Default)]
struct Motion {
    yaw: f64,
    pitch: f64,
    v_yaw: f64,
    v_pitch: f64,
    wobble: Wobble,
}

#[derive(Clone, Copy)]
struct Drag {
    /// Which globe was taken hold of. None for a press in the gaps.
    globe: Option<usize>,
    /// Where the pointer was, once a frame has seen it.
    last: Option<(f64, f64)>,
    moved: f64,
}

struct Pin {
    source: usize,
    globe: usize,
    at: [f64; 3],
}

/// `placePins`: the deepest sources first, each on the globe its rung of the ladder comes to.
fn place_pins(state: &State, globes: usize, limit: usize) -> Vec<Pin> {
    let mut by_globe: Vec<Vec<usize>> = vec![Vec::new(); globes];
    let mut placed = 0;
    for (i, source) in SOURCES.0.iter().enumerate().rev() {
        if placed >= limit.clamp(1, MAX_PINS) {
            break;
        }
        if state.sources.of(source.id.0) > 0.0 && by_globe[i % globes].len() < PINS_PER_GLOBE {
            by_globe[i % globes].push(i);
            placed += 1;
        }
    }
    let golden = 180.0 * (3.0 - 5f64.sqrt());
    let mut pins = Vec::with_capacity(placed);
    for (globe, ids) in by_globe.iter().enumerate() {
        let n = ids.len() as f64;
        for (i, &source) in ids.iter().enumerate() {
            let i = i as f64;
            let sin_lat = if ids.len() <= 1 { 0.0 } else { (1.0 - 2.0 * (i + 0.5) / n) * 0.7 };
            let lat = sin_lat.asin();
            let lon = ((i * golden) % 360.0 - 180.0) * DEG;
            // x right, y down, z toward the reader.
            pins.push(Pin { source, globe, at: [lat.cos() * lon.sin(), -lat.sin(), lat.cos() * lon.cos()] });
        }
    }
    pins
}

pub struct Field {
    motion: [Motion; MAX_GLOBES],
    ring: f64,
    drawn_hub: f64,
    /// The stage's width in CSS pixels, as the canvas was last measured.
    pub size: f64,
    lean: (f64, f64),
    last: Option<f64>,
    drag: Option<Drag>,
    #[cfg(target_arch = "wasm32")]
    ink: Option<(String, f64, paint::Ink)>,
}

impl Default for Field {
    fn default() -> Self {
        let mut motion = [Motion::default(); MAX_GLOBES];
        // Eight globes in step would read as one drawn eight times.
        for (i, m) in motion.iter_mut().enumerate() {
            m.yaw = i as f64 * 47.0;
            m.pitch = -8.0 + i as f64 * 5.0;
        }
        Self {
            motion,
            ring: 0.0,
            drawn_hub: SOLO_RADIUS,
            size: 320.0,
            lean: (0.0, 0.0),
            last: None,
            drag: None,
            #[cfg(target_arch = "wasm32")]
            ink: None,
        }
    }
}

fn count(state: &State) -> usize {
    (state.globes as usize).clamp(1, MAX_GLOBES)
}

impl Field {
    fn places(&self, count: usize) -> Vec<Place> {
        let mut all = vec![Place { cx: 0.0, cy: 0.0, r: self.drawn_hub }];
        for i in 1..count {
            let phase = ((i - 1) as f64 * 360.0 / (count - 1) as f64 - 90.0 + self.ring) * DEG;
            all.push(Place { cx: phase.cos() * RING_RADIUS, cy: phase.sin() * RING_RADIUS, r: SATELLITE_RADIUS });
        }
        all
    }

    /// The globe under a point of the stage, and the point on it in radii.
    fn hit(&self, count: usize, at: (f64, f64)) -> Option<(usize, f64, f64)> {
        let (x, y) = (at.0 - self.size / 2.0, at.1 - self.size / 2.0);
        let mut best: Option<(usize, f64, f64, f64)> = None;
        for (i, place) in self.places(count).iter().enumerate() {
            let r = place.r * self.size;
            if r <= 0.0 {
                continue;
            }
            let (dx, dy) = ((x - place.cx * self.size) / r, (y - place.cy * self.size) / r);
            let d = dx.hypot(dy);
            if d <= HIT_FORGIVENESS && best.is_none_or(|best| d < best.3) {
                best = Some((i, dx, dy, d));
            }
        }
        best.map(|(i, x, y, _)| (i, x, y))
    }

    /// The rock an off-centre strike leaves: `r × F` with the force into the screen.
    pub fn strike(&mut self, globe: usize, sx: f64, sy: f64, calm: bool) {
        if calm || (sx * sx + sy * sy).partial_cmp(&1.0).is_none_or(std::cmp::Ordering::is_gt) {
            return;
        }
        // Where on the sphere the point of the disc is (`unprojectSphere`).
        let (mut x, mut y, mut z) = (sx, sy, (1.0 - sx * sx - sy * sy).sqrt());
        for _ in 0..8 {
            let k = k_at(z);
            (x, y) = (sx / k, sy / k);
            let planar = x * x + y * y;
            if planar >= 1.0 {
                return;
            }
            z = (1.0 - planar).sqrt();
        }
        let kick = WOBBLE_DEG * WOBBLE_OMEGA * (1.0 - WOBBLE_ZETA * WOBBLE_ZETA).max(0.01).sqrt();
        if let Some(m) = self.motion.get_mut(globe) {
            m.wobble.v_yaw -= x * kick;
            m.wobble.v_pitch += y * kick;
        }
    }

    pub fn press(&mut self) {
        self.drag = Some(Drag { globe: None, last: None, moved: 0.0 });
    }

    fn take(&mut self, count: usize, at: (f64, f64), calm: bool) -> Option<usize> {
        let (globe, x, y) = self.hit(count, at)?;
        self.strike(globe, x, y, calm);
        (self.motion[globe].v_yaw, self.motion[globe].v_pitch) = (0.0, 0.0);
        Some(globe)
    }

    /// The pointer is let go at `at`: true for a strike that is an offering, not a spin.
    pub fn release(&mut self, state: &State, at: Option<(f64, f64)>) -> bool {
        let Some(mut drag) = self.drag.take() else { return false };
        // Down and up between two frames.
        if drag.last.is_none() {
            drag.globe = at.and_then(|at| self.take(count(state), at, state.reduced_flourish));
        }
        drag.globe.is_some() && drag.moved <= DRAG_SLOP
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The arrow keys turn the hub.
    pub fn nudge(&mut self, key: &str) {
        let m = &mut self.motion[0];
        match key {
            "ArrowLeft" => m.v_yaw = -260.0,
            "ArrowRight" => m.v_yaw = 260.0,
            "ArrowUp" => m.pitch = (m.pitch - 8.0).max(-PITCH_LIMIT),
            "ArrowDown" => m.pitch = (m.pitch + 8.0).min(PITCH_LIMIT),
            _ => {}
        }
    }

    /// A frame. `held` is where the pointer is while it is down on the stage.
    pub fn step(&mut self, state: &State, now: f64, held: Option<(f64, f64)>, lean: (f64, f64)) {
        let dt = self.last.map_or(1.0 / 60.0, |last| ((now - last) / 1000.0).clamp(0.0, 0.05));
        self.last = Some(now);
        self.lean = lean;
        let count = count(state);
        let quiet = state.reduced_flourish;
        let rolling = state.bowl.remaining > 0.0;
        let target = hub_radius(count);
        self.drawn_hub += (target - self.drawn_hub) * if quiet { 1.0 } else { 1.0 - (-RESIZE_RATE * dt).exp() };
        if !quiet {
            self.ring = (self.ring + RING_DRIFT * dt) % 360.0;
        }
        if let (Some(mut drag), Some(at), false) = (self.drag, held, rolling) {
            match drag.last {
                None => drag.globe = self.take(count, at, quiet),
                Some((x, y)) => {
                    let (dx, dy) = (at.0 - x, at.1 - y);
                    drag.moved += dx.abs() + dy.abs();
                    if let Some(m) = drag.globe.and_then(|i| self.motion.get_mut(i))
                        && (dx != 0.0 || dy != 0.0)
                    {
                        m.yaw += dx * ROT_PER_PX;
                        m.pitch = (m.pitch - dy * ROT_PER_PX).clamp(-PITCH_LIMIT, PITCH_LIMIT);
                        m.v_yaw = (dx * ROT_PER_PX * 60.0).clamp(-MAX_SPIN, MAX_SPIN);
                        m.v_pitch = (-dy * ROT_PER_PX * 60.0).clamp(-MAX_SPIN, MAX_SPIN);
                    }
                }
            }
            drag.last = Some(at);
            self.drag = Some(drag);
        }
        let held_globe = self.drag.and_then(|drag| drag.globe);
        for (i, m) in self.motion.iter_mut().take(count).enumerate() {
            let w = &mut m.wobble;
            (w.yaw, w.v_yaw) = settle(w.yaw, w.v_yaw, dt);
            (w.pitch, w.v_pitch) = settle(w.pitch, w.v_pitch, dt);
            if [w.yaw, w.pitch, w.v_yaw, w.v_pitch].iter().all(|v| v.abs() < WOBBLE_REST) {
                *w = Wobble::default();
            }
            if held_globe == Some(i) {
                continue;
            }
            let decay = (-SPIN_DECAY * dt).exp();
            m.v_yaw *= decay;
            m.v_pitch *= decay;
            if m.v_yaw.abs() < 0.5 {
                m.v_yaw = 0.0;
            }
            if m.v_pitch.abs() < 0.5 {
                m.v_pitch = 0.0;
            }
            let drift = if rolling {
                BOWLING_SPIN
            } else if quiet {
                0.0
            } else if i == 0 {
                HUB_DRIFT
            } else {
                SATELLITE_DRIFT
            };
            m.yaw += (m.v_yaw + drift) * dt;
            m.pitch += m.v_pitch * dt;
            // Level again, or a few flicks leave it looking at its own pole.
            m.pitch += -m.pitch * (1.0 - (-0.9 * dt).exp());
            m.pitch = m.pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
        }
    }

    /// A globe's yaw and pitch as it is drawn, with the rock and the phone's lean: the satellites lean less.
    fn turned(&self, globe: usize) -> (f64, f64) {
        let m = &self.motion[globe];
        let lean = if globe == 0 { 1.0 } else { 0.55 };
        (m.yaw + m.wobble.yaw + self.lean.0 * lean, m.pitch + m.wobble.pitch + self.lean.1 * lean)
    }

    /// The stage, with `ring` (the Sinners) laid on it.
    pub fn view(&self, state: &State, t: &T, ring: Html) -> Html {
        let count = count(state);
        let places = self.places(count);
        let size = self.size;
        let away = state.bowl.remaining > 0.0;
        // A small field carries fewer pins.
        let cap = if size < 190.0 {
            5
        } else if size < 260.0 {
            8
        } else if size < 340.0 {
            12
        } else {
            MAX_PINS
        };
        let pins = place_pins(state, count, cap);
        let field_scale = (size / 320.0).clamp(0.62, 1.12);
        let label = if away {
            t.s("globes-away", "The globes are at the lane. There is nothing to strike until the hour ends.")
        } else {
            t.s("globes-strike", "Strike a globe to offer joy. Drag to spin it; arrow keys turn it.")
        };
        let summary = if away {
            label.to_owned()
        } else {
            t.with(
                "globes-summary",
                "{{sources}} sources orbiting {{globes}} of 8 globes.",
                &[("sources", &pins.len()), ("globes", &count)],
            )
            .into_owned()
        };
        let key_size = [&to_fixed(places[0].r * 2.0 * size, 1), "px"].concat();
        html! {
            div class="toj-globes" data-jelly-zone="playfield" data-away=[away.then_some("true")] data-globes=(count)
                data-down=(act(&Msg::GlobeDown)) data-up=[self.drag.map(|_| act(&Msg::GlobeUp))] style="--toj-persp:3.1" {
                canvas class="toj-globes-cage" data-canvas="globes" data-key="toj-globes" aria-hidden="true" {}
                @for i in 0..MAX_GLOBES {
                    @let style = places.get(i).map_or_else(
                        || "display:none".to_owned(),
                        |p| ["transform:translate3d(", &to_fixed(p.cx * size, 2), "px, ", &to_fixed(p.cy * size, 2),
                            "px, 0) scale(", &to_fixed(p.r * 2.0, 4), ")"].concat(),
                    );
                    span class="toj-globe-glass" data-key=(["glass-", &short(i as f64)].concat())
                        data-hub=[(i == 0).then_some("true")] aria-hidden="true" style=(style) {}
                }
                ul class="toj-orbit" aria-hidden="true" {
                    @for pin in &pins {
                        (self.pin(state, pin, places[pin.globe], field_scale))
                    }
                }
                button type="button" class="toj-globe-key" disabled[away] aria-label=(label) data-at="globe"
                    data-do=(act(&Msg::GlobeKey)) style=(["width:", &key_size, ";height:", &key_size].concat()) {}
                (ring)
                p class="toj-sr" aria-live="polite" { (summary) }
            }
        }
    }

    fn pin(&self, state: &State, pin: &Pin, place: Place, field_scale: f64) -> Html {
        let source = &SOURCES.0[pin.source];
        let size = self.size;
        let (yaw, pitch) = self.turned(pin.globe);
        let ((sy, cy), (sp, cp)) = ((yaw * DEG).sin_cos(), (pitch * DEG).sin_cos());
        let [bx, by, bz] = pin.at;
        let x1 = bx * cy + bz * sy;
        let z1 = -bx * sy + bz * cy;
        let y2 = by * cp - z1 * sp;
        let z2 = by * sp + z1 * cp;
        let k = k_at(z2);
        let r = place.r * size;
        let x = place.cx * size + x1 * r * k;
        let y = place.cy * size + y2 * r * k;
        let scale = k * (0.55 + 1.1 * place.r) * field_scale;
        let style = [
            "transform:translate3d(",
            &to_fixed(x, 2),
            "px, ",
            &to_fixed(y, 2),
            "px, 0) scale(",
            &to_fixed(scale, 3),
            ");opacity:",
            &to_fixed(0.1 + 0.9 * ((z2 + 0.5) / 0.95).clamp(0.0, 1.0), 3),
            ";z-index:",
            &short(200.0 + kit::js::round(z2 * 100.0) as f64),
        ]
        .concat();
        let detailed = pin.globe == 0;
        let near = if detailed { to_fixed(((z2 - 0.34) / 0.44).clamp(0.0, 1.0), 2) } else { "0".into() };
        html! {
            li class="toj-pin-wrap" data-key=(source.id.0) style=(style) {
                span class="toj-pin" {
                    span class="toj-pin-dot" { (glyph(source.icon.0)) }
                    span class="toj-pin-name" style=(["--near:", &near].concat()) {
                        (source.name.0) " " b { (fmt_count(state.sources.of(source.id.0))) }
                    }
                }
            }
        }
    }
}

/// The cages, on the game's canvas.
#[cfg(target_arch = "wasm32")]
mod paint {
    use kit::browser::web_sys::CanvasRenderingContext2d;
    use kit::browser::{Canvas, window};

    use super::{DEG, Field, TAU, count, k_at};
    use crate::engine::State;

    const SAMPLES: usize = 72;

    #[derive(Clone)]
    pub struct Ink {
        minor: String,
        parallel: String,
        major: String,
        width: f64,
    }

    fn ink(on: &Canvas) -> Ink {
        let style = window().get_computed_style(&on.element).ok().flatten();
        let read = |name: &str| {
            let value = style.as_ref().and_then(|style| style.get_property_value(name).ok()).unwrap_or_default();
            value.trim().to_owned()
        };
        let own = read("color");
        let own = if own.is_empty() { "rgb(0 0 0)".to_owned() } else { own };
        // An engine without `@property` hands over the `color-mix(…)` text, which a canvas passes over.
        let token = |name: &str, share: &str| {
            let value = read(name);
            if ["rgb", "#", "color("].iter().any(|start| value.starts_with(start)) {
                value
            } else {
                ["color-mix(in srgb, ", &own, " ", share, ", transparent)"].concat()
            }
        };
        Ink {
            minor: token("--toj-cage-minor", "22%"),
            parallel: token("--toj-cage-parallel", "14%"),
            major: token("--toj-cage-major", "40%"),
            width: read("--toj-cage-width").trim_end_matches("px").parse().unwrap_or(1.0),
        }
    }

    /// Turned by `[cos yaw, sin yaw, cos pitch, sin pitch]` and projected, about `(cx, cy)` with radius `r`.
    struct Globe {
        turn: [f64; 4],
        cx: f64,
        cy: f64,
        r: f64,
    }

    impl Globe {
        /// A ring `u·cos θ + v·sin θ`, lifted by `lift` up the axis.
        fn ring(
            &self,
            g: &CanvasRenderingContext2d,
            stroke: &str,
            width: f64,
            step: usize,
            u: [f64; 3],
            v: [f64; 3],
            lift: f64,
        ) {
            let [cyaw, syaw, cpit, spit] = self.turn;
            g.set_stroke_style_str(stroke);
            g.set_line_width(width);
            g.begin_path();
            for s in (0..=SAMPLES).step_by(step) {
                let (st, ct) = (s as f64 / SAMPLES as f64 * TAU).sin_cos();
                let [bx, by, bz] = [u[0] * ct + v[0] * st, u[1] * ct + v[1] * st + lift, u[2] * ct + v[2] * st];
                let x1 = bx * cyaw + bz * syaw;
                let z1 = -bx * syaw + bz * cyaw;
                let y2 = by * cpit - z1 * spit;
                let z2 = by * spit + z1 * cpit;
                let k = k_at(z2);
                let (x, y) = (self.cx + x1 * self.r * k, self.cy + y2 * self.r * k);
                if s == 0 { g.move_to(x, y) } else { g.line_to(x, y) }
            }
            g.stroke();
        }
    }

    impl Field {
        pub fn draw(&mut self, state: &State, on: &Canvas) {
            let size = if on.width > 0.0 { on.width } else { 320.0 };
            self.size = size;
            let fresh = on.fresh || self.ink.as_ref().is_none_or(|(theme, at, _)| *theme != state.theme || *at != size);
            if fresh {
                self.ink = Some((state.theme.clone(), size, ink(on)));
            }
            let Some((_, _, ink)) = &self.ink else { return };
            let Some(g) = on.flat() else { return };
            g.set_line_join("round");
            let count = count(state);
            for (i, place) in self.places(count).iter().enumerate() {
                let (yaw, pitch) = self.turned(i);
                let ((syaw, cyaw), (spit, cpit)) = ((yaw * DEG).sin_cos(), (pitch * DEG).sin_cos());
                let globe = Globe {
                    turn: [cyaw, syaw, cpit, spit],
                    cx: size / 2.0 + place.cx * size,
                    cy: size / 2.0 + place.cy * size,
                    r: place.r * size,
                };
                // A satellite gets a third of the rings at half the samples.
                let (meridians, parallels, step): (&[f64], &[f64], usize) = if i == 0 {
                    (&[0.0, 30.0, 60.0, 90.0, 120.0, 150.0], &[-60.0, -40.0, -20.0, 0.0, 20.0, 40.0, 60.0], 1)
                } else {
                    (&[0.0, 60.0, 120.0], &[-35.0, 0.0, 35.0], 2)
                };
                // A ring turned away has a thinner line.
                let width = |nx: f64, ny: f64, nz: f64| {
                    let z1 = -nx * syaw + nz * cyaw;
                    ink.width * ((1.0 + (ny * spit + z1 * cpit).abs()) / 2.0).max(0.42)
                };
                for &a in meridians {
                    let (sa, ca) = (a * DEG).sin_cos();
                    let stroke = if a == 0.0 { &ink.major } else { &ink.minor };
                    globe.ring(&g, stroke, width(sa, 0.0, ca), step, [ca, 0.0, -sa], [0.0, 1.0, 0.0], 0.0);
                }
                let flat = width(0.0, 1.0, 0.0);
                for &latitude in parallels {
                    let (sl, cl) = (latitude * DEG).sin_cos();
                    let stroke = if latitude == 0.0 { &ink.major } else { &ink.parallel };
                    globe.ring(&g, stroke, flat, step, [cl, 0.0, 0.0], [0.0, 0.0, cl], -sl);
                }
            }
        }
    }
}
