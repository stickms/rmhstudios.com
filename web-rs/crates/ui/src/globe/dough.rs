//! The dough body: a displacement field with an elastic and a plastic layer (`lib/dough.ts`). The arrays are `f32` as
//! the TypeScript's are, and the field is what the shader samples.

use super::math::{exp, hypot, ln};

pub const N: usize = 48;
pub const EXTENT: f64 = 1.3;
const H: f64 = 2.0 * EXTENT / (N as f64 - 1.0);
const CONTACT: f64 = 0.3;
const PRESS_PUSH: f64 = 0.17;
const HEIGHT_GAIN: f64 = 0.12;
const ELASTIC_PERIOD: f64 = 0.42;
const ELASTIC_ZETA: f64 = 0.42;
const OMEGA_E: f64 = 2.0 * std::f64::consts::PI / ELASTIC_PERIOD;
const K_E: f64 = OMEGA_E * OMEGA_E;
const C_E: f64 = 2.0 * ELASTIC_ZETA * OMEGA_E;
const FLOW: f64 = 0.9;
const PLASTIC_TAU: f64 = 1.4;
const NU_E: f64 = 0.0035;
const NU_P: f64 = 0.012;
const GRIP_PLASTIC: f64 = 0.5;
const GRIP_ELASTIC: f64 = 0.28;
const U_MAX: f64 = 0.36;
const LIMB_REACH: f64 = 0.14;
const REACH_SHARP: f64 = 24.0;
const INVERT_PASSES: usize = 16;
const INVERT_RELAX: f64 = 0.8;
const INVERT_TOL: f64 = 2e-4;
const INVERT_RADIUS: f64 = 1.26;
const PRESS_RATE: f64 = 16.0;
const RELEASE_RATE: f64 = 9.0;
const REST: f32 = 3e-4;
const LAYER_MAX: f64 = 0.6;
const MAX_STEP: f64 = 1.0 / 60.0;

/// How far material resting `r0` from the centre may be moved: a soft minimum, so the limb bulges and never tears.
fn reach_for(r0: f64) -> f64 {
    let a = 1.0 + LIMB_REACH - r0;
    let m = -ln(exp(-REACH_SHARP * U_MAX) + exp(-REACH_SHARP * a)) / REACH_SHARP;
    m.max(0.0)
}

/// Indices into `Dough::layers`.
const EX: usize = 0;
const EY: usize = 1;
const EVX: usize = 2;
const EVY: usize = 3;
const PX: usize = 4;
const PY: usize = 5;
const UX: usize = 6;
const UY: usize = 7;
const HH: usize = 8;
const LAPX: usize = 9;
const LAPY: usize = 10;
const MASK: usize = 11;
const REACH: usize = 12;
const LAYERS: usize = 13;
const CELLS: usize = N * N;

pub struct Dough {
    gx: f64,
    gy: f64,
    pinch: f64,
    /// RGBA per cell: the displacement of the material that lands there, and its height.
    pub field: Vec<f32>,
    pub version: u32,
    layers: Vec<f32>,
    held: bool,
    vx: f64,
    vy: f64,
    awake: bool,
}

/// The four cells round a point and the share of each.
fn cell(x: f64, y: f64) -> (usize, [f64; 4]) {
    let fx = (x + EXTENT) / H;
    let fy = (y + EXTENT) / H;
    let i = fx.floor().clamp(0.0, (N - 2) as f64);
    let j = fy.floor().clamp(0.0, (N - 2) as f64);
    let tx = (fx - i).clamp(0.0, 1.0);
    let ty = (fy - j).clamp(0.0, 1.0);
    (j as usize * N + i as usize, [(1.0 - tx) * (1.0 - ty), tx * (1.0 - ty), (1.0 - tx) * ty, tx * ty])
}

fn sample(a: &[f32], c: usize, w: &[f64; 4]) -> f64 {
    w[0] * f64::from(a[c]) + w[1] * f64::from(a[c + 1]) + w[2] * f64::from(a[c + N]) + w[3] * f64::from(a[c + N + 1])
}

