//! `math/raster.ts`: the strip chart's synthetic recording, as spike times a channel.

use super::signal::{Gaussian, Rng};

const REFRACTORY_S: f64 = 0.002;

/// Spike times in seconds, ascending, one list a channel.
// The TypeScript's phases are drawn over 6.28, not over a whole turn, and the spikes must be the same ones.
#[allow(clippy::approx_constant)]
pub fn spike_field(seed: i32, channels: usize, seconds: f64) -> Vec<Vec<f32>> {
    let mut rand = Rng::new(seed);
    let mut gauss = Gaussian::default();
    let shanks = channels.div_ceil(4);
    // Frequency, phase, depth.
    let shared = [(0.37, rand.next() * 6.28, 0.5), (1.9, rand.next() * 6.28, 0.3)];
    let per_shank: Vec<(f64, f64, f64)> = (0..shanks)
        .map(|_| {
            let f = 0.6 + rand.next() * 2.2;
            (f, rand.next() * 6.28, 0.45)
        })
        .collect();
    let rhythm =
        |(f, phase, depth): (f64, f64, f64), t: f64| (depth * (2.0 * std::f64::consts::PI * f * t + phase).sin()).exp();
    (0..channels)
        .map(|channel| {
            let base = (6.0 * (0.85 * gauss.draw(&mut rand)).exp()).clamp(0.8, 40.0);
            let shank = per_shank[channel / 4];
            let peak = base * (0.5f64 + 0.3 + 0.45).exp() * 0.8;
            let mut out: Vec<f32> = Vec::new();
            let (mut t, mut last) = (0.0, -1.0);
            loop {
                t += -rand.next().max(1e-12).ln() / peak;
                if t >= seconds {
                    break;
                }
                let gain = rhythm(shared[0], t) * rhythm(shared[1], t) * rhythm(shank, t);
                if rand.next() > (base * gain / peak).min(1.0) || t - last < REFRACTORY_S {
                    continue;
                }
                out.push(t as f32);
                last = t;
                if rand.next() < 0.05 {
                    let extra = 1 + (rand.next() * 2.0).floor() as usize;
                    for _ in 0..extra {
                        let next = last + 0.003 + rand.next() * 0.005;
                        if next < seconds {
                            out.push(next as f32);
                            last = next;
                        }
                    }
                }
            }
            out
        })
        .collect()
}
