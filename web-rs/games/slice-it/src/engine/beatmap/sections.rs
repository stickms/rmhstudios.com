//! `sections.ts`: verse, chorus and drop boundaries from a beat-synchronous novelty curve.

use serde::Serialize;

use super::math::{exp, expm1, fixed};
use super::spectrum::Spectrogram;

const KERNEL_BEATS: usize = 8;
const MIN_SECTION_SECONDS: f64 = 6.0;
const MIN_PEAK_BEATS: usize = 8;
const PEAK_SIGMA: f64 = 0.9;
const LABEL_SIMILARITY: f64 = 0.86;
const MAX_LABELS: usize = 8;

#[derive(Clone, Debug, Serialize)]
pub struct Section {
    pub start: f64,
    pub end: f64,
    pub label: String,
    pub energy: f64,
}

fn add(sum: &mut [f32], more: &[f32]) {
    for (sum, more) in sum.iter_mut().zip(more) {
        *sum = (f64::from(*sum) + f64::from(*more)) as f32;
    }
}

fn divide(vector: &mut [f32], by: f64) {
    for v in vector {
        *v = (f64::from(*v) / by) as f32;
    }
}

fn normalise(vector: &mut [f32]) {
    let norm = vector.iter().fold(0.0f64, |sum, &v| sum + f64::from(v) * f64::from(v)).sqrt();
    if norm > 0.0 {
        divide(vector, norm);
    }
}

fn beat_features(spec: &Spectrogram, beats: &[f64]) -> Vec<Vec<f32>> {
    if spec.frames == 0 || beats.len() < 2 {
        return Vec::new();
    }
    let frame = |beat: f64| ((beat - spec.frame_time(0)) / spec.frame_duration).floor() as i64;
    beats
        .windows(2)
        .map(|w| {
            let from = frame(w[0]).max(0);
            let to = frame(w[1]).min(spec.frames as i64 - 1);
            let mut vector = vec![0.0f32; spec.bands];
            let mut count = 0;
            for f in from..=to {
                add(&mut vector, spec.row(f as usize));
                count += 1;
            }
            if count > 0 {
                divide(&mut vector, f64::from(count));
            }
            normalise(&mut vector);
            vector
        })
        .collect()
}

fn cosine(a: &[f32], b: &[f32]) -> f64 {
    a.iter().zip(b).fold(0.0f64, |sum, (&a, &b)| sum + f64::from(a) * f64::from(b))
}

fn novelty_curve(features: &[Vec<f32>]) -> Vec<f32> {
    let half = KERNEL_BEATS;
    let n = features.len();
    let mut novelty = vec![0.0f32; n];
    if n < half * 2 {
        return novelty;
    }
    let taper: Vec<f32> = (0..half)
        .map(|i| {
            let x = (i as f64 + 0.5) / half as f64;
            exp(-4.0 * x * x) as f32
        })
        .collect();
    for centre in half..n - half {
        let (mut same, mut cross, mut weight) = (0.0f64, 0.0f64, 0.0f64);
        for i in 0..half {
            for j in 0..half {
                let w = f64::from(taper[i]) * f64::from(taper[j]);
                same += w * cosine(&features[centre - 1 - i], &features[centre - 1 - j]);
                same += w * cosine(&features[centre + i], &features[centre + j]);
                cross += 2.0 * w * cosine(&features[centre - 1 - i], &features[centre + j]);
                weight += 2.0 * w;
            }
        }
        novelty[centre] = if weight > 0.0 { ((same - cross) / (2.0 * weight)) as f32 } else { 0.0 };
    }
    novelty
}

fn pick_boundaries(novelty: &[f32]) -> Vec<usize> {
    let n = novelty.len();
    if n == 0 {
        return Vec::new();
    }
    let mean = novelty.iter().fold(0.0f64, |sum, &v| sum + f64::from(v)) / n as f64;
    let variance = novelty.iter().fold(0.0f64, |sum, &v| {
        let d = f64::from(v) - mean;
        sum + d * d
    });
    let deviation = (variance / n as f64).sqrt();
    if deviation < 1e-6 {
        return Vec::new();
    }
    let threshold = mean + PEAK_SIGMA * deviation;
    let mut peaks: Vec<usize> = Vec::new();
    for i in 1..n.saturating_sub(1) {
        if f64::from(novelty[i]) <= threshold || novelty[i] <= novelty[i - 1] || novelty[i] < novelty[i + 1] {
            continue;
        }
        if let Some(previous) = peaks.last_mut()
            && i - *previous < MIN_PEAK_BEATS
        {
            if novelty[i] > novelty[*previous] {
                *previous = i;
            }
            continue;
        }
        peaks.push(i);
    }
    peaks
}

