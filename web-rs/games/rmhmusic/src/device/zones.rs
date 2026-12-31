//! `audio/instruments/zones.ts` and `chord.ts`: a zone is one recording, and any other note is it played faster or
//! slower. The maps themselves are `data/sound.rs`.

use kit::js;

/// File, the MIDI note it sounds, tune in cents, loudness trim in dB, where the note begins in s.
pub type Zone = (&'static str, i32, f64, f64, f64);

mod data {
    use super::Zone;
    include!("../../data/sound.rs");
}

pub fn zones_of(id: super::InstrumentId) -> &'static [Zone] {
    data::ZONES[id as usize]
}

pub const DEFAULT_VELOCITY: f64 = 0.8;

fn clamp01(v: f64) -> f64 {
    if v.is_finite() { v.clamp(0.05, 1.0) } else { DEFAULT_VELOCITY }
}

/// The closest zone within `max_shift` semitones and the playback rate that lands on the note. A tie goes to the zone
/// above: shifting down keeps the timbre fuller.
pub fn nearest_zone<'a>(zones: impl IntoIterator<Item = &'a Zone>, midi: i32, max_shift: i32) -> Option<(Zone, f64)> {
    let best = zones.into_iter().min_by_key(|z| ((midi - z.1).abs(), -z.1))?;
    ((midi - best.1).abs() <= max_shift).then(|| (*best, playback_rate(midi, best)))
}

pub fn playback_rate(midi: i32, zone: &Zone) -> f64 {
    2f64.powf(f64::from(midi - zone.1) / 12.0 + zone.2 / 1200.0)
}

/// Never silent, 1 at full velocity.
pub fn velocity_gain(v: f64) -> f64 {
    0.2 + 0.8 * clamp01(v).powf(1.6)
}

/// The low-pass cutoff that darkens soft notes (the piano).
pub fn velocity_cutoff_hz(v: f64) -> f64 {
    700.0 + 11000.0 * clamp01(v).powf(1.5)
}

/// Whether every note in the range has a loaded zone near enough.
pub fn coverage(loaded: &[Zone], range: (i32, i32), max_shift: i32) -> bool {
    (range.0..=range.1).all(|midi| nearest_zone(loaded, midi, max_shift).is_some())
}

pub const STRUM_HUMANISE_MS: f64 = 3.0;

/// Start offsets in seconds for `n` voices, never out of order; `strum_ms` 0 is a block chord.
pub fn strum_offsets(n: usize, strum_ms: f64, mut rand: impl FnMut() -> f64) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::with_capacity(n);
    for i in 0..n {
        if i == 0 || strum_ms <= 0.0 {
            out.push(0.0);
            continue;
        }
        let jitter = (rand() * 2.0 - 1.0) * STRUM_HUMANISE_MS;
        let ms = (i as f64 * strum_ms + jitter).max(out[i - 1] * 1000.0 + 1.0);
        out.push(ms / 1000.0);
    }
    out
}

/// The humanise dice of a chord, seeded by its notes: the same chord always strums the same way.
pub fn chord_dice(midis: &[i32]) -> impl FnMut() -> f64 + use<> {
    let mut seed: i32 = 0x9e37_79b9_u32 as i32;
    for &m in midis {
        seed = (seed ^ m).wrapping_mul(0x85eb_ca6b_u32 as i32);
    }
    move || js::mulberry32(&mut seed)
}

/// Per-voice gain for `n` voices sounding together.
pub fn chord_gain(n: usize) -> f64 {
    if n > 1 { 1.0 / (n as f64).sqrt() } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::super::InstrumentId;
    use super::*;

    #[test]
    fn every_instrument_covers_its_range() {
        for id in InstrumentId::ALL {
            let meta = id.meta();
            assert!(coverage(zones_of(id), meta.range, meta.max_shift), "{}", id.as_str());
        }
    }

    #[test]
    fn nearest_and_rate() {
        let zones = [("a", 60, 0.0, 0.0, 0.0), ("b", 62, 0.0, 0.0, 0.0)];
        assert_eq!(nearest_zone(&zones, 61, 1).unwrap().0.0, "b");
        assert_eq!(nearest_zone(&zones, 65, 1), None);
        assert_eq!(playback_rate(72, &zones[0]), 2.0);
        assert_eq!(velocity_gain(1.0), 1.0);
        assert!(velocity_gain(0.0) > 0.2);
        assert_eq!(velocity_cutoff_hz(1.0), 11700.0);
    }

    #[test]
    fn strums_in_order() {
        assert_eq!(strum_offsets(0, 12.0, || 0.5), Vec::<f64>::new());
        assert_eq!(strum_offsets(3, 0.0, || 0.5), [0.0; 3]);
        assert_eq!(strum_offsets(3, 12.0, || 0.5), [0.0, 0.012, 0.024]);
        let offsets = strum_offsets(6, 1.0, chord_dice(&[60, 64, 67]));
        assert!(offsets.windows(2).all(|w| w[1] > w[0]));
        assert_eq!(chord_dice(&[60, 64])(), chord_dice(&[60, 64])());
        assert_eq!(chord_gain(4), 0.5);
    }
}
