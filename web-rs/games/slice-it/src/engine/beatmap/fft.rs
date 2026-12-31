//! `fft.ts`: the real-input FFT the spectrogram runs on.

use std::f64::consts::PI;

use super::math::{cos, sin};

/// A radix-2 complex transform.
struct Fft {
    cos: Vec<f64>,
    sin: Vec<f64>,
    reverse: Vec<usize>,
}

impl Fft {
    fn new(size: usize) -> Self {
        let angle = |i: usize| (-2.0 * PI * i as f64) / size as f64;
        let bits = size.trailing_zeros();
        let reverse = |i: usize| (0..bits).fold(0, |r, b| (r << 1) | ((i >> b) & 1));
        Self {
            cos: (0..size / 2).map(|i| cos(angle(i))).collect(),
            sin: (0..size / 2).map(|i| sin(angle(i))).collect(),
            reverse: (0..size).map(reverse).collect(),
        }
    }

    fn transform(&self, re: &mut [f64], im: &mut [f64]) {
        let n = self.reverse.len();
        for (i, &j) in self.reverse.iter().enumerate() {
            if j > i {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            for i in (0..n).step_by(len) {
                for j in 0..half {
                    let (wr, wi) = (self.cos[j * step], self.sin[j * step]);
                    let a = i + j;
                    let b = a + half;
                    let xr = re[b] * wr - im[b] * wi;
                    let xi = re[b] * wi + im[b] * wr;
                    re[b] = re[a] - xr;
                    im[b] = im[a] - xi;
                    re[a] += xr;
                    im[a] += xi;
                }
            }
            len <<= 1;
        }
    }
}

/// The spectrum of `size` real samples through a complex transform of half that length.
pub struct RealFft {
    half: usize,
    inner: Fft,
    zr: Vec<f64>,
    zi: Vec<f64>,
    wr: Vec<f64>,
    wi: Vec<f64>,
}

impl RealFft {
    pub fn new(size: usize) -> Self {
        let half = size / 2;
        let angle = |k: usize| (-2.0 * PI * k as f64) / size as f64;
        Self {
            half,
            inner: Fft::new(half),
            zr: vec![0.0; half],
            zi: vec![0.0; half],
            wr: (0..half).map(|k| cos(angle(k))).collect(),
            wi: (0..half).map(|k| sin(angle(k))).collect(),
        }
    }

    /// Magnitudes of bins `0 .. size/2` of the windowed `input`, into `out`.
    pub fn magnitudes(&mut self, input: &[f32], window: &[f64], out: &mut [f64]) {
        let half = self.half;
        for n in 0..half {
            let i = n * 2;
            self.zr[n] = f64::from(input[i]) * window[i];
            self.zi[n] = f64::from(input[i + 1]) * window[i + 1];
        }
        self.inner.transform(&mut self.zr, &mut self.zi);
        let (zr, zi) = (&self.zr, &self.zi);
        out[0] = (zr[0] + zi[0]).abs();
        for k in 1..half {
            let k2 = half - k;
            let er = (zr[k] + zr[k2]) * 0.5;
            let ei = (zi[k] - zi[k2]) * 0.5;
            let or = (zi[k] + zi[k2]) * 0.5;
            let oi = (zr[k2] - zr[k]) * 0.5;
            let xr = er + or * self.wr[k] - oi * self.wi[k];
            let xi = ei + or * self.wi[k] + oi * self.wr[k];
            out[k] = (xr * xr + xi * xi).sqrt();
        }
    }
}

pub fn hann_window(size: usize) -> Vec<f64> {
    (0..size).map(|i| 0.5 * (1.0 - cos((2.0 * PI * i as f64) / (size - 1) as f64))).collect()
}
