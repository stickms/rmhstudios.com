//! `lib/rmhmusic/learn/tuner/machine.ts`: silent → listening → locked(target, cents) → silent, and muted while its own
//! reference tone sounds. One event for each microphone frame. The reasons for each number are written there.

use serde::{Deserialize, Serialize};

use crate::engine::notes::freq_to_midi;

pub const MIN_RMS: f64 = 0.01;
pub const MIN_CLARITY: f64 = 0.9;
pub const WINDOW: usize = 9;
pub const LOCK_FRAMES: u32 = 3;
pub const SWITCH_FRAMES: u32 = 4;
pub const HYSTERESIS_ST: f64 = 0.4;
pub const IN_TUNE_CENTS: f64 = 5.0;
pub const IN_TUNE_EXIT_CENTS: f64 = 8.0;
pub const IN_TUNE_HOLD_MS: f64 = 300.0;
pub const HOLD_MS: f64 = 400.0;
pub const FAR_CENTS: f64 = 100.0;
pub const FAR_EXIT_CENTS: f64 = 90.0;
/// `input/echo-window.ts`.
pub const ECHO_TAIL_MS: f64 = 400.0;
/// `theory/fretboard.ts`: E2 A2 D3 G3 B3 E4.
pub const STRINGS: [i32; 6] = [40, 45, 50, 55, 59, 64];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    #[default]
    Chromatic,
    Guitar,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub time: f64,
    /// The fundamental heard, Hz; none for none.
    pub freq: Option<f64>,
    pub clarity: f64,
    pub rms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Advice {
    Up,
    Down,
    Hold,
    InTune,
    Far,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Locked {
    pub recent: Vec<f64>,
    pub target: i32,
    /// The reading's distance from `target` in cents (folded onto a string); negative is flat.
    pub cents: f64,
    pub heard: i32,
    pub in_tune: bool,
    pub band_since: Option<f64>,
    pub advice: Advice,
    pub challenger: Option<i32>,
    pub challenger_streak: u32,
    pub last_voiced: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase", rename_all_fields = "camelCase")]
pub enum Reading {
    Silent,
    Muted { until: f64 },
    Listening { recent: Vec<f64>, candidate: i32, streak: u32, last_voiced: f64 },
    Locked(Locked),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct State {
    pub preset: Preset,
    #[serde(flatten)]
    pub reading: Reading,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event {
    Frame {
        frame: Frame,
    },
    Preset {
        preset: Preset,
    },
    /// A reference tone is sounding until `end`, on the frames' clock.
    Reference {
        end: f64,
    },
    Reset,
}

fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// `reading` − `target` in semitones, folded by octaves into −6…6 for a string.
fn offset(preset: Preset, reading: f64, target: i32) -> f64 {
    let d = reading - f64::from(target);
    if preset == Preset::Guitar { d - 12.0 * round(d / 12.0) } else { d }
}

fn nearest_target(preset: Preset, reading: f64) -> i32 {
    if preset == Preset::Chromatic {
        return round(reading) as i32;
    }
    let mut best = STRINGS[0];
    for t in STRINGS {
        let a = offset(preset, reading, t).abs();
        let b = offset(preset, reading, best).abs();
        if a < b - 1e-9 || ((a - b).abs() <= 1e-9 && (reading - f64::from(t)).abs() < (reading - f64::from(best)).abs())
        {
            best = t;
        }
    }
    best
}

/// The lower median: always one of the values.
fn lower_median(values: &[f64]) -> f64 {
    let mut sorted = [0.0; WINDOW];
    let n = values.len().min(WINDOW);
    for (i, &value) in values.iter().take(n).enumerate() {
        let mut j = i;
        while j > 0 && sorted[j - 1] > value {
            sorted[j] = sorted[j - 1];
            j -= 1;
        }
        sorted[j] = value;
    }
    sorted[n.saturating_sub(1) >> 1]
}

struct Judged {
    in_tune: bool,
    band_since: Option<f64>,
    advice: Advice,
}

fn judge(preset: Preset, prev: Option<&Locked>, cents: f64, time: f64) -> Judged {
    let size = cents.abs();
    let was_far = prev.is_some_and(|p| p.advice == Advice::Far);
    if preset == Preset::Guitar && size > if was_far { FAR_EXIT_CENTS } else { FAR_CENTS } {
        return Judged { in_tune: false, band_since: None, advice: Advice::Far };
    }
    let was_in_band = prev.is_some_and(|p| matches!(p.advice, Advice::Hold | Advice::InTune));
    if size > if was_in_band { IN_TUNE_EXIT_CENTS } else { IN_TUNE_CENTS } {
        let advice = if cents < 0.0 { Advice::Up } else { Advice::Down };
        return Judged { in_tune: false, band_since: None, advice };
    }
    if let Some(prev) = prev.filter(|p| p.in_tune) {
        return Judged { in_tune: true, band_since: prev.band_since, advice: Advice::InTune };
    }
    // Held long enough only counts time spent inside the narrow band.
    let before = prev.and_then(|p| p.band_since);
    let since = if size <= IN_TUNE_CENTS { Some(before.unwrap_or(time)) } else { before };
    let in_tune = since.is_some_and(|since| time - since >= IN_TUNE_HOLD_MS);
    Judged { in_tune, band_since: since, advice: if in_tune { Advice::InTune } else { Advice::Hold } }
}

fn lock_on(preset: Preset, recent: Vec<f64>, target: i32, reading: f64, time: f64) -> Reading {
    let cents = offset(preset, reading, target) * 100.0;
    let judged = judge(preset, None, cents, time);
    Reading::Locked(Locked {
        recent,
        target,
        cents,
        heard: round(reading) as i32,
        in_tune: judged.in_tune,
        band_since: judged.band_since,
        advice: judged.advice,
        challenger: None,
        challenger_streak: 0,
        last_voiced: time,
    })
}

impl State {
    pub fn new(preset: Preset) -> Self {
        Self { preset, reading: Reading::Silent }
    }

    fn frame(&mut self, f: Frame) -> bool {
        if !f.time.is_finite() {
            return false;
        }
        if let Reading::Muted { until } = self.reading {
            if f.time < until {
                return false;
            }
            self.reading = Reading::Silent;
            self.frame(f);
            return true;
        }
        let voiced = f.freq.filter(|&freq| {
            freq.is_finite() && freq > 0.0 && f.clarity >= MIN_CLARITY && f.rms >= MIN_RMS
        });
        let Some(freq) = voiced else {
            let last = match &self.reading {
                Reading::Listening { last_voiced, .. } => *last_voiced,
                Reading::Locked(locked) => locked.last_voiced,
                _ => return false,
            };
            if f.time - last >= HOLD_MS {
                self.reading = Reading::Silent;
                return true;
            }
            return false;
        };
        let preset = self.preset;
        let mut recent = match &self.reading {
            Reading::Listening { recent, .. } => recent.clone(),
            Reading::Locked(locked) => locked.recent.clone(),
            _ => Vec::new(),
        };
        recent.push(freq_to_midi(freq));
        if recent.len() > WINDOW {
            recent.remove(0);
        }
        let reading = lower_median(&recent);
        let nearest = nearest_target(preset, reading);
        let dist = |t: i32| offset(preset, reading, t).abs();

        if let Reading::Locked(s) = &self.reading {
            // Another target wins only by a margin, for several frames running.
            let (mut challenger, mut streak) = (None, 0);
            if nearest != s.target && dist(s.target) - dist(nearest) >= HYSTERESIS_ST {
                challenger = Some(nearest);
                streak = if s.challenger == Some(nearest) { s.challenger_streak + 1 } else { 1 };
                if streak >= SWITCH_FRAMES {
                    self.reading = lock_on(preset, recent, nearest, reading, f.time);
                    return true;
                }
            }
            let cents = offset(preset, reading, s.target) * 100.0;
            let judged = judge(preset, Some(s), cents, f.time);
            self.reading = Reading::Locked(Locked {
                recent,
                target: s.target,
                cents,
                heard: round(reading) as i32,
                in_tune: judged.in_tune,
                band_since: judged.band_since,
                advice: judged.advice,
                challenger,
                challenger_streak: streak,
                last_voiced: f.time,
            });
            return true;
        }
        // The candidate keeps its place unless another target is clearly nearer.
        let kept = match &self.reading {
            Reading::Listening { candidate, streak, .. } if dist(*candidate) - dist(nearest) < HYSTERESIS_ST => {
                Some((*candidate, *streak + 1))
            }
            _ => None,
        };
        let (candidate, streak) = kept.unwrap_or((nearest, 1));
        self.reading = if streak >= LOCK_FRAMES {
            lock_on(preset, recent, candidate, reading, f.time)
        } else {
            Reading::Listening { recent, candidate, streak, last_voiced: f.time }
        };
        true
    }

    /// Takes an event. False when it changed nothing.
    pub fn step(&mut self, event: &Event) -> bool {
        match *event {
            Event::Frame { frame } => self.frame(frame),
            Event::Preset { preset } => {
                if !matches!(self.reading, Reading::Muted { .. }) {
                    self.reading = Reading::Silent;
                }
                self.preset = preset;
                true
            }
            Event::Reference { end } => {
                let until = end + ECHO_TAIL_MS;
                if matches!(self.reading, Reading::Muted { until: now } if now >= until) {
                    return false;
                }
                self.reading = Reading::Muted { until };
                true
            }
            Event::Reset => {
                if self.reading == Reading::Silent {
                    return false;
                }
                self.reading = Reading::Silent;
                true
            }
        }
    }

    pub fn advice(&self) -> Option<Advice> {
        match &self.reading {
            Reading::Locked(locked) => Some(locked.advice),
            _ => None,
        }
    }

    /// The note to name: the target, or what was heard when it is far from every string.
    pub fn shown(&self) -> Option<i32> {
        match &self.reading {
            Reading::Locked(l) => Some(if l.advice == Advice::Far { l.heard } else { l.target }),
            _ => None,
        }
    }
}
