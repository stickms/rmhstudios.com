//! Sums as script makes them: the world's own generator, value noise, and the three of `Math` whose last bit the
//! machine could decide.

/// `Math.round`: a half goes up, below zero too.
pub fn round(x: f64) -> f64 {
    let low = x.floor();
    if x - low >= 0.5 { low + 1.0 } else { low }
}

pub fn atan2(y: f64, x: f64) -> f64 {
    let angle = libm::atan2(y, x);
    // Nothing is written as -0: script writes 0.
    if angle == 0.0 { 0.0 } else { angle }
}

/// `Math.hypot` as V8 sums it (scaled by the larger, with the lost part carried).
pub fn hypot(a: f64, b: f64) -> f64 {
    let (a, b) = (a.abs(), b.abs());
    let max = a.max(b);
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut lost) = (0.0_f64, 0.0_f64);
    for one in [a, b] {
        let n = one / max;
        let summand = n * n - lost;
        let next = sum + summand;
        lost = (next - sum) - summand;
        sum = next;
    }
    sum.sqrt() * max
}

/// mulberry32: the state is one number, which lives in the world. It counts up and wraps at 32 bits.
pub fn draw(state: &mut i64) -> f64 {
    let s = (*state as u32).wrapping_add(0x6d2b_79f5);
    let mut t = (s ^ (s >> 15)).wrapping_mul(s | 1);
    t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
    *state = i64::from(s);
    f64::from(t ^ (t >> 14)) / 4_294_967_296.0
}

/// A stable pseudo-random number in [0, 1) from three integers. Each is taken as `a | 0` takes it.
pub fn hash01(a: i64, b: i64, c: i64) -> f64 {
    let mut h = (a as i32).wrapping_mul(374_761_393)
        ^ (b as i32).wrapping_mul(668_265_263)
        ^ (c as i32).wrapping_mul(1_274_126_177);
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1_274_126_177);
    h = (h ^ ((h as u32) >> 16) as i32).wrapping_mul(2_246_822_519_u32 as i32);
    f64::from((h ^ ((h as u32) >> 15) as i32) as u32) / 4_294_967_296.0
}

fn value_noise(seed: i64, x: f64, z: f64) -> f64 {
    let fade = |t: f64| t * t * (3.0 - 2.0 * t);
    let (x0, z0) = (x.floor(), z.floor());
    let (fx, fz) = (fade(x - x0), fade(z - z0));
    let (ix, iz) = (x0 as i64, z0 as i64);
    // The noise's lattice is the city's hash with the seed last.
    let a = hash01(ix, iz, seed);
    let b = hash01(ix + 1, iz, seed);
    let c = hash01(ix, iz + 1, seed);
    let d = hash01(ix + 1, iz + 1, seed);
    a + (b - a) * fx + (c - a) * fz + (a - b - c + d) * fx * fz
}

/// Fractal noise: `octaves` layers, each twice the frequency and half the weight.
pub fn fbm(seed: i64, x: f64, z: f64, octaves: i64) -> f64 {
    let (mut sum, mut amp, mut norm, mut f) = (0.0, 1.0, 0.0, 1.0);
    for o in 0..octaves {
        sum += value_noise(seed + o * 101, x * f, z * f) * amp;
        norm += amp;
        amp /= 2.0;
        f *= 2.0;
    }
    sum / norm
}
