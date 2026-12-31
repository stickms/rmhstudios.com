//! `lib/rmhmusic/learn/input/mic-auto.ts`: automatic sensitivity, one frame at a time. The cutoff sits a fixed
//! multiple above the room's noise floor; the gain is steered while a note sounds, down quickly and up slowly.

use super::mic_gain::clamp_mic_gain;

pub const TARGET_RMS: f64 = 0.1;
pub const AUTO_MIN_GAIN: f64 = 0.25;
pub const GATE_FACTOR: f64 = 3.0;
pub const AUTO_GATE_MIN: f64 = 0.002;
pub const AUTO_GATE_MAX: f64 = 0.04;

/// Per frame (25 ms): the exponent of the correction toward the target, loud then quiet.
const ATTACK: f64 = 0.25;
const RELEASE: f64 = 0.004;
const MAX_DROP: f64 = 0.9;
const MAX_RISE: f64 = 1.02;
const FLOOR_RISE: f64 = 0.002;
const FLOOR_FALL: f64 = 0.2;
const FLOOR_MIN: f64 = 1e-5;
/// A quiet room. Not the first frame: that buffer is partly filled and reads low.
const FLOOR_START: f64 = 0.0005;
/// A level that fell by more than this since the last frame is a note dying away.
const FALLING: f64 = 0.99;

#[derive(Clone, Debug)]
pub struct AutoLevel {
    pub gain: f64,
    pub gate: f64,
    floor: f64,
    previous: f64,
}

fn clamp_gain(g: f64) -> f64 {
    g.clamp(AUTO_MIN_GAIN, 16.0)
}

impl AutoLevel {
    pub fn new(initial_gain: f64) -> Self {
        Self {
            gain: clamp_gain(clamp_mic_gain(initial_gain)),
            gate: AUTO_GATE_MIN * 2.0,
            floor: FLOOR_START,
            previous: 0.0,
        }
    }

    /// Feeds one frame: `gain` and `gate` are what to use from now on.
    pub fn step(&mut self, rms: f64, pitched: bool) {
        if !rms.is_finite() || rms < 0.0 {
            return;
        }
        let raw = (rms / self.gain).max(FLOOR_MIN);
        // Only a found pitch is a note. Anything else is the room: it moves the floor, never the gain.
        if !pitched {
            self.floor += (raw - self.floor) * if raw < self.floor { FLOOR_FALL } else { FLOOR_RISE };
        } else if rms > 0.0 {
            let ratio = TARGET_RMS / rms;
            if rms > TARGET_RMS * 1.3 {
                self.gain *= ratio.powf(ATTACK).max(MAX_DROP);
            } else if rms < TARGET_RMS * 0.7 && rms >= self.previous * FALLING {
                self.gain *= ratio.powf(RELEASE).min(MAX_RISE);
            }
            self.gain = clamp_gain(self.gain);
        }
        self.previous = rms;
        self.gate = (self.floor * self.gain * GATE_FACTOR).clamp(AUTO_GATE_MIN, AUTO_GATE_MAX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(a: &mut AutoLevel, raw: f64, frames: usize) {
        for _ in 0..frames {
            a.step(raw * a.gain, true);
        }
    }
    fn room(a: &mut AutoLevel, raw: f64, frames: usize) {
        for _ in 0..frames {
            a.step(raw * a.gain, false);
        }
    }

    #[test]
    fn raises_a_quiet_note_slowly_and_never_past_the_top() {
        let mut a = AutoLevel::new(1.0);
        room(&mut a, 0.001, 40);
        play(&mut a, 0.02, 10);
        assert!(a.gain > 1.0 && a.gain < 1.5);
        play(&mut a, 0.02, 2000);
        assert!(a.gain > 3.0 && a.gain <= 16.0);
        play(&mut a, 0.004, 20000);
        assert_eq!(a.gain, 16.0);
    }

    #[test]
    fn brings_a_loud_note_down() {
        let mut a = AutoLevel::new(1.0);
        play(&mut a, 0.4, 30);
        assert!(a.gain < 0.6);
        play(&mut a, 0.4, 400);
        assert!(a.gain * 0.4 > TARGET_RMS * 0.7 && a.gain * 0.4 < TARGET_RMS * 1.4);
        assert!(a.gain >= AUTO_MIN_GAIN);
    }

    #[test]
    fn holds_the_gain_on_silence_and_noise() {
        let mut a = AutoLevel::new(2.0);
        room(&mut a, 0.002, 5000);
        room(&mut a, 0.0, 100);
        assert_eq!(a.gain, 2.0);
        let mut fan = AutoLevel::new(1.0);
        room(&mut fan, 0.001, 100);
        room(&mut fan, 0.05, 3000);
        assert_eq!(fan.gain, 1.0);
    }

    #[test]
    fn rises_for_a_steady_note_but_not_a_dying_one() {
        let mut a = AutoLevel::new(1.0);
        room(&mut a, 0.0005, 100);
        play(&mut a, 0.01, 400);
        assert!(a.gain > 1.5);
        let mut b = AutoLevel::new(1.0);
        for i in 0..100 {
            b.step(0.12 * 0.97f64.powi(i), true);
        }
        assert!(b.gain < 1.2);
    }

    #[test]
    fn the_cutoff_follows_the_room() {
        let mut a = AutoLevel::new(1.0);
        room(&mut a, 0.004, 2500);
        assert!((a.gate - 0.004 * GATE_FACTOR).abs() < 0.0005);
        let mut quiet = AutoLevel::new(1.0);
        room(&mut quiet, 0.0001, 400);
        assert_eq!(quiet.gate, AUTO_GATE_MIN);
        let mut loud = AutoLevel::new(1.0);
        room(&mut loud, 0.1, 400);
        assert_eq!(loud.gate, AUTO_GATE_MAX);
        let mut fan = AutoLevel::new(1.0);
        room(&mut fan, 0.002, 2500);
        let base = fan.gate;
        room(&mut fan, 0.01, 40);
        assert!(fan.gate < base * 1.5);
        room(&mut fan, 0.01, 1500);
        assert!(fan.gate > base * 2.0);
        room(&mut fan, 0.002, 30);
        assert!(fan.gate < base * 1.5);
    }

    #[test]
    fn a_note_already_sounding_is_not_learned_as_the_room() {
        let mut a = AutoLevel::new(1.0);
        let mut pitched_frames = 0;
        for i in 0..400 {
            let rms = 0.0085 * a.gain * if i == 0 { 0.45 } else { 1.0 };
            let pitched = rms >= a.gate;
            pitched_frames += usize::from(pitched);
            a.step(rms, pitched);
        }
        assert!(pitched_frames > 390 && a.gain > 1.0);
    }

    #[test]
    fn the_floor_is_kept_before_the_gain_and_nonsense_is_ignored() {
        let mut a = AutoLevel::new(4.0);
        room(&mut a, 0.002, 400);
        let mut b = AutoLevel::new(1.0);
        room(&mut b, 0.002, 400);
        assert!((a.gate / 4.0 - b.gate).abs() < 0.0005);
        for rms in [f64::NAN, -1.0, f64::INFINITY] {
            b.step(rms, true);
            assert!(b.gain.is_finite() && b.gate.is_finite());
        }
    }
}
