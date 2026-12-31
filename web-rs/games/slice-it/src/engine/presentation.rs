//! The reactive backdrop (`presentation.ts`, V7 and V13), and the reading of the stored peak envelope it needs
//! (`beatmap/envelope.ts`). Pure: the canvas calls these once a frame. The V3 spectrum envelope is not drawn by the
//! screens and is not here.

// `!(a > b)` is meant: a NaN is refused, as it is in the TypeScript.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackdropId {
    #[default]
    None,
    Pulse,
    Bars,
    Aurora,
}

/// In the order the settings offer them.
pub static BACKDROP_IDS: [BackdropId; 4] = [BackdropId::None, BackdropId::Pulse, BackdropId::Bars, BackdropId::Aurora];

impl BackdropId {
    pub fn word(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Pulse => "pulse",
            Self::Bars => "bars",
            Self::Aurora => "aurora",
        }
    }
}

/// A stored setting as a backdrop.
pub fn resolve_backdrop(id: &str) -> BackdropId {
    BACKDROP_IDS.into_iter().find(|backdrop| backdrop.word() == id).unwrap_or_default()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackdropState {
    /// 0 to 1: brightness and size.
    pub intensity: f64,
    /// 0 to 1: how close to failing.
    pub danger: f64,
}

pub fn backdrop_state(health: f64, health_max: f64, combo: f64, health_enabled: bool) -> BackdropState {
    let health_max = if health_max > 0.0 { health_max } else { 1.0 };
    let health = clamp01(health / health_max);
    let combo_term = (combo.max(0.0) / 200.0).min(1.0);
    if !health_enabled {
        return BackdropState { intensity: combo_term, danger: 0.0 };
    }
    BackdropState { intensity: health * 0.6 + combo_term * 0.4, danger: 1.0 - health }
}

pub fn backdrop_visible(backdrop: BackdropId, glow: bool, reduced_flash: bool) -> bool {
    backdrop != BackdropId::None && glow && !reduced_flash
}

/// Seconds of audio one loudness reading covers.
pub const BACKDROP_LEVEL_WINDOW: f64 = 0.06;

/// The loudest of the envelope's bytes over a span of seconds, 0 to 1.
pub fn envelope_peak(bytes: &[u8], rate: f64, from_seconds: f64, to_seconds: f64) -> f64 {
    if bytes.is_empty() || !(rate > 0.0) {
        return 0.0;
    }
    let start = (from_seconds * rate).floor().max(0.0);
    let end = (to_seconds * rate).ceil().min((bytes.len() - 1) as f64);
    if !(end >= start) {
        return 0.0;
    }
    let peak = bytes[start as usize..=end as usize].iter().copied().max().unwrap_or(0);
    f64::from(peak) / 255.0
}

/// `decodeEnvelope` of a stored `PeakEnvelope`'s `data`: base64, anything else in it skipped. Empty for junk.
pub fn decode_peak_envelope(data: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 4 * 3);
    let (mut held, mut bits) = (0u32, 0u32);
    for byte in data.bytes() {
        let six = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ => continue,
        };
        held = (held << 6) | u32::from(six);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    out
}

/// Loudness around a playback time, 0 to 1, square-rooted.
pub fn backdrop_level(envelope: &[u8], rate: f64, seconds: f64) -> f64 {
    if !(seconds >= 0.0) {
        return 0.0;
    }
    let half = BACKDROP_LEVEL_WINDOW / 2.0;
    envelope_peak(envelope, rate, seconds - half, seconds + half).sqrt()
}

/// One reading a bar over a span, into `into`. False when there is nothing to draw.
pub fn backdrop_bars(envelope: &[u8], rate: f64, from_seconds: f64, to_seconds: f64, into: &mut [f32]) -> bool {
    into.fill(0.0);
    let count = into.len();
    if count == 0 || envelope.is_empty() || !(rate > 0.0) || !(to_seconds > from_seconds) {
        return false;
    }
    let step = (to_seconds - from_seconds) / count as f64;
    for (i, bar) in into.iter_mut().enumerate() {
        let start = from_seconds + i as f64 * step;
        let level = if start < 0.0 { 0.0 } else { envelope_peak(envelope, rate, start, start + step).sqrt() };
        *bar = level as f32;
    }
    true
}

pub const BACKDROP_ATTACK_TAU: f64 = 0.045;
pub const BACKDROP_RELEASE_TAU: f64 = 0.34;

/// One frame of following the loudness: fast up, slow down.
pub fn approach_level(current: f64, target: f64, dt: f64) -> f64 {
    lag(current, target, dt, if target >= current { BACKDROP_ATTACK_TAU } else { BACKDROP_RELEASE_TAU })
}

fn clamp01(value: f64) -> f64 {
    if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 }
}

fn lag(current: f64, target: f64, dt: f64, tau: f64) -> f64 {
    if !dt.is_finite() || dt <= 0.0 || !(tau > 0.0) {
        return clamp01(current);
    }
    let k = 1.0 - (-dt / tau).exp();
    clamp01(current + (clamp01(target) - clamp01(current)) * k)
}

/// The combo at which the energy curve has spent about 63% of its range.
pub const ENERGY_HALF_COMBO: f64 = 260.0;

/// How lit the playfield is for a combo, 0 to 1.
pub fn combo_energy(combo: f64) -> f64 {
    if !combo.is_finite() || combo <= 0.0 {
        return 0.0;
    }
    1.0 - (-combo / ENERGY_HALF_COMBO).exp()
}

pub const ENERGY_RISE_TAU: f64 = 0.45;
pub const ENERGY_FALL_TAU: f64 = 0.9;

pub fn approach_energy(current: f64, target: f64, dt: f64) -> f64 {
    lag(current, target, dt, if target >= current { ENERGY_RISE_TAU } else { ENERGY_FALL_TAU })
}
