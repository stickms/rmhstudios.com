//! The arithmetic of `audio/metronome.ts`, `clicks.ts`, `sequence.ts`, `pattern-playback.ts` and `input/mic.ts`.

pub const BPM_MIN: f64 = 30.0;
pub const BPM_MAX: f64 = 240.0;
pub const BPM_DEFAULT: f64 = 80.0;
/// How far ahead of the audio clock clicks are scheduled, and how often the lookout wakes.
pub const LOOKAHEAD_S: f64 = 0.1;
pub const TIMER_MS: i32 = 25;
pub const CLICK_S: f64 = 0.05;
pub const LEAD_S: f64 = 0.1;
/// The wait before a written rhythm's first click.
pub const PLAYBACK_LEAD_S: f64 = 0.3;
/// Whole bars of the 4/4-or-3/4 pattern before the closing downbeat.
pub const PATTERN_BARS: u32 = 2;

pub const DEFAULT_HOLD_MS: f64 = 700.0;
pub const CHORD_HOLD_MS: f64 = 1400.0;

pub fn clamp_bpm(bpm: f64) -> f64 {
    if bpm.is_nan() { BPM_DEFAULT } else { bpm.clamp(BPM_MIN, BPM_MAX) }
}

/// The downbeat is higher and louder: frequency and peak gain.
pub fn accent_of(beat: u32) -> (f64, f64) {
    if beat == 0 { (1500.0, 0.4) } else { (1000.0, 0.25) }
}

/// How late a click may be and still be played rather than skipped, in s.
pub fn grace_s(interval: f64) -> f64 {
    (interval / 4.0).min(0.05)
}

/// The metronome's grid: which clicks to schedule at each wake. Computed from the start, so nothing drifts; a click
/// the timer missed by more than the grace is left out and the beat index goes on.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub interval: f64,
    start: f64,
    per_bar: u32,
    count: u32,
    index: u32,
    pub skipped: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Click {
    /// Audio-clock time in s.
    pub at: f64,
    pub beat: u32,
    pub bar: u32,
}

impl Grid {
    pub fn new(bpm: f64, per_bar: u32, count: Option<u32>, start: f64) -> Self {
        let interval = 60.0 / clamp_bpm(bpm);
        Self { interval, start, per_bar: per_bar.max(1), count: count.unwrap_or(u32::MAX), index: 0, skipped: 0 }
    }

    fn time(&self, index: u32) -> f64 {
        self.start + f64::from(index) * self.interval
    }

    fn take(&mut self, now: f64) -> Click {
        let at = self.time(self.index).max(now);
        let click = Click { at, beat: self.index % self.per_bar, bar: self.index / self.per_bar };
        self.index += 1;
        click
    }

    /// The first click, scheduled as it starts so its time is known at once.
    pub fn first(&mut self, now: f64) -> Option<Click> {
        (self.index == 0 && self.count > 0).then(|| self.take(now))
    }

    /// The clicks due within the look-ahead.
    pub fn due(&mut self, now: f64) -> Vec<Click> {
        let kept = ((now - grace_s(self.interval) - self.start) / self.interval - 1e-9).ceil().max(0.0) as u32;
        if kept > self.index {
            self.skipped += kept.min(self.count).saturating_sub(self.index);
            self.index = kept;
        }
        let mut out = Vec::new();
        while self.index < self.count && self.time(self.index) < now + LOOKAHEAD_S {
            out.push(self.take(now));
        }
        out
    }

    pub fn done(&self) -> bool {
        self.index >= self.count
    }
}

/// The context's output latency in ms: `outputLatency`, else `baseLatency`, else unknown (0).
pub fn latency_ms(output: Option<f64>, base: Option<f64>) -> f64 {
    let ok = |x: &f64| x.is_finite() && *x > 0.0;
    output.filter(ok).or(base.filter(ok)).map_or(0.0, |s| s * 1000.0)
}

/// Ms to add to an audio-clock time (in ms) to get the `performance.now()` clock, in the scheduled frame. `stamp` is
/// `getOutputTimestamp()` as (context time s, performance time ms).
pub fn clock_offset_ms(now: f64, current_time: f64, latency: f64, stamp: Option<(f64, f64)>) -> f64 {
    if let Some((context, performance)) = stamp
        && latency > 0.0
        && context.is_finite()
        && performance.is_finite()
        && context > 0.0
        && performance > 0.0
        && performance <= now + 5.0
        && now - performance < 1500.0
    {
        return performance - context * 1000.0 - latency;
    }
    now - current_time * 1000.0
}

