//! `lib/rmhmusic/learn/pitch/yin.ts`: monophonic pitch by the YIN algorithm (de Cheveigné and Kawahara, 2002). The
//! lag search runs on the frame low-passed and decimated to about 11 kHz, and the period it finds is refined at the
//! full rate. Sums are made in `f64` and kept in `f32`, as the TypeScript's typed arrays keep them.

use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pitch {
    /// Hz; always finite and above 0.
    pub freq: f64,
    /// Confidence, 0 to 1.
    pub clarity: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub min_freq: f64,
    pub max_freq: f64,
    /// YIN's absolute threshold on the normalised difference.
    pub threshold: f64,
    /// Frames quieter than this RMS are silence.
    pub min_rms: f64,
}

pub const DEFAULT_MIN_RMS: f64 = 0.01;

impl Default for Options {
    fn default() -> Self {
        Self { min_freq: 60.0, max_freq: 1400.0, threshold: 0.15, min_rms: DEFAULT_MIN_RMS }
    }
}

const MIN_DECIMATED_RATE: f64 = 10_000.0;
const TAPS_PER_FACTOR: usize = 8;

/// Buffers and filters kept between frames.
#[derive(Default)]
pub struct Detector {
    lowpassed: Vec<f32>,
    diff: Vec<f32>,
    fir: Vec<f32>,
    factor: usize,
}

fn fir(factor: usize) -> Vec<f32> {
    let len = TAPS_PER_FACTOR * factor - 1;
    let fc = 0.4 / factor as f64;
    let mid = (len - 1) as f64 / 2.0;
    let mut h = vec![0f32; len];
    let mut sum = 0.0;
    for (k, tap) in h.iter_mut().enumerate() {
        let x = k as f64 - mid;
        let sinc = if x == 0.0 { 2.0 * fc } else { (2.0 * PI * fc * x).sin() / (PI * x) };
        let w = 0.54 - 0.46 * (2.0 * PI * k as f64 / (len - 1) as f64).cos();
        *tap = (sinc * w) as f32;
        sum += f64::from(*tap);
    }
    for tap in &mut h {
        *tap = (f64::from(*tap) / sum) as f32;
    }
    h
}

fn raw_diff(buf: &[f32], tau: usize, window: usize) -> f64 {
    buf[..window]
        .iter()
        .zip(&buf[tau..tau + window])
        .map(|(&a, &b)| {
            let delta = f64::from(a) - f64::from(b);
            delta * delta
        })
        .fold(0.0, |sum, square| sum + square)
}

// The TypeScript's loops over the lag, which is the index and a distance into the frame both.
#[allow(clippy::needless_range_loop)]
fn yin_lag(x: &[f32], d: &mut [f32], tau_min: usize, tau_max: usize, threshold: f64) -> Option<usize> {
    let window = x.len() - tau_max;
    for tau in 1..=tau_max {
        d[tau] = raw_diff(x, tau, window) as f32;
    }
    let mut running = 0.0;
    d[0] = 1.0;
    for tau in 1..=tau_max {
        running += f64::from(d[tau]);
        d[tau] = if running > 0.0 { (f64::from(d[tau]) * tau as f64 / running) as f32 } else { 1.0 };
    }
    let mut t = (tau_min..=tau_max).find(|&t| f64::from(d[t]) < threshold)?;
    while t < tau_max && d[t + 1] < d[t] {
        t += 1;
    }
    Some(t)
}

fn parabolic(s0: f64, s1: f64, s2: f64, tau: f64) -> f64 {
    let denom = 2.0 * (2.0 * s1 - s2 - s0);
    if denom == 0.0 {
        return tau;
    }
    let shift = (s2 - s0) / denom;
    if shift.is_finite() && shift.abs() <= 1.0 { tau + shift } else { tau }
}

fn around(d: &[f32], lag: usize, max: usize) -> f64 {
    if lag > 1 && lag < max {
        parabolic(f64::from(d[lag - 1]), f64::from(d[lag]), f64::from(d[lag + 1]), lag as f64)
    } else {
        lag as f64
    }
}

fn found(rate: f64, period: f64, clarity: f64) -> Option<Pitch> {
    let freq = rate / period;
    (freq.is_finite() && freq > 0.0).then_some(Pitch { freq, clarity })
}