impl Default for Dough {
    fn default() -> Self {
        let mut layers = vec![0.0; LAYERS * CELLS];
        for j in 0..N {
            for i in 0..N {
                let r = hypot(-EXTENT + i as f64 * H, -EXTENT + j as f64 * H);
                // Material exists on the disc; the field fades out past the limb so the border is exactly still.
                let t = ((r - 1.02) / (1.27 - 1.02)).clamp(0.0, 1.0);
                layers[MASK * CELLS + j * N + i] = (1.0 - t * t * (3.0 - 2.0 * t)) as f32;
                layers[REACH * CELLS + j * N + i] = reach_for(r) as f32;
            }
        }
        Self {
            gx: 0.0,
            gy: 0.0,
            pinch: 0.0,
            field: vec![0.0; CELLS * 4],
            version: 0,
            layers,
            held: false,
            vx: 0.0,
            vy: 0.0,
            awake: false,
        }
    }
}

impl Dough {
    fn at(&mut self, x: f64, y: f64) {
        // A grab from the overlay around the globe takes hold of the nearest point of its limb.
        let r = hypot(x, y);
        let k = if r > 0.98 { 0.98 / r } else { 1.0 };
        self.gx = x * k;
        self.gy = y * k;
    }

    pub fn grab(&mut self, x: f64, y: f64) {
        self.held = true;
        self.at(x, y);
        self.vx = 0.0;
        self.vy = 0.0;
        self.awake = true;
    }

    pub fn drag(&mut self, x: f64, y: f64, vx: f64, vy: f64) {
        self.at(x, y);
        self.vx = vx;
        self.vy = vy;
        self.awake = true;
    }

    pub fn release(&mut self) {
        self.held = false;
        self.vx = 0.0;
        self.vy = 0.0;
    }

    pub fn nudge(&mut self, vx: f64, vy: f64, gain: f64) {
        let k = 0.2 * gain;
        for j in 0..N {
            for i in 0..N {
                let c = j * N + i;
                let x = -EXTENT + i as f64 * H;
                let y = -EXTENT + j as f64 * H;
                let w = exp(-(x * x + y * y) / 1.1) * f64::from(self.layers[MASK * CELLS + c]);
                let evx = &mut self.layers[EVX * CELLS + c];
                *evx = (f64::from(*evx) + vx * k * w) as f32;
                let evy = &mut self.layers[EVY * CELLS + c];
                *evy = (f64::from(*evy) + vy * k * w) as f32;
            }
        }
        self.awake = true;
    }

    /// Advances by `dt` seconds. True while the field is deformed (or has just come to rest).
    pub fn step(&mut self, dt: f64) -> bool {
        if !self.awake && !self.held {
            return false;
        }
        let mut remaining = dt.min(0.1);
        while remaining > 1e-6 {
            let d = remaining.min(MAX_STEP);
            self.substep(d);
            remaining -= d;
        }
        self.derive();
        if !self.held && self.settled() {
            self.layers[..MASK * CELLS].fill(0.0);
            self.field.fill(0.0);
            self.pinch = 0.0;
            self.awake = false;
        }
        self.version += 1;
        true
    }

    /// Where a drawn point (x, y) ends up once the dough has moved it. `front` is its depth, for the bulge toward the
    /// viewer.
    pub fn deform(&self, x: f64, y: f64, front: f64) -> (f64, f64) {
        if !self.awake {
            return (x, y);
        }
        let (c, w) = cell(x, y);
        let layer = |l: usize| &self.layers[l * CELLS..(l + 1) * CELLS];
        let x2 = x + sample(layer(UX), c, &w);
        let y2 = y + sample(layer(UY), c, &w);
        let k = if front > 0.0 { 1.0 / (1.0 - sample(layer(HH), c, &w) * front * 0.22) } else { 1.0 };
        (x2 * k, y2 * k)
    }

