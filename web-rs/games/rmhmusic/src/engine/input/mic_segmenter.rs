//! `lib/rmhmusic/learn/input/mic-segmenter.ts`: per-frame pitch guesses into note on and off. A note starts once it
//! has held for a few frames and ends after a few silent ones. With `reattack` (songs), a level that rises 6 dB
//! again after decaying starts the same pitch anew.

use super::events::{NoteEvent, Source};

const ON_FRAMES: u32 = 3;
const OFF_FRAMES: u32 = 4;
const MIC_VELOCITY: f64 = 0.8;
pub const REATTACK_WINDOW_MS: f64 = 80.0;
pub const REATTACK_RISE: f64 = 2.0;
pub const REATTACK_MIN_MS: f64 = 120.0;
/// Levels remembered for the window (25 ms frames).
const RING: usize = 6;

#[derive(Clone, Copy, Debug)]
pub struct PitchFrame {
    pub midi: i32,
    pub cents: f64,
    pub rms: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct Segmenter {
    active: Option<i32>,
    candidate: Option<i32>,
    candidate_count: u32,
    silent_count: u32,
    started_at: f64,
    peak: f64,
    ring: [(f64, f64); RING],
    ring_next: usize,
    ring_size: usize,
}

fn off(midi: i32, time: f64) -> NoteEvent {
    NoteEvent { on: false, midi, velocity: MIC_VELOCITY, time, source: Source::Mic, cents: None }
}

fn on(midi: i32, time: f64, cents: f64) -> NoteEvent {
    NoteEvent { on: true, midi, velocity: MIC_VELOCITY, time, source: Source::Mic, cents: Some(cents) }
}

impl Segmenter {
    fn begin(&mut self, time: f64, rms: Option<f64>) {
        (self.started_at, self.peak) = (time, rms.unwrap_or(0.0));
        (self.ring_next, self.ring_size) = (0, 0);
        if let Some(rms) = rms {
            self.remember(time, rms);
        }
    }

    fn remember(&mut self, time: f64, rms: f64) {
        self.ring[self.ring_next] = (time, rms);
        self.ring_next = (self.ring_next + 1) % RING;
        self.ring_size = RING.min(self.ring_size + 1);
    }

    fn recent_low(&self, time: f64) -> f64 {
        let near = self.ring[..self.ring_size].iter().filter(|(t, _)| time - t <= REATTACK_WINDOW_MS);
        near.fold(f64::INFINITY, |low, &(_, level)| low.min(level))
    }

    /// Feeds one analysis frame (None: no clear pitch); returns what it caused.
    pub fn push(&mut self, frame: Option<PitchFrame>, time: f64, reattack: bool) -> Vec<NoteEvent> {
        let Some(frame) = frame else {
            (self.candidate, self.candidate_count) = (None, 0);
            let Some(active) = self.active else { return Vec::new() };
            self.silent_count += 1;
            if self.silent_count < OFF_FRAMES {
                return Vec::new();
            }
            (self.active, self.silent_count) = (None, 0);
            return vec![off(active, time)];
        };
        self.silent_count = 0;
        if self.active == Some(frame.midi) {
            (self.candidate, self.candidate_count) = (None, 0);
            if let Some(rms) = frame.rms.filter(|r| reattack && r.is_finite()) {
                let low = self.recent_low(time);
                if time - self.started_at >= REATTACK_MIN_MS
                    && rms >= REATTACK_RISE * low
                    && low <= self.peak / REATTACK_RISE
                {
                    self.begin(time, Some(rms));
                    return vec![off(frame.midi, time), on(frame.midi, time, frame.cents)];
                }
                self.peak = self.peak.max(rms);
                self.remember(time, rms);
            }
            return Vec::new();
        }
        if self.candidate == Some(frame.midi) {
            self.candidate_count += 1;
        } else {
            (self.candidate, self.candidate_count) = (Some(frame.midi), 1);
        }
        if self.candidate_count < ON_FRAMES {
            return Vec::new();
        }
        let mut events: Vec<NoteEvent> = self.active.map(|midi| off(midi, time)).into_iter().collect();
        events.push(on(frame.midi, time, frame.cents));
        self.active = Some(frame.midi);
        (self.candidate, self.candidate_count) = (None, 0);
        self.begin(time, frame.rms);
        events
    }