impl Detector {
    // `!(a > b)` turns away NaN, which `a <= b` would let through.
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn detect(&mut self, buf: &[f32], sample_rate: f64, options: &Options) -> Option<Pitch> {
        let &Options { min_freq, max_freq, threshold, min_rms } = options;
        if !sample_rate.is_finite() || sample_rate <= 0.0 || !(min_freq > 0.0) || !(max_freq > min_freq) {
            return None;
        }
        let tau_min = ((sample_rate / max_freq).floor() as usize).max(2);
        let tau_max = (sample_rate / min_freq).ceil() as usize;
        if buf.len() < 2 * tau_max || tau_min >= tau_max {
            return None;
        }
        let sum_sq = buf.iter().fold(0.0, |sum, &v| sum + f64::from(v) * f64::from(v));
        let rms = (sum_sq / buf.len() as f64).sqrt();
        // `!(>=)` also turns away NaN.
        if !(rms >= min_rms) {
            return None;
        }
        let factor = (sample_rate / MIN_DECIMATED_RATE).floor().min((sample_rate / (7.0 * max_freq)).floor()).max(1.0);
        let factor = factor as usize;
        if factor > 1 {
            if self.factor != factor {
                (self.fir, self.factor) = (fir(factor), factor);
            }
            let taps = self.fir.len();
            let n = if buf.len() >= taps { (buf.len() - taps) / factor + 1 } else { 0 };
            let rate = sample_rate / factor as f64;
            let d_min = ((rate / max_freq).floor() as usize).max(2);
            let d_max = (rate / min_freq).ceil() as usize;
            if n >= 2 * d_max && d_min < d_max {
                self.lowpassed.resize(n, 0.0);
                self.diff.resize(d_max + 1, 0.0);
                for (j, x) in self.lowpassed.iter_mut().enumerate() {
                    let from = &buf[j * factor..j * factor + taps];
                    *x = self.fir.iter().zip(from).fold(0.0, |sum, (&h, &v)| sum + f64::from(h) * f64::from(v)) as f32;
                }
                let lag = yin_lag(&self.lowpassed, &mut self.diff, d_min, d_max, threshold)?;
                let clarity = (1.0 - f64::from(self.diff[lag])).clamp(0.0, 1.0);
                let coarse = around(&self.diff, lag, d_max);
                let window = buf.len() - tau_max;
                let centre = kit::js::round(coarse * factor as f64) as usize;
                let lo = tau_min.max(centre.saturating_sub(factor));
                let hi = (tau_max - 1).min(centre + factor);
                if lo > hi {
                    return None;
                }
                let (mut best, mut best_d) = (lo, f64::INFINITY);
                for tau in lo..=hi {
                    let v = raw_diff(buf, tau, window);
                    if v < best_d {
                        (best, best_d) = (tau, v);
                    }
                }
                let refined = if best > 1 {
                    let (before, after) = (raw_diff(buf, best - 1, window), raw_diff(buf, best + 1, window));
                    parabolic(before, best_d, after, best as f64)
                } else {
                    best as f64
                };
                return found(sample_rate, refined, clarity);
            }
        }
        self.diff.resize(tau_max + 1, 0.0);
        let tau = yin_lag(buf, &mut self.diff, tau_min, tau_max, threshold)?;
        let better = around(&self.diff, tau, tau_max);
        found(sample_rate, better, (1.0 - f64::from(self.diff[tau])).clamp(0.0, 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(freq: f64, rate: f64) -> Vec<f32> {
        (0..2048)
            .map(|i| {
                let t = f64::from(i) / rate;
                (0.4 * (2.0 * PI * freq * t).sin() + 0.2 * (4.0 * PI * freq * t).sin()) as f32
            })
            .collect()
    }

    #[test]
    fn hears_a_tone_and_no_silence() {
        let mut detector = Detector::default();
        for freq in [82.41, 110.0, 261.63, 440.0, 987.77] {
            for rate in [44_100.0, 48_000.0] {
                let heard = detector.detect(&tone(freq, rate), rate, &Options::default()).expect("a note");
                assert!((1200.0 * (heard.freq / freq).log2()).abs() < 3.0, "{freq} at {rate}: {}", heard.freq);
            }
        }
        assert_eq!(detector.detect(&[0.0; 2048], 44_100.0, &Options::default()), None);
    }
}
