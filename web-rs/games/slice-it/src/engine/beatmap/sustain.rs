//! `sustain.ts`: how long a sound is held.

use super::math::expm1;
use super::onsets::Onset;
use super::spectrum::Spectrogram;

const MIN_RISE: f64 = 0.35;
const BAND_RISE_SHARE: f64 = 0.6;
const MAX_BANDS: usize = 8;
const SETTLE_FRAMES: usize = 10;
const PLATEAU_OVER_FLOOR: f64 = 1.6;
const BAND_PERSISTENCE: f64 = 0.45;
const RELEASE_FRACTION: f64 = 0.4;
const RELEASE_FRAMES: usize = 2;
const SAME_SOUND_OCTAVES: f64 = 0.75;
const NEW_NOTE_STRENGTH: f64 = 0.25;
const SMOOTH_FRAMES: usize = 3;
const LOW_SIGNIFICANCE: f64 = 0.2;
const LOW_RISE_FACTOR: f64 = 1.8;
const LOW_REATTACK_FACTOR: f64 = 1.5;

/// The frame a sound stops at, or None where the trace after the attack at `f` is no held sound.
fn follow_trace(
    energy_at: &dyn Fn(usize) -> f64,
    f: usize,
    last: usize,
    floor: f64,
    min_plateau: f64,
    reattack: bool,
) -> Option<usize> {
    if last < f + SETTLE_FRAMES + 2 {
        return None;
    }
    let mut settle: Vec<f64> = (f + SETTLE_FRAMES - 2..=f + SETTLE_FRAMES + 2).map(energy_at).collect();
    settle.sort_by(f64::total_cmp);
    let plateau = settle[settle.len() / 2];
    if plateau.is_nan() || plateau <= floor * PLATEAU_OVER_FLOOR || plateau < min_plateau {
        return None;
    }
    let smoothed = |g: usize| (0..SMOOTH_FRAMES).fold(0.0f64, |m, k| m.max(energy_at(g - k)));

    let mut low = 0;
    let mut prev2 = energy_at(f + SETTLE_FRAMES - 1);
    let mut prev1 = energy_at(f + SETTLE_FRAMES);
    for g in f + SETTLE_FRAMES + 1..=last {
        let e = energy_at(g);
        if reattack && e > prev2 * LOW_REATTACK_FACTOR && e > plateau * 0.9 && e > prev1 {
            return Some(g - 1);
        }
        prev2 = prev1;
        prev1 = e;
        if smoothed(g) < plateau * RELEASE_FRACTION {
            low += 1;
            if low >= RELEASE_FRAMES {
                return Some((f + SETTLE_FRAMES).max(g + 1 - RELEASE_FRAMES - (SMOOTH_FRAMES - 1)));
            }
        } else {
            low = 0;
        }
    }
    Some(last)
}

/// For each onset, the time its note stops sounding, or None when it is a hit.
pub fn measure_sustain_ends(
    spec: &Spectrogram,
    onsets: &[Onset],
    max_seconds: f64,
    low_envelope: &[f32],
) -> Vec<Option<f64>> {
    let (frames, bands) = (spec.frames, spec.bands);
    let max_frames = (SETTLE_FRAMES + 4).max((max_seconds / spec.frame_duration).ceil() as usize);
    let mut out = vec![None; onsets.len()];
    if frames == 0 || bands == 0 {
        return out;
    }
    let mut low_loud = 0.0;
    if !low_envelope.is_empty() {
        let mut sorted = low_envelope.to_vec();
        sorted.sort_by(f32::total_cmp);
        low_loud = f64::from(sorted[(sorted.len() as f64 * 0.9).floor() as usize]) * LOW_SIGNIFICANCE;
    }
    let linear = |g: usize, b: usize| expm1(spec.at(g, b));

    for (i, here) in onsets.iter().enumerate() {
        let f = here.frame;
        if f < 5 || f + SETTLE_FRAMES + 2 >= frames {
            continue;
        }
        let mut last = (frames - 1).min(f + max_frames);
        // A new note of the same sound ends this one where it starts.
        for next in &onsets[i + 1..] {
            if next.frame > last {
                break;
            }
            if next.strength < NEW_NOTE_STRENGTH {
                continue;
            }
            let similar = match (here.centroid, next.centroid) {
                (Some(here), Some(next)) => (next - here).abs() <= SAME_SOUND_OCTAVES,
                _ => true,
            };
            if similar {
                last = last.min(next.frame - 1);
                break;
            }
        }
        let mut end: Option<usize> = None;

        // View 1: the bands this attack raised.
        let rise = |b: usize| spec.at(f + 2, b) - spec.at(f - 4, b);
        let max_rise = (0..bands).fold(0.0f64, |m, b| m.max(rise(b)));
        if max_rise >= MIN_RISE {
            let mut ranked: Vec<(usize, f64)> = (0..bands)
                .map(|b| (b, rise(b)))
                .filter(|&(_, r)| r >= max_rise * BAND_RISE_SHARE && r >= MIN_RISE * 0.8)
                .collect();
            ranked.sort_by(|a, c| c.1.total_cmp(&a.1));
            let mut picked = vec![false; bands];
            for &(b, _) in ranked.iter().take(MAX_BANDS) {
                for near in &mut picked[b.saturating_sub(1)..bands.min(b + 2)] {
                    *near = true;
                }
            }
            // Of those, the bands still there after the settling window.
            let late_start = f + SETTLE_FRAMES - 2;
            let set: Vec<usize> = (0..bands)
                .filter(|&b| {
                    if !picked[b] {
                        return false;
                    }
                    let floor = linear(f - 4, b);
                    let early = (f + 2..=f + 4).fold(0.0f64, |m, g| m.max(linear(g, b)));
                    let late = (late_start..=f + SETTLE_FRAMES).fold(0.0f64, |s, g| s + linear(g, b))
                        / (f + SETTLE_FRAMES - late_start + 1) as f64;
                    late >= early * BAND_PERSISTENCE && late > floor * PLATEAU_OVER_FLOOR
                })
                .collect();
            if !set.is_empty() {
                let energy_at = |g: usize| set.iter().fold(0.0f64, |sum, &b| sum + linear(g, b)) / set.len() as f64;
                let floor = energy_at(f - 4).min(energy_at(f - 3)) + 1e-6;
                end = follow_trace(&energy_at, f, last, floor, 0.0, false);
            }
        }

        // View 2: the low end, which the bands above cannot resolve.
        let low_at =
            |g: usize| low_envelope.get(g.min(low_envelope.len().wrapping_sub(1))).map_or(0.0, |v| f64::from(*v));
        let low_floor = low_at(f - 4).min(low_at(f - 3)) + 1e-6;
        if low_at(f + 3) >= low_floor * LOW_RISE_FACTOR {
            let low_end = follow_trace(&low_at, f, last, low_floor, low_loud, true);
            if let Some(low_end) = low_end
                && end.is_none_or(|end| low_end > end)
            {
                end = Some(low_end);
            }
        }
        out[i] = end.map(|end| spec.frame_time(end));
    }
    out
}
