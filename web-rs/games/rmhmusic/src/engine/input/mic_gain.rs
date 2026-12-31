//! `lib/rmhmusic/learn/input/mic-gain.ts`: the microphone's gain, cutoff and hum filter, and their sliders.

use serde::{Deserialize, Serialize};

pub const MIN_MIC_GAIN: f64 = 1.0;
pub const MAX_MIC_GAIN: f64 = 16.0;
pub const DEFAULT_MIC_GAIN: f64 = 1.0;
/// Slider positions: 0 (gain 1) to this (gain 16), four steps per doubling.
pub const MIC_GAIN_STEPS: i32 = 16;

pub const MIN_MIC_GATE: f64 = 0.002;
pub const MAX_MIC_GATE: f64 = 0.2;
pub const DEFAULT_MIC_GATE: f64 = 0.01;
pub const MIC_GATE_STEPS: i32 = 20;

/// `Math.round` (the kit's gives an `i32`).
fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// A gain repaired into range; anything that is not a finite number is the default.
pub fn clamp_mic_gain(gain: f64) -> f64 {
    if gain.is_finite() { gain.clamp(MIN_MIC_GAIN, MAX_MIC_GAIN) } else { DEFAULT_MIC_GAIN }
}

/// The gain a slider position stands for (log scale, two decimals).
pub fn gain_from_step(step: f64) -> f64 {
    let s = if step.is_finite() { round(step).clamp(0.0, f64::from(MIC_GAIN_STEPS)) } else { 0.0 };
    round(2f64.powf(s / 4.0) * 100.0) / 100.0
}

/// The slider position nearest a gain.
pub fn step_from_gain(gain: f64) -> i32 {
    round(clamp_mic_gain(gain).log2() * 4.0) as i32
}

pub fn clamp_mic_gate(gate: f64) -> f64 {
    if gate.is_finite() { gate.clamp(MIN_MIC_GATE, MAX_MIC_GATE) } else { DEFAULT_MIC_GATE }
}

/// The cutoff a slider position stands for.
pub fn gate_from_step(step: f64) -> f64 {
    let s = if step.is_finite() { round(step).clamp(0.0, f64::from(MIC_GATE_STEPS)) } else { 0.0 };
    round(MIN_MIC_GATE * 10f64.powf(s / 10.0) * 1e5) / 1e5
}

/// The slider position nearest a cutoff.
pub fn step_from_gate(gate: f64) -> i32 {
    round((clamp_mic_gate(gate) / MIN_MIC_GATE).log10() * 10.0) as i32
}

/// A level in decibels relative to full scale.
pub fn level_to_db(level: f64) -> f64 {
    round(20.0 * level.max(1e-6).log10())
}

/// The mains frequency whose hum is notched out, with its second harmonic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MicHum {
    #[default]
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "50")]
    Fifty,
    #[serde(rename = "60")]
    Sixty,
}

impl MicHum {
    pub const ALL: [MicHum; 3] = [MicHum::Off, MicHum::Fifty, MicHum::Sixty];

    pub fn hz(self) -> Option<f64> {
        match self {
            MicHum::Off => None,
            MicHum::Fifty => Some(50.0),
            MicHum::Sixty => Some(60.0),
        }
    }
}

/// What the microphone chain is told. With `auto` the level controller chooses the gain and the cutoff.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MicSettings {
    pub auto: bool,
    pub gain: f64,
    pub gate: f64,
    pub hum: MicHum,
}

impl Default for MicSettings {
    fn default() -> Self {
        Self { auto: true, gain: DEFAULT_MIC_GAIN, gate: DEFAULT_MIC_GATE, hum: MicHum::Off }
    }
}

impl MicSettings {
    /// Repaired field by field.
    pub fn normalized(self) -> Self {
        Self { gain: clamp_mic_gain(self.gain), gate: clamp_mic_gate(self.gate), ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gain_is_logarithmic_and_repaired() {
        assert_eq!(gain_from_step(0.0), 1.0);
        assert_eq!(gain_from_step(4.0), 2.0);
        assert_eq!(gain_from_step(16.0), 16.0);
        assert_eq!(gain_from_step(99.0), 16.0);
        assert_eq!(gain_from_step(f64::NAN), 1.0);
        for step in 0..=MIC_GAIN_STEPS {
            assert_eq!(step_from_gain(gain_from_step(f64::from(step))), step);
        }
        assert_eq!(clamp_mic_gain(0.0), 1.0);
        assert_eq!(clamp_mic_gain(100.0), 16.0);
        assert_eq!(clamp_mic_gain(f64::INFINITY), 1.0);
    }

    #[test]
    fn gate_slider_and_decibels() {
        assert_eq!(gate_from_step(0.0), 0.002);
        assert_eq!(gate_from_step(20.0), 0.2);
        for step in 0..=MIC_GATE_STEPS {
            assert_eq!(step_from_gate(gate_from_step(f64::from(step))), step);
        }
        assert_eq!(clamp_mic_gate(1.0), 0.2);
        assert_eq!(clamp_mic_gate(f64::NAN), 0.01);
        assert_eq!(level_to_db(0.002), -54.0);
        assert_eq!(level_to_db(0.2), -14.0);
        assert_eq!(level_to_db(0.0), -120.0);
    }

    #[test]
    fn settings_are_repaired() {
        let s = MicSettings { auto: false, gain: 50.0, gate: -1.0, hum: MicHum::Fifty }.normalized();
        assert_eq!((s.auto, s.gain, s.gate, s.hum), (false, 16.0, 0.002, MicHum::Fifty));
        assert_eq!(MicSettings::default().normalized(), MicSettings::default());
    }
}
