//! Recorded sound: one track that plays, pauses and seeks, samples over it, and the clock a game judges against.
//!
//! The sums are `lib/audio/AudioManager.ts` and `lib/audio/output-clock.ts`, function for function, and hold no Web
//! Audio: `browser::tape` has that. A game says what to do with a [`Command`] and reads [`Music`], which is taken
//! anew before every message and frame.

use crate::sound::Sound;

/// What a game asks of the recorded sound.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Fetches and decodes the track at this address. It takes the place of the one before, which stops.
    Load(String),
    /// Fetches and decodes a sample ahead of its first use.
    Ready(String),
    /// Starts, or resumes, the track after this many seconds of the track's own time: the clock runs from minus it.
    Play(f64),
    Pause,
    /// To this second of the track, playing on if it was.
    Seek(f64),
    Stop,
    Rate(f64),
    /// The track's loudness, 0 to 1. Samples and sounds have their own.
    Volume(f64),
    /// A sample, now. One that is not decoded yet is fetched for next time, and `instead` sounds.
    Sample {
        url: String,
        gain: f64,
        rate: f64,
        instead: Option<Box<Sound>>,
    },
}

/// The loaded track as `AudioBuffer` has it: for a game that analyses it. [`crate::Cx::samples`] gives it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Samples {
    /// Samples a second.
    pub rate: f64,
    /// `getChannelData` of every channel.
    pub channels: Vec<Vec<f32>>,
}

/// What became of a [`Command::Load`].
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Track {
    #[default]
    None,
    Loading,
    Ready,
    /// It could not be fetched or decoded.
    Failed,
}

/// Where the sound is, as of this message. All zero on a device without Web Audio.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Music {
    pub track: Track,
    /// Seconds into the track of what is heard now: negative in a lead-in. `getCurrentTime()`.
    pub at: f64,
    /// Seconds into the track of what has been handed to the output: ahead of `at` by the output's delay, and where
    /// anything scheduled on the context's clock lives. `getRenderPosition()`.
    pub render: f64,
    pub duration: f64,
    pub playing: bool,
    /// Whether it has been started since it was loaded or stopped. `hasBegun()`.
    pub begun: bool,
    /// The context's `currentTime`, seconds.
    pub context_time: f64,
    /// The page time at which what is scheduled at `context_time` reaches the ear: what a tap is measured against.
    pub heard_ms: f64,
    /// `outputLatency || baseLatency`, milliseconds, rounded. 0 when the device does not say.
    pub latency_ms: f64,
}

/// `ctx.getOutputTimestamp()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutputTimestamp {
    pub context_time: f64,
    pub performance_time: f64,
}

/// One reading of the audio and page clocks.
#[derive(Clone, Copy, Debug)]
pub struct Observation {
    pub timestamp: Option<OutputTimestamp>,
    pub context_time: f64,
    pub perf_ms: f64,
    pub latency_seconds: f64,
}

const WINDOW: usize = 48;
const JUMP_SECONDS: f64 = 0.06;
const JUMP_COUNT: u32 = 4;
const MAX_SLEW_SECONDS: f64 = 0.0005;
const MAX_TIMESTAMP_AGE_MS: f64 = 1500.0;

/// The context time of the sound being heard, from many noisy readings.
#[derive(Default)]
pub struct OutputClock {
    samples: Vec<f64>,
    /// Whether the samples come from output timestamps.
    stamped: Option<bool>,
    applied: Option<f64>,
    outliers: u32,
}

impl OutputClock {
    pub fn observe(&mut self, o: Observation) {
        if !o.context_time.is_finite() || !o.perf_ms.is_finite() {
            return;
        }
        let usable = o.timestamp.filter(|ts| {
            ts.performance_time > 0.0
                && ts.context_time > 0.0
                && ts.performance_time <= o.perf_ms + 5.0
                && o.perf_ms - ts.performance_time < MAX_TIMESTAMP_AGE_MS
        });
        let sample = match usable {
            Some(ts) => ts.context_time - ts.performance_time / 1000.0,
            None => o.context_time - o.perf_ms / 1000.0 - o.latency_seconds.max(0.0),
        };
        if self.stamped != Some(usable.is_some()) {
            self.samples.clear();
            self.outliers = 0;
            self.stamped = Some(usable.is_some());
            self.applied = None;
        }
        if self.estimate().is_some_and(|current| (sample - current).abs() > JUMP_SECONDS) {
            self.outliers += 1;
            if self.outliers < JUMP_COUNT {
                return;
            }
            self.samples.clear();
            self.outliers = 0;
            self.applied = None;
        } else {
            self.outliers = 0;
        }
        self.samples.push(sample);
        if self.samples.len() > WINDOW {
            self.samples.remove(0);
        }
        let Some(target) = self.estimate() else { return };
        self.applied = Some(match self.applied {
            None => target,
            Some(applied) => applied + (target - applied).clamp(-MAX_SLEW_SECONDS, MAX_SLEW_SECONDS),
        });
    }

    pub fn ready(&self) -> bool {
        self.applied.is_some()
    }

    pub fn context_time_at(&self, perf_ms: f64) -> Option<f64> {
        self.applied.map(|applied| applied + perf_ms / 1000.0)
    }

    /// The page time at which what is scheduled at `context_time` is heard.
    pub fn perf_time_heard(&self, context_time: f64) -> Option<f64> {
        self.applied.map(|applied| (context_time - applied) * 1000.0)
    }