    fn substep(&mut self, dt: f64) {
        let held = self.held;
        // Pressure rises quickly under a held finger and falls away after it.
        let rate = if held { PRESS_RATE } else { RELEASE_RATE };
        self.pinch += (f64::from(u8::from(held)) - self.pinch) * (rate * dt).min(1.0);
        let grip_e = if held { GRIP_ELASTIC * dt } else { 0.0 };
        let grip_p = if held { GRIP_PLASTIC * dt } else { 0.0 };
        let press = self.pinch;
        let sigma2 = 2.0 * CONTACT * CONTACT;
        // The press target is ~4e-4 radii at 4.2 footprints, so cutting it off there leaves no visible edge.
        let reach = (4.2 * CONTACT) * (4.2 * CONTACT);
        let flow = (FLOW * dt).min(1.0);
        let decay = exp(-dt / PLASTIC_TAU);
        let diff_e = NU_E / (H * H) * dt;
        let diff_p = NU_P / (H * H) * dt;
        let (gx, gy, vx, vy) = (self.gx, self.gy, self.vx, self.vy);

        self.laplacian(EX, EY);
        let l = &mut self.layers;
        for j in 0..N {
            let y = -EXTENT + j as f64 * H;
            for i in 0..N {
                let c = j * N + i;
                let x = -EXTENT + i as f64 * H;
                let (mut tx, mut ty, mut near) = (0.0, 0.0, 0.0);
                if press > 1e-3 {
                    let (dx, dy) = (x - gx, y - gy);
                    let d2 = dx * dx + dy * dy;
                    if d2 < reach {
                        let r = d2.sqrt();
                        if r >= 1e-6 {
                            let s = r / CONTACT;
                            let f = s * exp(0.5 * (1.0 - s * s));
                            tx = dx / r * f * PRESS_PUSH * press;
                            ty = dy / r * f * PRESS_PUSH * press;
                        }
                        near = exp(-d2 / sigma2);
                    }
                }
                // Each axis: an elastic spring, toward the press target while pressed; then the finger carries the
                // material under it, and held strain flows into the plastic layer, which eases out slowly.
                for (e, ev, p, lap, target, v) in [(EX, EVX, PX, LAPX, tx, vx), (EY, EVY, PY, LAPY, ty, vy)] {
                    let (e, ev, p) = (e * CELLS + c, ev * CELLS + c, p * CELLS + c);
                    let at = f64::from(l[e]);
                    let speed = f64::from(l[ev]);
                    l[ev] = (speed + (K_E * (target - at) - C_E * speed) * dt) as f32;
                    let mut next = at + f64::from(l[ev]) * dt + diff_e * f64::from(l[lap * CELLS + c]);
                    next += v * grip_e * near;
                    let carried = next * flow;
                    next -= carried;
                    l[p] = ((f64::from(l[p]) + carried + v * grip_p * near) * decay) as f32;
                    l[e] = next as f32;
                }
            }
        }
        // The plastic layer has no spring to round it, so it is smoothed explicitly; then all is held to the disc.
        self.laplacian(PX, PY);
        let l = &mut self.layers;
        for c in 0..CELLS {
            let m = f64::from(l[MASK * CELLS + c]);
            for (a, lap) in [(PX, LAPX), (PY, LAPY)] {
                let diffused = f64::from(l[a * CELLS + c]) + diff_p * f64::from(l[lap * CELLS + c]);
                l[a * CELLS + c] = (diffused * m) as f32;
            }
            for a in [EX, EY, EVX, EVY] {
                l[a * CELLS + c] = (f64::from(l[a * CELLS + c]) * m) as f32;
            }
            for (a, b) in [(PX, PY), (EX, EY)] {
                let x = f64::from(l[a * CELLS + c]);
                let y = f64::from(l[b * CELLS + c]);
                let len = hypot(x, y);
                if len > LAYER_MAX {
                    l[a * CELLS + c] = (x * LAYER_MAX / len) as f32;
                    l[b * CELLS + c] = (y * LAYER_MAX / len) as f32;
                }
            }
        }
    }

