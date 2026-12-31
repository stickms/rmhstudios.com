//! `spectrum.ts`: the short-time transform and the log-frequency filterbank.

use super::fft::{RealFft, hann_window};
use super::math::{log1p, log2, pow, round};

pub const FRAME_SIZE: usize = 1024;
pub const HOP_SIZE: usize = 256;
const BANDS_PER_OCTAVE: f64 = 12.0;
const MIN_FREQ: f64 = 30.0;
const MAX_FREQ: f64 = 11000.0;

pub struct Spectrogram {
    /// `frames × bands` log-magnitudes, row-major.
    pub data: Vec<f32>,
    pub frames: usize,
    pub bands: usize,
    pub frame_duration: f64,
    pub band_freqs: Vec<f64>,
    centre_offset: f64,
}

impl Spectrogram {
    pub fn frame_time(&self, i: usize) -> f64 {
        i as f64 * self.frame_duration + self.centre_offset
    }

    pub fn at(&self, frame: usize, band: usize) -> f64 {
        f64::from(self.data[frame * self.bands + band])
    }

    pub fn row(&self, frame: usize) -> &[f32] {
        &self.data[frame * self.bands..(frame + 1) * self.bands]
    }
}

/// One triangular filter: its first bin and a weight for each bin from there.
struct Band {
    start: usize,
    weights: Vec<f64>,
}

fn build_filterbank(fft_size: usize, sample_rate: f64) -> (Vec<Band>, Vec<f64>) {
    let top = MAX_FREQ.min(sample_rate / 2.0 * 0.98);
    let count = 1.0f64.max((log2(top / MIN_FREQ) * BANDS_PER_OCTAVE).floor()) as usize;
    let centres: Vec<f64> = (0..=count).map(|i| MIN_FREQ * pow(2.0, i as f64 / BANDS_PER_OCTAVE)).collect();
    let bin = |hz: f64| round((hz * fft_size as f64) / sample_rate).max(0.0) as usize;

    let (mut bands, mut freqs) = (Vec::new(), Vec::new());
    for three in centres.windows(3) {
        let (lo, mid, hi) = (bin(three[0]), bin(three[1]), bin(three[2]));
        if mid <= lo || hi <= mid {
            continue;
        }
        if hi >= fft_size / 2 {
            break;
        }
        let rising = (lo..mid).map(|k| (k - lo) as f64 / (mid - lo) as f64);
        let falling = (mid..=hi).map(|k| 1.0 - (k - mid) as f64 / (hi - mid + 1) as f64);
        bands.push(Band { start: lo, weights: rising.chain(falling).collect() });
        freqs.push(three[1]);
    }
    (bands, freqs)
}

pub fn compute_spectrogram(samples: &[f32], sample_rate: f64) -> Spectrogram {
    let (filters, band_freqs) = build_filterbank(FRAME_SIZE, sample_rate);
    let bands = filters.len();
    let frames = if samples.len() < FRAME_SIZE { 0 } else { (samples.len() - FRAME_SIZE) / HOP_SIZE + 1 };
    let mut data = vec![0.0f32; frames * bands];

    let mut fft = RealFft::new(FRAME_SIZE);
    let window = hann_window(FRAME_SIZE);
    let mut magnitude = vec![0.0f64; FRAME_SIZE / 2];
    for f in 0..frames {
        fft.magnitudes(&samples[f * HOP_SIZE..], &window, &mut magnitude);
        for (b, filter) in filters.iter().enumerate() {
            let mut sum = 0.0;
            for (m, w) in magnitude[filter.start..].iter().zip(&filter.weights) {
                sum += m * w;
            }
            data[f * bands + b] = log1p(20.0 * sum) as f32;
        }
    }
    Spectrogram {
        data,
        frames,
        bands,
        frame_duration: HOP_SIZE as f64 / sample_rate,
        band_freqs,
        centre_offset: FRAME_SIZE as f64 / 2.0 / sample_rate,
    }
}
