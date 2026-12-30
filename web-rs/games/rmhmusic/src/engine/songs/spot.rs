//! `songs/spot.ts`: the bars that went wrong, drilled on their own. A spot run is never scored or saved.

use serde::{Deserialize, Serialize};

use super::score::{Song, notes_of};
use super::scoring::{Mode, Record, timing_points};

pub const SLOPPY_POINTS: f64 = 50.0;
pub const MAX_SEGMENTS: usize = 3;
pub const MAX_SEGMENT_BARS: usize = 4;
pub const MAX_MERGED_BARS: usize = MAX_SEGMENT_BARS + 2;
pub const START_TEMPO_PCT: f64 = 60.0;
pub const TEMPO_STEP_PCT: f64 = 10.0;
pub const MIN_TEMPO_PCT: f64 = 50.0;
pub const MAX_TEMPO_PCT: f64 = 100.0;
pub const SLOW_DOWN_AT: usize = 3;
pub const MIN_BPM: f64 = 20.0;

/// Which notes of a run were problems, by note index.
pub fn problem_notes(record: &Record) -> Vec<bool> {
    match record {
        Record::Wait { wrong } => wrong.iter().map(|&w| w > 0).collect(),
        Record::Play { notes, .. } => notes
            .iter()
            .map(|n| {
                n.outcome != super::scoring::Outcome::Right
                    || n.off_ms.is_none_or(|off| timing_points(off) < SLOPPY_POINTS)
            })
            .collect(),
    }
}

pub fn pass_problems(record: &Record) -> usize {
    problem_notes(record).into_iter().filter(|&p| p).count()
}

/// Problem notes per bar.
pub fn bar_problems(song: &Song, record: &Record) -> Vec<usize> {
    let mut counts = vec![0; song.bars.len()];
    let flags = problem_notes(record);
    for (i, note) in notes_of(song).iter().enumerate() {
        if flags.get(i) == Some(&true) {
            counts[note.bar] += 1;
        }
    }
    counts
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    pub from: usize,
    pub to: usize,
    pub weak_from: usize,
    pub weak_to: usize,
    pub problems: usize,
    pub from_number: usize,
    pub to_number: usize,
}

/// The number the score gives a bar: an opening pickup is 0, the first full bar 1.
pub fn bar_number(song: &Song, bar: usize) -> usize {
    bar + usize::from(song.pickup <= 0.0)
}

/// The bars worth drilling, worst first.
pub fn spot_segments(song: &Song, record: &Record) -> Vec<Segment> {
    let counts = bar_problems(song, record);
    let draft = |from, to, weak_from, weak_to, problems| Segment {
        from,
        to,
        weak_from,
        weak_to,
        problems,
        from_number: 0,
        to_number: 0,
    };
    let mut drafts = Vec::new();
    let mut i = 0;
    while i < counts.len() {
        if counts[i] == 0 {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < counts.len() && counts[j] > 0 {
            j += 1;
        }
        for a in (i..j).step_by(MAX_SEGMENT_BARS) {
            let b = (j - 1).min(a + MAX_SEGMENT_BARS - 1);
            let problems = counts[a..=b].iter().sum();
            drafts.push(draft(a.saturating_sub(1), b, a, b, problems));
        }
        i = j;
    }
    let mut merged: Vec<Segment> = Vec::new();
    for d in drafts {
        match merged.last_mut() {
            Some(last) if d.from <= last.to + 1 && d.to - last.from < MAX_MERGED_BARS => {
                last.to = last.to.max(d.to);
                last.weak_to = d.weak_to;
                last.problems += d.problems;
            }
            _ => merged.push(d),
        }
    }
    merged.sort_by(|a, b| b.problems.cmp(&a.problems).then(a.from.cmp(&b.from)));
    merged.truncate(MAX_SEGMENTS);
    for d in &mut merged {
        d.from_number = bar_number(song, d.from);
        d.to_number = bar_number(song, d.to);
    }
    merged
}

/// The segment as a song of its own.
pub fn segment_song(song: &Song, from: usize, to: usize) -> Song {
    Song {
        bars: song.bars.get(from..(to + 1).min(song.bars.len())).unwrap_or_default().to_vec(),
        // Only the song's own opening bar is a partial one.
        pickup: if from == 0 { song.pickup } else { 0.0 },
        ..song.clone()
    }
}

fn clamp_pct(pct: f64) -> f64 {
    if pct.is_finite() { pct.clamp(MIN_TEMPO_PCT, MAX_TEMPO_PCT) } else { START_TEMPO_PCT }
}

/// The metronome tempo at `pct` of the song's.
pub fn spot_bpm(song: &Song, pct: f64) -> f64 {
    f64::from(kit::js::round((song.bpm * clamp_pct(pct)) / 100.0)).max(MIN_BPM)
}

/// The tempo for the next pass.
pub fn next_tempo_pct(pct: f64, problems: usize) -> f64 {
    let at = clamp_pct(pct);
    if problems == 0 {
        (at + TEMPO_STEP_PCT).min(MAX_TEMPO_PCT)
    } else if problems >= SLOW_DOWN_AT {
        (at - TEMPO_STEP_PCT).max(MIN_TEMPO_PCT)
    } else {
        at
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pass {
    pub problems: usize,
    pub clean: bool,
    pub tempo_pct: Option<f64>,
    pub next_tempo_pct: Option<f64>,
    pub mastered: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spot {
    pub segments: Vec<Segment>,
    pub index: usize,
    pub mode: Mode,
    pub tempo_pct: Option<f64>,
    pub pass: u32,
    pub looping: bool,
    pub last: Option<Pass>,
}

#[derive(Clone, Debug)]
pub enum SpotAction {
    Open(Vec<Segment>, Mode),
    Pass(Record),
    Next,
    ToggleLoop,
    Exit,
}

fn fresh(segments: Vec<Segment>, index: usize, mode: Mode) -> Spot {
    let tempo_pct = (mode == Mode::Play).then_some(START_TEMPO_PCT);
    Spot { segments, index, mode, tempo_pct, pass: 0, looping: true, last: None }
}

/// Spot practice as a reducer: None is off.
pub fn spot_reducer(state: Option<Spot>, action: SpotAction) -> Option<Spot> {
    if let SpotAction::Open(segments, mode) = action {
        return (!segments.is_empty()).then(|| fresh(segments, 0, mode));
    }
    let mut state = state?;
    match action {
        SpotAction::Open(..) | SpotAction::Exit => None,
        SpotAction::Next => {
            let index = (state.index + 1) % state.segments.len();
            Some(fresh(state.segments, index, state.mode))
        }
        SpotAction::ToggleLoop => {
            state.looping = !state.looping;
            Some(state)
        }
        SpotAction::Pass(record) => {
            let problems = pass_problems(&record);
            let clean = problems == 0;
            let played_at = state.tempo_pct;
            let next = played_at.map(|at| next_tempo_pct(at, problems));
            let mastered = clean && played_at.is_none_or(|at| at >= MAX_TEMPO_PCT);
            state.tempo_pct = next;
            state.pass += 1;
            state.last = Some(Pass { problems, clean, tempo_pct: played_at, next_tempo_pct: next, mastered });
            Some(state)
        }
    }
}

/// Whether the next pass should start by itself.
pub fn auto_loops(state: &Spot) -> bool {
    state.looping && !state.last.is_some_and(|l| l.mastered)
}
