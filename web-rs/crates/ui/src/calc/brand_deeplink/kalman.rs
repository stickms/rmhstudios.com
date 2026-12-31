//! `math/kalman.ts`: the velocity Kalman filter of Wu et al. 2006 and the simulated population it is tested on.

use super::signal::{Rng, r_squared};

/// Row-major a b / c d.
type M2 = [f64; 4];

fn inv2([a, b, c, d]: M2) -> M2 {
    let det = a * d - b * c;
    let det = if det == 0.0 || det.is_nan() { 1e-12 } else { det };
    [d / det, -b / det, -c / det, a / det]
}

fn mul2(p: M2, q: M2) -> M2 {
    [p[0] * q[0] + p[1] * q[2], p[0] * q[1] + p[1] * q[3], p[2] * q[0] + p[3] * q[2], p[2] * q[1] + p[3] * q[3]]
}

fn add2(p: M2, q: M2) -> M2 {
    [p[0] + q[0], p[1] + q[1], p[2] + q[2], p[3] + q[3]]
}

struct Unit {
    baseline: f64,
    depth: f64,
    pd: f64,
}

struct Session {
    vx: Vec<f64>,
    vy: Vec<f64>,
    /// Counts, unit-major.
    counts: Vec<f64>,
    units: usize,
    bins: usize,
}

fn poisson(rand: &mut Rng, lambda: f64) -> f64 {
    let l = (-lambda).exp();
    let mut k = 0.0;
    let mut p = 1.0;
    loop {
        k += 1.0;
        p *= rand.next();
        if p <= l {
            return k - 1.0;
        }
    }
}

/// Centre-out reaches: 1 s minimum-jerk out, 0.4 s hold, repeated.
fn reaches(rand: &mut Rng, bins: usize, dt: f64) -> (Vec<f64>, Vec<f64>) {
    let (mut vx, mut vy) = (vec![0.0; bins], vec![0.0; bins]);
    let reach = super::round(1.0 / dt) as usize;
    let hold = super::round(0.4 / dt) as usize;
    let mut t = 0;
    while t < bins {
        let dir = (rand.next() * 8.0).floor() * std::f64::consts::PI / 4.0;
        let mut k = 0;
        while k < reach && t < bins {
            let s = (k as f64 + 0.5) / reach as f64;
            let speed = 16.0 * s * s * (1.0 - s) * (1.0 - s);
            vx[t] = speed * dir.cos();
            vy[t] = speed * dir.sin();
            k += 1;
            t += 1;
        }
        t += hold;
    }
    (vx, vy)
}

fn simulate(rand: &mut Rng, units: &[Unit], bins: usize, dt: f64) -> Session {
    let (vx, vy) = reaches(rand, bins, dt);
    let mut counts = vec![0.0; units.len() * bins];
    for (i, u) in units.iter().enumerate() {
        let (cx, cy) = (u.pd.cos(), u.pd.sin());
        for t in 0..bins {
            let rate = (u.baseline + u.depth * (vx[t] * cx + vy[t] * cy)).max(0.0);
            counts[i * bins + t] = poisson(rand, rate * dt);
        }
    }
    Session { vx, vy, counts, units: units.len(), bins }
}

struct Decoder {
    a: M2,
    w: M2,
    h: Vec<f64>,
    q: Vec<f64>,
    mu: Vec<f64>,
}

