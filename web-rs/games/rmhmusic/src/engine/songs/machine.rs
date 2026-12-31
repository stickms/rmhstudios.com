//! `songs/machine.ts`: playing a song, as one explicit machine.

use serde::{Deserialize, Serialize};

use super::score::{Song, Version, notes_of};
use super::scoring::{
    MAX_WRONG, MIC_ONSET_MS, Mode, Outcome, PlayNote, Record, Summary, summarize_play, summarize_wait,
};
use crate::engine::input::events::{NoteEvent, Source};
use crate::engine::scoring::timing::ZERO_MS;
use crate::engine::sprint::machine::same_note;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StopReason {
    Away,
    Dialog,
    Sound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SaveOutcome {
    Saved,
    Failed,
    Unauthorized,
    Invalid,
    Unsaved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    Saved,
    SignedOut,
    Unsaved,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    Ready {
        stopped: Option<StopReason>,
    },
    Waiting {
        index: usize,
        wrong: i32,
        counts: Vec<i32>,
        since: f64,
        last_wrong: Option<i32>,
    },
    Counting {
        token: u32,
    },
    Playing {
        t0: f64,
        beat_ms: f64,
        latency_ms: f64,
        mic_onset_ms: f64,
        cursor: i32,
        /// Each note's result; None while its window is open.
        notes: Vec<Option<PlayNote>>,
        extras: i32,
    },
    Saving {
        summary: Summary,
        record: Record,
        attempt: u32,
    },
    Failed {
        summary: Summary,
        record: Record,
        attempt: u32,
    },
    Done {
        after: After,
        summary: Summary,
        record: Record,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub mode: Mode,
    /// How many runs have started: the play-along run's token.
    pub runs: u32,
    /// Each note's sounding pitch.
    pub pitches: Vec<i32>,
    /// Each note's onset in beats.
    pub onsets: Vec<f64>,
    pub phase: Phase,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Start { at: f64 },
    Begin { token: u32, t0: f64, beat_ms: f64, latency_ms: f64, calibrated: bool },
    Skip,
    Tick { at: f64 },
    Note(NoteEvent),
    Stop(StopReason),
    Answered { attempt: u32, outcome: SaveOutcome },
    Retry,
    Again,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Prepare { token: u32 },
    Halt,
    Save { attempt: u32, run: Record, summary: Summary },
}

/// A skipped note is recorded as this many wrong notes.
pub const SKIPPED_WRONG: i32 = 2;

impl State {
    pub fn new(song: &Song, version: Version, mode: Mode) -> Self {
        let notes = notes_of(song);
        Self {
            mode,
            runs: 0,
            pitches: notes.iter().map(|n| version.sounding(n.written)).collect(),
            onsets: notes.iter().map(|n| n.onset).collect(),
            phase: Phase::Ready { stopped: None },
        }
    }

    pub fn record(&self) -> Option<&Record> {
        match &self.phase {
            Phase::Saving { record, .. } | Phase::Failed { record, .. } | Phase::Done { record, .. } => Some(record),
            _ => None,
        }
    }

    pub fn summary(&self) -> Option<&Summary> {
        match &self.phase {
            Phase::Saving { summary, .. } | Phase::Failed { summary, .. } | Phase::Done { summary, .. } => {
                Some(summary)
            }
            _ => None,
        }
    }

    fn onset(&self, i: usize) -> f64 {
        self.onsets.get(i).copied().unwrap_or(0.0)
    }

    /// When note i's window is closed for every input. Only while playing.
    fn close_at(&self, i: usize) -> f64 {
        let Phase::Playing { t0, beat_ms, latency_ms, mic_onset_ms, .. } = self.phase else { return 0.0 };
        t0 + self.onset(i) * beat_ms + ZERO_MS + latency_ms.max(0.0) + mic_onset_ms
    }

    fn save(&mut self, record: Record, summary: Summary, mut effects: Vec<Effect>) -> Vec<Effect> {
        effects.push(Effect::Save { attempt: 1, run: record.clone(), summary });
        self.phase = Phase::Saving { summary, record, attempt: 1 };
        effects
    }

    /// Advances a play-along run to `at`: the cursor, and every window closed by then.
    fn advance(&mut self, at: f64) -> Vec<Effect> {
        let closed: Vec<f64> = (0..self.onsets.len()).map(|i| self.close_at(i)).collect();
        let last = self.onsets.len().saturating_sub(1);
        let Phase::Playing { t0, beat_ms, cursor, ref mut notes, extras, .. } = self.phase else { return Vec::new() };
        let mut next = cursor;
        while ((next + 1) as usize) < self.onsets.len() && t0 + self.onsets[(next + 1) as usize] * beat_ms <= at {
            next += 1;
        }
        for (i, note) in notes.iter_mut().enumerate() {
            if note.is_none() && closed[i] <= at {
                *note = Some(PlayNote { outcome: Outcome::Missed, off_ms: None });
            }
        }
        if let Some(done) = notes.iter().copied().collect::<Option<Vec<_>>>()
            && at >= closed.get(last).copied().unwrap_or(0.0)
        {
            let summary = summarize_play(&done, extras);
            return self.save(Record::Play { notes: done, extras }, summary, vec![Effect::Halt]);
        }
        if let Phase::Playing { ref mut cursor, .. } = self.phase {
            *cursor = next;
        }
        Vec::new()
    }

    /// One event; what the screen is to carry out.
    pub fn step(&mut self, e: Event) -> Vec<Effect> {
        match e {
            Event::Again => {
                let halt = matches!(self.phase, Phase::Counting { .. } | Phase::Playing { .. });
                self.phase = Phase::Ready { stopped: None };
                return if halt { vec![Effect::Halt] } else { Vec::new() };
            }
            Event::Stop(why) => {
                if !matches!(self.phase, Phase::Counting { .. } | Phase::Playing { .. } | Phase::Waiting { .. }) {
                    return Vec::new();
                }
                self.phase = Phase::Ready { stopped: Some(why) };
                return vec![Effect::Halt];
            }
            _ => {}
        }
        let same = Vec::new();
        match self.phase {
            Phase::Ready { .. } => {
                let Event::Start { at } = e else { return same };
                self.runs += 1;
                if self.mode == Mode::Wait {
                    self.phase = Phase::Waiting { index: 0, wrong: 0, counts: Vec::new(), since: at, last_wrong: None };
                    return same;
                }
                self.phase = Phase::Counting { token: self.runs };
                vec![Effect::Prepare { token: self.runs }]
            }
            Phase::Waiting { ref mut index, ref mut wrong, ref mut counts, since, ref mut last_wrong } => {
                let played = match e {
                    Event::Skip => None,
                    Event::Note(n) if n.on && n.time >= since => Some(n),
                    _ => return same,
                };
                let Some(&want) = self.pitches.get(*index) else { return same };
                if let Some(n) = played
                    && !same_note(n.source, n.midi, want)
                {
                    *wrong = (*wrong + 1).min(MAX_WRONG);
                    *last_wrong = Some(n.midi);
                    return same;
                }
                counts.push(if played.is_none() { SKIPPED_WRONG.max(*wrong) } else { *wrong });
                if counts.len() == self.pitches.len() {
                    let counts = counts.clone();
                    let summary = summarize_wait(&counts);
                    return self.save(Record::Wait { wrong: counts }, summary, Vec::new());
                }
                *index += 1;
                *wrong = 0;
                *last_wrong = None;
                same
            }
            Phase::Counting { token } => {
                let Event::Begin { token: for_run, t0, beat_ms, latency_ms, calibrated } = e else { return same };
                if for_run != token {
                    return same;
                }
                self.phase = Phase::Playing {
                    t0,
                    beat_ms,
                    latency_ms,
                    mic_onset_ms: if calibrated { 0.0 } else { MIC_ONSET_MS },
                    cursor: -1,
                    notes: vec![None; self.pitches.len()],
                    extras: 0,
                };
                same
            }
            Phase::Playing { t0, beat_ms, latency_ms, mic_onset_ms, ref mut notes, ref mut extras, .. } => {
                if let Event::Tick { at } = e {
                    return self.advance(at);
                }
                let Event::Note(n) = e else { return same };
                if !n.on {
                    return same;
                }
                let t = n.time - latency_ms - if n.source == Source::Mic { mic_onset_ms } else { 0.0 };
                let onsets = &self.onsets;
                // The open note of this pitch whose window holds it, the nearest if several; else the nearest open
                // note, which it then answers wrongly.
                let mut best: Option<(usize, f64, bool)> = None;
                for (i, note) in notes.iter().enumerate() {
                    if note.is_some() {
                        continue;
                    }
                    let off = t - (t0 + onsets[i] * beat_ms);
                    if off.abs() > ZERO_MS {
                        continue;
                    }
                    let right = same_note(n.source, n.midi, self.pitches[i]);
                    let better = match best {
                        None => true,
                        Some((_, held, was)) => (right && !was) || (right == was && off.abs() < held.abs()),
                    };
                    if better {
                        best = Some((i, off, right));
                    }
                }
                let Some((i, off, right)) = best else {
                    let first = t0 - ZERO_MS;
                    let last = t0 + onsets.last().copied().unwrap_or(0.0) * beat_ms + ZERO_MS;
                    if t >= first && t <= last {
                        *extras += 1;
                    }
                    return same;
                };
                let outcome = if right { Outcome::Right } else { Outcome::Wrong };
                notes[i] = Some(PlayNote { outcome, off_ms: Some((off + 0.5).floor()) });
                same
            }
            Phase::Saving { summary, ref record, attempt } => {
                let Event::Answered { attempt: answered, outcome } = e else { return same };
                if answered != attempt {
                    return same;
                }
                let record = record.clone();
                self.phase = match outcome {
                    SaveOutcome::Saved => Phase::Done { after: After::Saved, summary, record },
                    SaveOutcome::Unauthorized => Phase::Done { after: After::SignedOut, summary, record },
                    SaveOutcome::Unsaved | SaveOutcome::Invalid => {
                        Phase::Done { after: After::Unsaved, summary, record }
                    }
                    SaveOutcome::Failed => Phase::Failed { summary, record, attempt },
                };
                same
            }
            Phase::Failed { summary, ref record, attempt } => {
                if e != Event::Retry {
                    return same;
                }
                let (record, attempt) = (record.clone(), attempt + 1);
                self.phase = Phase::Saving { summary, record: record.clone(), attempt };
                vec![Effect::Save { attempt, run: record, summary }]
            }
            Phase::Done { .. } => same,
        }
    }

    /// The note the cursor is on, -1 for none.
    pub fn cursor(&self) -> i32 {
        match self.phase {
            Phase::Waiting { index, .. } => index as i32,
            Phase::Playing { cursor, .. } => cursor,
            _ => -1,
        }
    }

    /// Each note's pencil mark: right (true), wrong, or none yet.
    pub fn marks(&self) -> Vec<Option<bool>> {
        let mut out = vec![None; self.pitches.len()];
        let put = |out: &mut Vec<Option<bool>>, marks: Vec<Option<bool>>| {
            for (slot, mark) in out.iter_mut().zip(marks) {
                *slot = mark;
            }
        };
        let waited = |counts: &[i32]| counts.iter().map(|&c| Some(c == 0)).collect();
        let played = |notes: &[Option<PlayNote>]| {
            notes.iter().map(|r| r.map(|r| r.outcome == Outcome::Right)).collect::<Vec<_>>()
        };
        match (&self.phase, self.record()) {
            (Phase::Waiting { counts, .. }, _) => put(&mut out, waited(counts)),
            (Phase::Playing { notes, .. }, _) => put(&mut out, played(notes)),
            (_, Some(Record::Wait { wrong })) => put(&mut out, waited(wrong)),
            (_, Some(Record::Play { notes, .. })) => {
                put(&mut out, notes.iter().map(|r| Some(r.outcome == Outcome::Right)).collect());
            }
            _ => {}
        }
        out
    }

    /// When the screen should next send `Tick`.
    pub fn next_due(&self) -> Option<f64> {
        let Phase::Playing { t0, beat_ms, cursor, ref notes, .. } = self.phase else { return None };
        let next = (cursor + 1) as usize;
        if next < self.onsets.len() {
            return Some(t0 + self.onsets[next] * beat_ms);
        }
        let mut due = self.close_at(self.onsets.len().saturating_sub(1));
        for (i, note) in notes.iter().enumerate() {
            if note.is_none() {
                due = due.max(self.close_at(i));
            }
        }
        Some(due)
    }
}