/// The analyser size that holds two periods of 60 Hz at this rate.
pub fn fft_size_for(sample_rate: f64) -> u32 {
    let need = 2 * (sample_rate / 60.0).ceil() as u32;
    let mut size = 2048;
    while size < need && size < 32768 {
        size *= 2;
    }
    size
}

/// A sequence's gap after note `i`; an empty list, or one 0, is a chord.
pub fn gap_after(gaps: &[f64], i: usize) -> f64 {
    let gap = if gaps.len() == 1 { gaps.first() } else { gaps.get(i) };
    gap.copied().unwrap_or(0.0).max(0.0)
}

/// Whether the notes sound together. A melody's own gaps never make a chord.
pub fn is_chord(gaps: &[f64], notes: usize) -> bool {
    notes > 1 && gaps.len() < 2 && gap_after(gaps, 0) <= 0.0
}

pub fn hold_of(holds: &[f64], i: usize, chord: bool) -> f64 {
    let hold = if holds.len() == 1 { holds.first() } else { holds.get(i) };
    hold.copied().unwrap_or(if chord { CHORD_HOLD_MS } else { DEFAULT_HOLD_MS })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_schedules_ahead_and_counts_bars() {
        let mut g = Grid::new(60.0, 4, None, 1.0);
        assert_eq!(g.first(0.9), Some(Click { at: 1.0, beat: 0, bar: 0 }));
        assert!(g.due(0.9).is_empty());
        assert_eq!(g.due(1.95), [Click { at: 2.0, beat: 1, bar: 0 }]);
        for t in 2..4 {
            g.due(f64::from(t) + 0.95);
        }
        assert_eq!(g.due(4.95), [Click { at: 5.0, beat: 0, bar: 1 }]);
    }

    #[test]
    fn a_stall_skips_and_keeps_the_grid() {
        let mut g = Grid::new(120.0, 4, None, 0.0);
        g.first(0.0);
        // Late by less than the grace: played at once.
        assert_eq!(g.due(0.53), [Click { at: 0.53, beat: 1, bar: 0 }]);
        assert_eq!(g.due(2.3), []);
        assert_eq!(g.skipped, 3);
        assert_eq!(g.due(2.45), [Click { at: 2.5, beat: 1, bar: 1 }]);
    }

    #[test]
    fn no_click_past_the_count() {
        let mut g = Grid::new(240.0, 3, Some(2), 0.0);
        g.first(0.0);
        assert_eq!(g.due(10.0), []);
        assert_eq!(g.skipped, 1);
        assert!(g.done());
        assert_eq!(Grid::new(100.0, 3, Some(0), 0.0).first(0.0), None);
    }

    #[test]
    fn tempo_latency_and_clock() {
        assert_eq!((clamp_bpm(f64::NAN), clamp_bpm(1.0), clamp_bpm(999.0)), (80.0, 30.0, 240.0));
        assert_eq!(latency_ms(Some(0.02), Some(0.01)), 20.0);
        assert_eq!(latency_ms(Some(0.0), Some(0.01)), 10.0);
        assert_eq!(latency_ms(None, None), 0.0);
        assert_eq!(clock_offset_ms(5000.0, 2.0, 0.0, Some((1.9, 4990.0))), 3000.0);
        assert_eq!(clock_offset_ms(5000.0, 2.0, 10.0, Some((1.9, 4990.0))), 3080.0);
        assert_eq!(clock_offset_ms(5000.0, 2.0, 10.0, Some((0.0, 0.0))), 3000.0);
        assert_eq!(clock_offset_ms(9000.0, 2.0, 10.0, Some((1.9, 4990.0))), 7000.0);
        assert_eq!((fft_size_for(44100.0), fft_size_for(48000.0), fft_size_for(96000.0)), (2048, 2048, 4096));
    }

    #[test]
    fn chords_and_melodies() {
        assert!(is_chord(&[], 3) && is_chord(&[0.0], 3));
        assert!(!is_chord(&[750.0], 2) && !is_chord(&[0.0, 0.0], 3) && !is_chord(&[], 1));
        assert_eq!((gap_after(&[750.0], 3), gap_after(&[1.0, 2.0], 1)), (750.0, 2.0));
        assert_eq!((hold_of(&[], 0, true), hold_of(&[], 0, false)), (1400.0, 700.0));
        assert_eq!((hold_of(&[300.0], 2, false), hold_of(&[1.0, 2.0], 1, false)), (300.0, 2.0));
    }
}