    fn estimate(&self) -> Option<f64> {
        let n = self.samples.len();
        if n == 0 {
            return None;
        }
        if self.stamped != Some(true) {
            // `currentTime` only under-reports.
            return self.samples.iter().copied().reduce(f64::max);
        }
        let mut sorted = self.samples.clone();
        sorted.sort_unstable_by(f64::total_cmp);
        let mid = n / 2;
        Some(if n % 2 == 1 { sorted[mid] } else { (sorted[mid - 1] + sorted[mid]) / 2.0 })
    }
}

/// Where a track is, from the context's clock. The browser starts and stops the sources; this says where they are.
pub struct Transport {
    pause_time: f64,
    pub playing: bool,
    pub rate: f64,
    pub duration: f64,
    offset_at_change: f64,
    time_at_change: f64,
}

impl Default for Transport {
    fn default() -> Self {
        Self { pause_time: 0.0, playing: false, rate: 1.0, duration: 0.0, offset_at_change: 0.0, time_at_change: 0.0 }
    }
}

/// How a source is to be started: `source.start(when, offset)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Begin {
    pub when: f64,
    pub offset: f64,
}

impl Transport {
    /// Where to start, `now` being the context's time.
    pub fn play(&mut self, now: f64, lead_in: f64) -> Begin {
        // A track that ran out plays again from the top.
        let paused = if self.duration > 0.0 && self.pause_time >= self.duration { 0.0 } else { self.pause_time };
        let offset = paused.max(0.0);
        // Paused during a lead-in, the position is negative: the rest of the runway is given again.
        let pending = 0.0f64.max(lead_in).max(if paused < 0.0 { -paused } else { 0.0 });
        let when = now + pending / self.rate;
        self.time_at_change = when;
        self.offset_at_change = offset;
        self.pause_time = 0.0;
        self.playing = true;
        Begin { when, offset }
    }

    pub fn render(&self, now: f64) -> f64 {
        if !self.playing {
            return self.pause_time;
        }
        self.offset_at_change + (now - self.time_at_change) * self.rate
    }

    /// `heard` is the context time of the sound being heard.
    pub fn at(&self, heard: f64) -> f64 {
        if !self.playing {
            return self.pause_time;
        }
        self.offset_at_change + (heard - self.time_at_change) * self.rate
    }

    pub fn begun(&self) -> bool {
        self.playing || self.pause_time != 0.0
    }

    /// Whether there was something to stop.
    pub fn pause(&mut self, now: f64) -> bool {
        if !self.playing {
            return false;
        }
        self.pause_time = self.render(now);
        self.playing = false;
        true
    }

    /// The source ran out by itself.
    pub fn ended(&mut self) {
        self.pause_time = self.duration;
        self.playing = false;
    }

    /// Whether it must be started again.
    pub fn seek(&mut self, seconds: f64) -> bool {
        let was = self.playing;
        self.playing = false;
        let end = if self.duration > 0.0 { self.duration } else { seconds };
        self.pause_time = 0.0f64.max(seconds.min(end));
        was
    }

    pub fn stop(&mut self) {
        self.pause_time = 0.0;
        self.playing = false;
        self.offset_at_change = 0.0;
        self.time_at_change = 0.0;
    }

    /// Whether the rate changed, so that the source's must.
    pub fn set_rate(&mut self, rate: f64, now: f64) -> bool {
        if rate == self.rate {
            return false;
        }
        if self.playing {
            self.offset_at_change = self.render(now);
            self.time_at_change = now;
        }
        self.rate = rate;
        true
    }
}

/// The gain that brings a track to a like loudness as the others (about -20 dBFS), at most four times.
pub fn normalisation<'a>(channels: impl Iterator<Item = &'a [f32]>) -> f64 {
    let (mut sum, mut count) = (0.0f64, 0u32);
    for data in channels {
        for sample in data.iter().step_by(50) {
            let sample = f64::from(*sample);
            sum += sample * sample;
            count += 1;
        }
    }
    let rms = if count > 0 { (sum / f64::from(count)).sqrt() } else { 0.0 };
    if rms > 0.0 { (0.1 / rms).min(4.0) } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lead_in_counts_up_to_the_first_sample() {
        let mut tape = Transport { duration: 60.0, ..Transport::default() };
        tape.set_rate(2.0, 0.0);
        let begin = tape.play(10.0, 2.0);
        assert_eq!(begin, Begin { when: 11.0, offset: 0.0 });
        assert_eq!((tape.at(10.0), tape.at(11.0), tape.at(12.0)), (-2.0, 0.0, 2.0));
        assert!(tape.pause(10.5));
        assert_eq!(tape.at(99.0), -1.0);
        assert_eq!(tape.play(20.0, 0.0), Begin { when: 20.5, offset: 0.0 });
    }

    #[test]
    fn the_clock_waits_for_a_jump_to_stay() {
        let mut clock = OutputClock::default();
        let seen = |context_time, perf_ms| Observation {
            timestamp: Some(OutputTimestamp { context_time, performance_time: perf_ms }),
            context_time,
            perf_ms,
            latency_seconds: 0.0,
        };
        clock.observe(seen(2.0, 1000.0));
        for i in 1..4 {
            clock.observe(seen(9.0, 1000.0 + f64::from(i)));
        }
        assert_eq!(clock.context_time_at(0.0), Some(1.0));
        clock.observe(seen(9.0, 1004.0));
        assert!((clock.context_time_at(1004.0).unwrap() - 9.0).abs() < 1e-9);
    }
}