    /// The unscaled five-point stencil of two layers, into `LAPX` and `LAPY`.
    fn laplacian(&mut self, sx: usize, sy: usize) {
        let (src, out) = self.layers.split_at_mut(LAPX * CELLS);
        for (s, o) in [(sx, 0), (sy, 1)] {
            let s = &src[s * CELLS..(s + 1) * CELLS];
            let o = &mut out[o * CELLS..(o + 1) * CELLS];
            for j in 1..N - 1 {
                for i in 1..N - 1 {
                    let c = j * N + i;
                    o[c] = (f64::from(s[c - 1]) + f64::from(s[c + 1]) + f64::from(s[c - N]) + f64::from(s[c + N])
                        - 4.0 * f64::from(s[c])) as f32;
                }
            }
        }
    }

    fn derive(&mut self) {
        {
            let l = &mut self.layers;
            for c in 0..CELLS {
                let mut x = f64::from(l[EX * CELLS + c]) + f64::from(l[PX * CELLS + c]);
                let mut y = f64::from(l[EY * CELLS + c]) + f64::from(l[PY * CELLS + c]);
                // Saturate smoothly: |u| approaches the reach.
                let m = hypot(x, y);
                if m > 1e-9 {
                    let d = f64::from(l[REACH * CELLS + c]);
                    let s = if d > 1e-6 {
                        let q = (m / d) * (m / d);
                        1.0 / (1.0 + q * q).sqrt().sqrt()
                    } else {
                        0.0
                    };
                    x *= s;
                    y *= s;
                }
                l[UX * CELLS + c] = x as f32;
                l[UY * CELLS + c] = y as f32;
            }
            l[HH * CELLS..(HH + 1) * CELLS].fill(0.0);
            let inv2h = 1.0 / (2.0 * H);
            for j in 1..N - 1 {
                for i in 1..N - 1 {
                    let c = j * N + i;
                    let at = |a: usize, c: usize| f64::from(l[a * CELLS + c]);
                    let div = (at(UX, c + 1) - at(UX, c - 1)) * inv2h + (at(UY, c + N) - at(UY, c - N)) * inv2h;
                    l[HH * CELLS + c] = (-HEIGHT_GAIN * div) as f32;
                }
            }
        }
        let layer = |a: usize| &self.layers[a * CELLS..(a + 1) * CELLS];
        let (ux, uy, hh) = (layer(UX), layer(UY), layer(HH));
        for j in 0..N {
            let gy = -EXTENT + j as f64 * H;
            for i in 0..N {
                let gx = -EXTENT + i as f64 * H;
                let (mut x, mut y, mut vx, mut vy) = (gx, gy, 0.0, 0.0);
                if gx * gx + gy * gy <= INVERT_RADIUS * INVERT_RADIUS {
                    for _ in 0..INVERT_PASSES {
                        let (c, w) = cell(x, y);
                        vx = sample(ux, c, &w);
                        vy = sample(uy, c, &w);
                        let dx = INVERT_RELAX * (gx - vx - x);
                        let dy = INVERT_RELAX * (gy - vy - y);
                        x += dx;
                        y += dy;
                        if dx.abs() < INVERT_TOL && dy.abs() < INVERT_TOL {
                            break;
                        }
                    }
                }
                // The height is sampled where the material for this pixel rests.
                let (c, w) = cell(x, y);
                let o = (j * N + i) * 4;
                self.field[o] = vx as f32;
                self.field[o + 1] = vy as f32;
                self.field[o + 2] = sample(hh, c, &w) as f32;
                self.field[o + 3] = 0.0;
            }
        }
    }

    fn settled(&self) -> bool {
        let under = |a: usize, limit: f32| self.layers[a * CELLS..(a + 1) * CELLS].iter().all(|v| v.abs() <= limit);
        [EX, EY, PX, PY].into_iter().all(|a| under(a, REST))
            && under(EVX, REST * 6.0)
            && under(EVY, REST * 6.0)
            && self.pinch < 1e-3
    }
}
