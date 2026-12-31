//! `math/signal.ts`, `math/itr.ts`, `math/stats.ts` and the seeded generator of `lib/core/rng.ts`.

/// Boltzmann's constant, J/K.
const BOLTZMANN: f64 = 1.380649e-23;

pub struct Rng(u32);

impl Rng {
    pub fn new(seed: i32) -> Self {
        Self(seed as u32)
    }

    /// `mulberry32`, in [0, 1).
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// Standard normal draws (Box–Muller).
#[derive(Default)]
pub struct Gaussian(Option<f64>);

impl Gaussian {
    pub fn draw(&mut self, rand: &mut Rng) -> f64 {
        if let Some(spare) = self.0.take() {
            return spare;
        }
        let u = rand.next().max(1e-12);
        let v = rand.next();
        let r = (-2.0 * u.ln()).sqrt();
        self.0 = Some(r * (2.0 * std::f64::consts::PI * v).sin());
        r * (2.0 * std::f64::consts::PI * v).cos()
    }
}

pub fn wolpaw_bits(n: f64, p: f64) -> f64 {
    if !n.is_finite() || !p.is_finite() || n < 2.0 || p <= 1.0 / n {
        return 0.0;
    }
    if p >= 1.0 {
        return n.log2();
    }
    n.log2() + p * p.log2() + (1.0 - p) * ((1.0 - p) / (n - 1.0)).log2()
}

pub fn bits_per_minute(n: f64, p: f64, seconds: f64) -> f64 {
    if seconds > 0.0 { wolpaw_bits(n, p) * 60.0 / seconds } else { 0.0 }
}

pub fn chance_accuracy(n: f64) -> f64 {
    if n >= 1.0 { 1.0 / n } else { 0.0 }
}

pub fn satisfies_nyquist(fs: f64, f_max: f64) -> bool {
    fs > 2.0 * f_max
}

pub fn alias_frequency(f: f64, fs: f64) -> f64 {
    if fs > 0.0 { (f - fs * super::round(f / fs)).abs() } else { f64::NAN }
}

pub fn thermal_noise_vrms(ohm: f64, kelvin: f64, hz: f64) -> f64 {
    if ohm < 0.0 || kelvin < 0.0 || hz < 0.0 {
        return f64::NAN;
    }
    (4.0 * BOLTZMANN * kelvin * ohm * hz).sqrt()
}

/// log of n choose k.
fn log_choose(n: u32, k: u32) -> f64 {
    (1..=k).map(|i| f64::from(n - k + i).ln() - f64::from(i).ln()).sum()
}

fn binomial_upper_tail(k: u32, n: u32, p: f64) -> f64 {
    if k == 0 {
        return 1.0;
    }
    if k > n {
        return 0.0;
    }
    let s: f64 =
        (k..=n).map(|i| (log_choose(n, i) + f64::from(i) * p.ln() + f64::from(n - i) * (1.0 - p).ln()).exp()).sum();
    s.min(1.0)
}

/// The smallest accuracy on `n` trials of `classes` classes that beats chance at p < 0.05, as a fraction of `n`.
pub fn chance_threshold(n: u32, classes: u32) -> f64 {
    let p = 1.0 / f64::from(classes.max(1));
    let from = (f64::from(n) * p).ceil() as u32;
    (from..=n).find(|&k| binomial_upper_tail(k, n, p) <= 0.05).map_or(1.0, |k| f64::from(k) / f64::from(n))
}

/// Coefficient of determination: 1 − SSres / SStot.
pub fn r_squared(truth: &[f64], estimate: &[f64]) -> f64 {
    let m = truth.iter().sum::<f64>() / truth.len() as f64;
    let (mut res, mut tot) = (0.0, 0.0);
    for (t, e) in truth.iter().zip(estimate) {
        res += (t - e) * (t - e);
        tot += (t - m) * (t - m);
    }
    if tot > 0.0 { 1.0 - res / tot } else { f64::NAN }
}