    /// Releases the sounding note, if any (the microphone is switched off).
    pub fn flush(&mut self, time: f64) -> Option<NoteEvent> {
        let ended = self.active.take();
        (self.candidate, self.candidate_count, self.silent_count) = (None, 0, 0);
        ended.map(|midi| off(midi, time))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(midi: i32) -> Option<PitchFrame> {
        Some(PitchFrame { midi, cents: 0.0, rms: None })
    }
    fn short(events: &[NoteEvent]) -> Vec<(bool, i32)> {
        events.iter().map(|e| (e.on, e.midi)).collect()
    }

    #[test]
    fn on_after_three_frames_and_off_after_four_silent() {
        let mut s = Segmenter::default();
        assert!(s.push(f(60), 0.0, false).is_empty() && s.push(f(60), 1.0, false).is_empty());
        assert_eq!(s.push(f(60), 2.0, false), vec![on(60, 2.0, 0.0)]);
        assert!(s.push(f(60), 3.0, false).is_empty());
        for t in 4..7 {
            assert!(s.push(None, f64::from(t), false).is_empty());
        }
        assert_eq!(s.push(None, 7.0, false), vec![off(60, 7.0)]);
        assert!(s.push(None, 8.0, false).is_empty());
    }

    #[test]
    fn another_note_replaces_only_when_stable() {
        let mut s = Segmenter::default();
        for t in 0..3 {
            s.push(f(60), f64::from(t), false);
        }
        assert!(s.push(f(62), 3.0, false).is_empty() && s.push(f(62), 4.0, false).is_empty());
        assert_eq!(short(&s.push(f(62), 5.0, false)), [(false, 60), (true, 62)]);
        assert!(s.push(f(61), 6.0, false).is_empty());
        for _ in 0..3 {
            assert!(s.push(f(62), 7.0, false).is_empty());
        }
        s.push(None, 8.0, false);
        s.push(None, 9.0, false);
        s.push(f(62), 10.0, false);
        for _ in 0..3 {
            assert!(s.push(None, 11.0, false).is_empty());
        }
        assert_eq!(s.push(None, 12.0, false).len(), 1);
    }

    #[test]
    fn flush_releases_once() {
        let mut s = Segmenter::default();
        assert_eq!(s.flush(0.0), None);
        for t in 0..3 {
            s.push(f(60), f64::from(t), false);
        }
        assert_eq!(s.flush(9.0), Some(off(60, 9.0)));
        assert_eq!(s.flush(10.0), None);
    }

    fn at(midi: i32, rms: f64) -> Option<PitchFrame> {
        Some(PitchFrame { midi, cents: 0.0, rms: Some(rms) })
    }

    #[test]
    fn a_second_strike_is_a_new_note_only_when_asked() {
        let levels = [0.2, 0.2, 0.2, 0.18, 0.12, 0.08, 0.05, 0.05, 0.15, 0.2, 0.2];
        let play = |reattack| {
            let mut s = Segmenter::default();
            let all = levels.iter().enumerate().flat_map(|(i, &rms)| s.push(at(64, rms), i as f64 * 25.0, reattack));
            all.map(|e| (e.on, e.time)).collect::<Vec<_>>()
        };
        assert_eq!(play(false), [(true, 50.0)]);
        assert_eq!(play(true), [(true, 50.0), (false, 200.0), (true, 200.0)]);
    }

    #[test]
    fn a_wavering_note_is_one_note() {
        let mut s = Segmenter::default();
        let levels = [0.1, 0.1, 0.1, 0.12, 0.09, 0.12, 0.1, 0.13, 0.1];
        let all: Vec<_> =
            levels.iter().enumerate().flat_map(|(i, &rms)| s.push(at(60, rms), i as f64 * 25.0, true)).collect();
        assert_eq!(short(&all), [(true, 60)]);
        assert!(s.push(f(60), 300.0, true).is_empty());
    }
}