pub fn detect_sections(spec: &Spectrogram, beats: &[f64], duration: f64) -> Vec<Section> {
    let whole = || vec![Section { start: 0.0, end: duration, label: "A".into(), energy: 1.0 }];
    if beats.len() < KERNEL_BEATS * 2 + 2 || duration.is_nan() || duration <= 0.0 {
        return whole();
    }
    let features = beat_features(spec, beats);
    if features.len() < KERNEL_BEATS * 2 {
        return whole();
    }
    let boundaries = pick_boundaries(&novelty_curve(&features));
    if boundaries.is_empty() {
        return whole();
    }
    let mut edges = vec![0.0];
    edges.extend(boundaries.iter().map(|&i| beats[i]).filter(|&t| t > MIN_SECTION_SECONDS));
    edges.push(duration);
    // `edges[edges.length - 1] = duration` is already so.

    // (start, end, first beat, last beat)
    let mut spans: Vec<(f64, f64, usize, usize)> = Vec::new();
    for w in edges.windows(2) {
        let (start, end) = (w[0], w[1]);
        if end - start < MIN_SECTION_SECONDS
            && let Some(last) = spans.last_mut()
        {
            last.1 = end;
            last.3 = boundary_beat(beats, end);
            continue;
        }
        spans.push((start, end, boundary_beat(beats, start), boundary_beat(beats, end)));
    }

    let means: Vec<Vec<f32>> = spans.iter().map(|s| mean_feature(&features, s.2, s.3)).collect();
    let energies: Vec<f64> = spans.iter().map(|s| mean_energy(spec, s.0, s.1)).collect();
    let loudest = energies.iter().fold(1e-9f64, |m, &e| m.max(e));

    let mut prototypes: Vec<usize> = Vec::new();
    let label = |letter: usize| char::from(b'A' + letter as u8).to_string();
    spans
        .iter()
        .enumerate()
        .map(|(i, span)| {
            let mut matched = None;
            let mut best = LABEL_SIMILARITY;
            for (p, &prototype) in prototypes.iter().enumerate() {
                let score = cosine(&means[i], &means[prototype]);
                if score > best {
                    best = score;
                    matched = Some(p);
                }
            }
            let letter = match matched {
                Some(p) => p,
                None if prototypes.len() < MAX_LABELS => {
                    prototypes.push(i);
                    prototypes.len() - 1
                }
                None => MAX_LABELS - 1,
            };
            Section {
                start: fixed(span.0, 1000.0),
                end: fixed(span.1, 1000.0),
                label: label(letter),
                energy: fixed(1.0f64.min(energies[i] / loudest), 1000.0),
            }
        })
        .collect()
}

fn boundary_beat(beats: &[f64], time: f64) -> usize {
    let (mut lo, mut hi) = (0, beats.len() - 1);
    if time <= beats[0] {
        return 0;
    }
    if time >= beats[hi] {
        return hi;
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if beats[mid] <= time {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

fn mean_feature(features: &[Vec<f32>], from: usize, to: usize) -> Vec<f32> {
    let mut out = vec![0.0f32; features.first().map_or(0, Vec::len)];
    let start = from.min(features.len() - 1);
    let end = start.max(to.min(features.len() - 1));
    for feature in &features[start..=end] {
        add(&mut out, feature);
    }
    normalise(&mut out);
    out
}

fn mean_energy(spec: &Spectrogram, from: f64, to: f64) -> f64 {
    let first = (from / spec.frame_duration).floor().max(0.0) as i64;
    let last = ((to / spec.frame_duration).floor() as i64).min(spec.frames as i64 - 1);
    if last < first {
        return 0.0;
    }
    let mut sum = 0.0;
    for f in first..=last {
        sum += spec.row(f as usize).iter().fold(0.0f64, |frame, &v| frame + expm1(f64::from(v)));
    }
    sum / (last - first + 1) as f64
}
