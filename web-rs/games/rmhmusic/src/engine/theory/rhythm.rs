//! `theory/rhythm.ts`: written rhythm as data, and what is read off it. Beats are quarter notes.

kit::names!(RhythmValue { Whole = "whole", Half = "half", Quarter = "quarter", Eighth = "eighth" });
kit::names!(Meter { FourFour = "4/4", ThreeFour = "3/4" });

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RhythmNote {
    pub value: RhythmValue,
    pub dotted: bool,
    pub rest: bool,
    pub tie_to_next: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RhythmPattern {
    pub meter: Meter,
    pub notes: Vec<RhythmNote>,
}

pub fn meter_beats(meter: Meter) -> f64 {
    if meter == Meter::ThreeFour { 3.0 } else { 4.0 }
}

/// How many beats a written note lasts (a dot adds half).
pub fn note_beats(value: RhythmValue, dotted: bool) -> f64 {
    let beats = match value {
        RhythmValue::Whole => 4.0,
        RhythmValue::Half => 2.0,
        RhythmValue::Quarter => 1.0,
        RhythmValue::Eighth => 0.5,
    };
    beats * if dotted { 1.5 } else { 1.0 }
}

fn beats_of(n: &RhythmNote) -> f64 {
    note_beats(n.value, n.dotted)
}

pub fn bar_beats(pattern: &RhythmPattern) -> f64 {
    pattern.notes.iter().fold(0.0, |sum, n| sum + beats_of(n))
}

/// What is wrong with a pattern, or None when it is a good bar. (The words are for tests; no page says them.)
pub fn pattern_problem(pattern: &RhythmPattern) -> Option<&'static str> {
    let notes = &pattern.notes;
    if notes.is_empty() {
        return Some("empty bar");
    }
    if (bar_beats(pattern) - meter_beats(pattern.meter)).abs() > 1e-9 {
        return Some("the notes do not add up to the meter");
    }
    for (i, note) in notes.iter().enumerate() {
        if !note.tie_to_next {
            continue;
        }
        let Some(next) = notes.get(i + 1) else { return Some("the last note is tied to nothing") };
        if note.rest || next.rest {
            return Some("a rest cannot be tied");
        }
    }
    None
}

/// The beat each written note starts on, from 0.
pub fn note_starts(pattern: &RhythmPattern) -> Vec<f64> {
    let mut at = 0.0;
    pattern
        .notes
        .iter()
        .map(|note| {
            let start = at;
            at += beats_of(note);
            start
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct SoundEvent {
    pub start: f64,
    pub end: f64,
    /// The written notes that make it: one, or several joined by ties.
    pub notes: Vec<usize>,
}

/// The bar's sounds, in order: rests are silence and a tied note joins the one before it.
pub fn sound_events(pattern: &RhythmPattern) -> Vec<SoundEvent> {
    let starts = note_starts(pattern);
    let mut events: Vec<SoundEvent> = Vec::new();
    let mut open = false;
    for (i, note) in pattern.notes.iter().enumerate() {
        let start = starts[i];
        let end = start + beats_of(note);
        if note.rest {
            open = false;
            continue;
        }
        match events.last_mut() {
            Some(last) if open => {
                last.end = end;
                last.notes.push(i);
            }
            _ => {
                events.push(SoundEvent { start, end, notes: vec![i] });
                open = true;
            }
        }
        if !note.tie_to_next {
            open = false;
        }
    }
    events
}

pub fn onset_beats(pattern: &RhythmPattern) -> Vec<f64> {
    sound_events(pattern).iter().map(|e| e.start).collect()
}

pub fn beat_ms(bpm: f64) -> f64 {
    60_000.0 / bpm
}

pub fn onset_times_ms(pattern: &RhythmPattern, bpm: f64, start_ms: f64) -> Vec<f64> {
    let per = beat_ms(bpm);
    onset_beats(pattern).iter().map(|b| start_ms + b * per).collect()
}

pub fn bar_ms(pattern: &RhythmPattern, bpm: f64) -> f64 {
    meter_beats(pattern.meter) * beat_ms(bpm)
}

/// Which written notes are beamed together: runs of two or more plain eighths that start in the same beat.
pub fn beam_groups(pattern: &RhythmPattern) -> Vec<Vec<usize>> {
    let starts = note_starts(pattern);
    let mut groups = Vec::new();
    let mut run: Vec<usize> = Vec::new();
    let flush = |run: &mut Vec<usize>, groups: &mut Vec<Vec<usize>>| {
        if run.len() >= 2 {
            groups.push(run.clone());
        }
        run.clear();
    };
    for (i, note) in pattern.notes.iter().enumerate() {
        let plain = note.value == RhythmValue::Eighth && !note.rest && !note.dotted;
        if !plain {
            flush(&mut run, &mut groups);
            continue;
        }
        let beat = starts[i].floor();
        if run.last().is_some_and(|&last| starts[last].floor() != beat) {
            flush(&mut run, &mut groups);
        }
        run.push(i);
    }
    flush(&mut run, &mut groups);
    groups
}

/// One spoken item of a bar: a note or rest, or a beamed group of eighths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarWord {
    pub value: RhythmValue,
    pub dotted: bool,
    pub rest: bool,
    pub count: usize,
    pub tied: bool,
}

pub fn describe_bar(pattern: &RhythmPattern) -> Vec<BarWord> {
    let groups = beam_groups(pattern);
    let mut words = Vec::new();
    for (i, note) in pattern.notes.iter().enumerate() {
        if groups.iter().any(|g| g[1..].contains(&i)) {
            continue;
        }
        let group = groups.iter().find(|g| g[0] == i);
        let last = group.and_then(|g| g.last()).map_or(note, |&at| &pattern.notes[at]);
        words.push(BarWord {
            value: note.value,
            dotted: note.dotted,
            rest: note.rest,
            count: group.map_or(1, Vec::len),
            tied: last.tie_to_next,
        });
    }
    words
}