/// Least squares on bins `[0, to)`.
fn fit(s: &Session, to: usize) -> Decoder {
    let n = to as f64;
    let c = s.units;
    let row = |i: usize| &s.counts[i * s.bins..i * s.bins + to];
    let mu: Vec<f64> = (0..c).map(|i| row(i).iter().sum::<f64>() / n).collect();
    let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
    for t in 0..to {
        sxx += s.vx[t] * s.vx[t];
        sxy += s.vx[t] * s.vy[t];
        syy += s.vy[t] * s.vy[t];
    }
    let xx = inv2([sxx, sxy, sxy, syy]);
    let mut h = vec![0.0; c * 2];
    let mut q = vec![0.0; c];
    for i in 0..c {
        let (mut a, mut b) = (0.0, 0.0);
        for (t, count) in row(i).iter().enumerate() {
            let y = count - mu[i];
            a += y * s.vx[t];
            b += y * s.vy[t];
        }
        let h0 = a * xx[0] + b * xx[2];
        let h1 = a * xx[1] + b * xx[3];
        h[i * 2] = h0;
        h[i * 2 + 1] = h1;
        let mut r = 0.0;
        for (t, count) in row(i).iter().enumerate() {
            let e = count - mu[i] - h0 * s.vx[t] - h1 * s.vy[t];
            r += e * e;
        }
        q[i] = (r / n).max(1e-3);
    }
    let (mut p, mut cc) = ([0.0; 4], [0.0; 3]);
    for t in 1..to {
        let (x0, y0, x1, y1) = (s.vx[t - 1], s.vy[t - 1], s.vx[t], s.vy[t]);
        p[0] += x1 * x0;
        p[1] += x1 * y0;
        p[2] += y1 * x0;
        p[3] += y1 * y0;
        cc[0] += x0 * x0;
        cc[1] += x0 * y0;
        cc[2] += y0 * y0;
    }
    let a = mul2(p, inv2([cc[0], cc[1], cc[1], cc[2]]));
    let (mut w00, mut w01, mut w11) = (0.0, 0.0, 0.0);
    for t in 1..to {
        let ex = s.vx[t] - a[0] * s.vx[t - 1] - a[1] * s.vy[t - 1];
        let ey = s.vy[t] - a[2] * s.vx[t - 1] - a[3] * s.vy[t - 1];
        w00 += ex * ex;
        w01 += ex * ey;
        w11 += ey * ey;
    }
    let m = (n - 1.0).max(1.0);
    Decoder { a, w: [w00 / m, w01 / m, w01 / m, w11 / m], h, q, mu }
}

/// Bins `[from, to)` decoded from rest.
fn decode(d: &Decoder, s: &Session, from: usize, to: usize) -> (Vec<f64>, Vec<f64>) {
    let c = s.units;
    let (mut s00, mut s01, mut s11) = (0.0, 0.0, 0.0);
    for i in 0..c {
        let (h0, h1, qi) = (d.h[i * 2], d.h[i * 2 + 1], d.q[i]);
        s00 += h0 * h0 / qi;
        s01 += h0 * h1 / qi;
        s11 += h1 * h1 / qi;
    }
    let information = [s00, s01, s01, s11];
    let at = [d.a[0], d.a[2], d.a[1], d.a[3]];
    let mut p = d.w;
    let (mut x0, mut x1) = (0.0, 0.0);
    let (mut vx, mut vy) = (Vec::with_capacity(to - from), Vec::with_capacity(to - from));
    for t in from..to {
        let px = d.a[0] * x0 + d.a[1] * x1;
        let py = d.a[2] * x0 + d.a[3] * x1;
        let prior = add2(mul2(mul2(d.a, p), at), d.w);
        p = inv2(add2(inv2(prior), information));
        let (mut b0, mut b1) = (0.0, 0.0);
        for i in 0..c {
            let (h0, h1) = (d.h[i * 2], d.h[i * 2 + 1]);
            let innovation = (s.counts[i * s.bins + t] - d.mu[i] - h0 * px - h1 * py) / d.q[i];
            b0 += h0 * innovation;
            b1 += h1 * innovation;
        }
        x0 = px + p[0] * b0 + p[1] * b1;
        x1 = py + p[2] * b0 + p[3] * b1;
        vx.push(x0);
        vy.push(x1);
    }
    (vx, vy)
}

/// The demonstration's bin width, seconds.
pub const DT: f64 = 0.1;

pub struct Demo {
    pub truth: Vec<f64>,
    pub decoded: Vec<f64>,
    pub r2: f64,
}

/// `kalmanDemo`: fit on three simulated minutes, decode the next.
pub fn demo(seed: i32, units: usize) -> Demo {
    let mut rand = Rng::new(seed);
    let population: Vec<Unit> = (0..units)
        .map(|_| Unit {
            baseline: 8.0 + 22.0 * rand.next(),
            depth: 6.0 + 14.0 * rand.next(),
            pd: 2.0 * std::f64::consts::PI * rand.next(),
        })
        .collect();
    let (train, test) = (1800, 600);
    let s = simulate(&mut rand, &population, train + test, DT);
    let (vx, vy) = decode(&fit(&s, train), &s, train, train + test);
    let r2 = (r_squared(&s.vx[train..], &vx) + r_squared(&s.vy[train..], &vy)) / 2.0;
    Demo { truth: s.vx[train..].to_vec(), decoded: vx, r2 }
}
