//! `lib/rmhmusic/score/player.ts`, without the clock or the sound: the screen waits (`Cx::later`) as long as a call
//! says, then calls [`Player::fire`], and plays what that returns. Every entry is timed from one origin, so lateness
//! never accumulates. A wait made before a later call is stale: [`Player::turn`] tells which.

use super::playback::{TimelineEntry, beat_ms, total_beats};

/// Longest a single note is held.
pub const MAX_HOLD_MS: f64 = 8000.0;
/// A note is let go this fraction of its length after it starts.
const HOLD_FRACTION: f64 = 0.96;

/// A note to start, and how long to hold it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voice {
    pub midi: i32,
    pub hold_ms: f64,
    /// How many start together, when more than one.
    pub chord_of: Option<usize>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Fired {
    pub voices: Vec<Voice>,
    /// The entry that sounds now.
    pub position: Option<usize>,
    /// How long until the next `fire`.
    pub wait: Option<f64>,
    /// Playback reached the end.
    pub ended: bool,
}

#[derive(Clone, Copy, Debug)]
enum Phase {
    Entry(usize),
    End(usize),
}

#[derive(Debug)]
pub struct Player {
    pub timeline: Vec<TimelineEntry>,
    bpm: f64,
    playing: bool,
    scale: f64,
    index: usize,
    origin: f64,
    looped: Option<(usize, usize)>,
    phase: Phase,
    /// Goes up with every wait: a wait of an older turn is ignored.
    pub turn: u32,
}

impl Player {
    pub fn new(timeline: Vec<TimelineEntry>, bpm: f64) -> Self {
        Self {
            timeline,
            bpm,
            playing: false,
            scale: 1.0,
            index: 0,
            origin: 0.0,
            looped: None,
            phase: Phase::Entry(0),
            turn: 0,
        }
    }

    pub fn playing(&self) -> bool {
        self.playing
    }

    fn ms(&self) -> f64 {
        beat_ms(self.bpm, self.scale)
    }

    fn arm_entry(&mut self, i: usize, now: f64) -> Option<f64> {
        self.turn += 1;
        let at = self.timeline.get(i)?.at_beat;
        self.phase = Phase::Entry(i);
        self.index = i;
        Some((self.origin + at * self.ms() - now).max(0.0))
    }

    fn arm_end(&mut self, i: usize, now: f64) -> Option<f64> {
        self.turn += 1;
        let entry = self.timeline.get(i)?;
        let end = entry.at_beat + entry.beats;
        self.phase = Phase::End(i);
        Some((self.origin + end * self.ms() - now).max(0.0))
    }

    fn finish(&mut self) -> Fired {
        self.turn += 1;
        self.playing = false;
        self.index = 0;
        Fired { ended: true, ..Fired::default() }
    }

    fn rebase(&mut self, i: usize, now: f64) {
        self.origin = now - self.timeline.get(i).map_or(0.0, |e| e.at_beat) * self.ms();
    }

    /// Starts from an entry (None: where it stopped). The screen lets go of what sounds first.
    pub fn play(&mut self, from: Option<usize>, now: f64) -> Option<f64> {
        if self.timeline.is_empty() {
            return None;
        }
        self.playing = true;
        let start = from.unwrap_or(self.index).min(self.timeline.len() - 1);
        self.rebase(start, now);
        self.arm_entry(start, now)
    }

    pub fn pause(&mut self) {
        self.turn += 1;
        self.playing = false;
    }

    pub fn seek(&mut self, i: usize, now: f64) -> Option<f64> {
        let to = i.min(self.timeline.len().saturating_sub(1));
        self.index = to;
        if !self.playing {
            return None;
        }
        self.rebase(to, now);
        self.arm_entry(to, now)
    }

    pub fn set_speed(&mut self, s: f64, now: f64) -> Option<f64> {
        if s.is_nan() || s <= 0.0 {
            return None;
        }
        if !self.playing {
            self.scale = s;
            return None;
        }
        let beat = (now - self.origin) / self.ms();
        self.scale = s;
        self.origin = now - beat * self.ms();
        match self.phase {
            Phase::Entry(i) => self.arm_entry(i, now),
            Phase::End(i) => self.arm_end(i, now),
        }
    }

    pub fn set_loop(&mut self, range: Option<(usize, usize)>) {
        self.looped = range;
    }

    /// The wait is over.
    pub fn fire(&mut self, now: f64) -> Fired {
        if !self.playing {
            return Fired::default();
        }
        match self.phase {
            Phase::Entry(i) => {
                let Some(entry) = self.timeline.get(i) else { return self.finish() };
                let chord_of = (entry.notes.len() > 1).then_some(entry.notes.len());
                let ms = self.ms();
                let voices = entry
                    .notes
                    .iter()
                    .map(|n| Voice { midi: n.midi, hold_ms: (n.beats * ms * HOLD_FRACTION).min(MAX_HOLD_MS), chord_of })
                    .collect();
                let last = self.looped.map_or(self.timeline.len() - 1, |l| l.1);
                let wait = if i < last { self.arm_entry(i + 1, now) } else { self.arm_end(i, now) };
                Fired { voices, position: Some(i), wait, ended: false }
            }
            Phase::End(_) => match self.looped {
                Some((from, to)) if from < self.timeline.len() => {
                    let end = self.timeline.get(to + 1).map_or_else(|| total_beats(&self.timeline), |n| n.at_beat);
                    self.origin += (end - self.timeline[from].at_beat) * self.ms();
                    Fired { wait: self.arm_entry(from, now), ..Fired::default() }
                }
                _ => self.finish(),
            },
        }
    }
}
