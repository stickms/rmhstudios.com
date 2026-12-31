//! `lib/rmhmusic/score/editor.ts`: the score editor's rules.

use serde::{Deserialize, Serialize};

use super::melody::{event_beats, head_midi};
use super::schema::{Clef, Display};
use super::schema::{
    Dur, Event, Kind, Letter, MAX_EVENTS_PER_MEASURE, MAX_HEADS, MAX_MEASURES, Measure, Meta, NoteHead, Pitch,
    ScoreDoc, Tab, valid,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    pub measure: usize,
    pub event: usize,
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub doc: ScoreDoc,
    pub cursor: Cursor,
}

#[derive(Clone, Debug)]
pub struct State {
    pub doc: ScoreDoc,
    /// The score as last saved: a different `doc` is "unsaved changes".
    pub saved: ScoreDoc,
    pub cursor: Cursor,
    pub duration: Dur,
    pub dots: i32,
    /// Applied to the next lettered note, then cleared.
    pub accidental: i32,
    /// The octave a lettered note lands in.
    pub octave: i32,
    pub past: Vec<Snapshot>,
    pub future: Vec<Snapshot>,
}

/// `Partial<ScoreDoc['meta']>`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MetaPatch {
    pub fifths: Option<i32>,
    pub beats: Option<i32>,
    pub beat_type: Option<i32>,
    pub bpm: Option<i32>,
    pub pickup: Option<f64>,
    pub tuning: Option<Vec<i32>>,
    pub capo: Option<i32>,
    pub clef: Option<Clef>,
    pub display: Option<Display>,
}

impl MetaPatch {
    fn over(&self, meta: &Meta) -> Meta {
        Meta {
            fifths: self.fifths.unwrap_or(meta.fifths),
            beats: self.beats.unwrap_or(meta.beats),
            beat_type: self.beat_type.unwrap_or(meta.beat_type),
            bpm: self.bpm.unwrap_or(meta.bpm),
            pickup: self.pickup.unwrap_or(meta.pickup),
            tuning: self.tuning.clone().unwrap_or_else(|| meta.tuning.clone()),
            capo: self.capo.unwrap_or(meta.capo),
            clef: self.clef.unwrap_or(meta.clef),
            display: self.display.unwrap_or(meta.display),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Action {
    InsertNote {
        letter: Letter,
    },
    InsertPitch {
        pitch: Pitch,
    },
    AddHead {
        pitch: Pitch,
    },
    InsertRest,
    SetDuration {
        dur: Dur,
    },
    ToggleDot,
    SetAccidental {
        alter: i32,
    },
    ShiftOctave {
        by: i32,
    },
    ShiftPitch {
        semitones: i32,
    },
    ToggleTie,
    SetFret {
        string: i32,
        fret: i32,
    },
    AddChord {
        symbol: String,
    },
    DeleteEvent,
    MoveCursor {
        delta: i32,
    },
    MoveCursorTo {
        measure: i32,
        event: i32,
    },
    AddMeasure,
    DeleteMeasure,
    SetMeta {
        patch: MetaPatch,
    },
    /// The score that reached the server (None: the current one).
    MarkSaved {
        doc: Option<Box<ScoreDoc>>,
    },
    Undo,
    Redo,
}

const HISTORY_DEPTH: usize = 100;
const SHARP_SPELLING: [(usize, i32); 12] =
    [(0, 0), (0, 1), (1, 0), (1, 1), (2, 0), (3, 0), (3, 1), (4, 0), (4, 1), (5, 0), (5, 1), (6, 0)];
const FLAT_SPELLING: [(usize, i32); 12] =
    [(0, 0), (1, -1), (1, 0), (2, -1), (2, 0), (3, 0), (4, -1), (4, 0), (5, -1), (5, 0), (6, -1), (6, 0)];

/// The pitch of a MIDI note, spelled with sharps, or flats in a flat key.
pub fn spell_midi(midi: i32, fifths: i32) -> Pitch {
    let pc = midi.rem_euclid(12) as usize;
    let (li, alter) = if fifths < 0 { FLAT_SPELLING } else { SHARP_SPELLING }[pc];
    let mut octave = midi.div_euclid(12) - 1;
    let letter = Letter::ALL[li];
    if letter.pc() + alter < 0 {
        octave += 1;
    }
    Pitch { letter, alter, octave: octave.clamp(0, 8) }
}

/// Quarter-note beats a measure holds: the meter, or the pickup for the first measure.
pub fn measure_capacity(doc: &ScoreDoc, index: usize) -> f64 {
    if index == 0 && doc.meta.pickup > 0.0 {
        return doc.meta.pickup;
    }
    f64::from(doc.meta.beats * 4) / f64::from(doc.meta.beat_type)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MeasureStatus {
    Ok,
    Short,
    Over,
}

fn events(doc: &ScoreDoc, m: usize) -> &[Event] {
    doc.measures.get(m).map_or(&[], |x| &x.events)
}

fn used(events: &[Event]) -> f64 {
    events.iter().fold(0.0, |sum, e| sum + event_beats(e))
}

pub fn measure_status(doc: &ScoreDoc, index: usize) -> MeasureStatus {
    let used = used(events(doc, index));
    let cap = measure_capacity(doc, index);
    if (used - cap).abs() < 1e-6 {
        MeasureStatus::Ok
    } else if used < cap {
        MeasureStatus::Short
    } else {
        MeasureStatus::Over
    }
}

/// The measures that do not add up to the meter, ignoring an empty last one.
pub fn flagged_measures(doc: &ScoreDoc) -> Vec<usize> {
    (0..doc.measures.len())
        .filter(|&i| !(doc.measures[i].events.is_empty() && i == doc.measures.len() - 1))
        .filter(|&i| measure_status(doc, i) != MeasureStatus::Ok)
        .collect()
}

pub fn initial_state(doc: ScoreDoc) -> State {
    let octave = if doc.meta.clef == Clef::Bass { 3 } else { 4 };
    State {
        saved: doc.clone(),
        doc,
        cursor: Cursor::default(),
        duration: Dur::Quarter,
        dots: 0,
        accidental: 0,
        octave,
        past: Vec::new(),
        future: Vec::new(),
    }
}

/// Takes `doc` as the next score, unless it breaks a cap: then the state is as it was.
fn commit(mut state: State, doc: ScoreDoc, cursor: Cursor) -> Option<State> {
    if !valid(&doc) {
        return None;
    }
    let before = Snapshot { doc: std::mem::replace(&mut state.doc, doc), cursor: state.cursor };
    state.past.push(before);
    if state.past.len() > HISTORY_DEPTH {
        state.past.remove(0);
    }
    state.future.clear();
    state.cursor = cursor;
    Some(state)
}

fn with_events(doc: &ScoreDoc, m: usize, events: Vec<Event>) -> ScoreDoc {
    let mut doc = doc.clone();
    if let Some(measure) = doc.measures.get_mut(m) {
        measure.events = events;
    }
    doc
}

/// The cursor after the measure `m` has been filled at its end: the next measure's start, made if needed.
fn advance(mut doc: ScoreDoc, m: usize, e: usize) -> (ScoreDoc, Cursor) {
    let here = events(&doc, m);
    let full = e == here.len() && used(here) >= measure_capacity(&doc, m) - 1e-6;
    if !full {
        return (doc, Cursor { measure: m, event: e });
    }
    if m + 1 < doc.measures.len() {
        return (doc, Cursor { measure: m + 1, event: 0 });
    }
    if doc.measures.len() >= MAX_MEASURES {
        return (doc, Cursor { measure: m, event: e });
    }
    doc.measures.push(Measure::default());
    (doc, Cursor { measure: m + 1, event: 0 })
}

fn insert_event(state: &State, ev: Event) -> Option<State> {
    let Cursor { measure: m, event: e } = state.cursor;
    let mut list = events(&state.doc, m).to_vec();
    if list.len() >= MAX_EVENTS_PER_MEASURE {
        return None;
    }
    list.insert(e.min(list.len()), ev);
    let (doc, cursor) = advance(with_events(&state.doc, m, list), m, e + 1);
    let mut next = commit(state.clone(), doc, cursor)?;
    next.accidental = 0;
    Some(next)
}

impl State {
    pub fn selected(&self) -> Option<&Event> {
        events(&self.doc, self.cursor.measure).get(self.cursor.event)
    }
}

fn replace_selected(state: State, f: impl FnOnce(&mut Event)) -> Option<State> {
    let Cursor { measure: m, event: e } = state.cursor;
    let mut list = events(&state.doc, m).to_vec();
    f(list.get_mut(e)?);
    let doc = with_events(&state.doc, m, list);
    let cursor = state.cursor;
    commit(state, doc, cursor)
}

fn new_note(state: &State, heads: Vec<NoteHead>) -> Event {
    Event { kind: Kind::Note, heads, dur: state.duration, dots: state.dots, tuplet: None, chord: None }
}

/// Where the cursor goes by `delta` steps: every event, then each measure's end slot.
fn stepped(doc: &ScoreDoc, c: Cursor, delta: i32) -> Cursor {
    let Cursor { mut measure, mut event } = c;
    for _ in 0..delta.unsigned_abs() {
        if delta > 0 {
            if event < events(doc, measure).len() {
                event += 1;
            } else if measure + 1 < doc.measures.len() {
                measure += 1;
                event = 0;
            }
        } else if event > 0 {
            event -= 1;
        } else if measure > 0 {
            measure -= 1;
            event = events(doc, measure).len();
        }
    }
    Cursor { measure, event }
}

fn head(pitch: Pitch) -> NoteHead {
    NoteHead { pitch, tab: None, tie_next: None }
}

/// The state after an action, or None when nothing changes (the TypeScript returns the same object).
pub fn reduce(state: &State, a: &Action) -> Option<State> {
    let doc = &state.doc;
    match a {
        Action::InsertNote { letter } => {
            let pitch = Pitch { letter: *letter, alter: state.accidental, octave: state.octave };
            insert_event(state, new_note(state, vec![head(pitch)]))
        }
        Action::InsertPitch { pitch } => insert_event(state, new_note(state, vec![head(*pitch)])),
        Action::AddHead { pitch } => {
            let ev = state.selected()?;
            if !ev.is_note() || ev.heads.len() >= MAX_HEADS {
                return None;
            }
            let midi = 12 * (pitch.octave + 1) + pitch.letter.pc() + pitch.alter;
            if ev.heads.iter().any(|h| head_midi(h) == midi) {
                return None;
            }
            replace_selected(state.clone(), |x| x.heads.push(head(*pitch)))
        }
        Action::InsertRest => {
            insert_event(state, Event { kind: Kind::Rest, dur: state.duration, dots: state.dots, ..Event::default() })
        }
        Action::SetDuration { dur } => {
            let next = State { duration: *dur, ..state.clone() };
            if state.selected().is_none() {
                return Some(next);
            }
            // A refused edit leaves the state as it was before the choice too.
            replace_selected(next, |e| e.dur = *dur)
        }
        Action::ToggleDot => {
            let dots = (state.dots + 1) % 3;
            let next = State { dots, ..state.clone() };
            if state.selected().is_none() {
                return Some(next);
            }
            replace_selected(next, |e| e.dots = dots)
        }
        Action::SetAccidental { alter } => {
            let accidental = if state.accidental == *alter { 0 } else { *alter };
            Some(State { accidental, ..state.clone() })
        }
        Action::ShiftOctave { by } => {
            if state.selected().is_some() {
                return None;
            }
            Some(State { octave: (state.octave + by).clamp(0, 8), ..state.clone() })
        }
        Action::ShiftPitch { semitones } => {
            let fifths = doc.meta.fifths;
            replace_selected(state.clone(), |e| {
                if e.is_note() {
                    for h in &mut e.heads {
                        *h = NoteHead {
                            pitch: spell_midi(head_midi(h) + semitones, fifths),
                            tab: None,
                            tie_next: h.tied().then_some(true),
                        };
                    }
                }
            })
        }
        Action::ToggleTie => replace_selected(state.clone(), |e| {
            if !e.is_note() {
                return;
            }
            let on = !e.heads.iter().all(NoteHead::tied);
            for h in &mut e.heads {
                h.tie_next = on.then_some(true);
            }
        }),
        Action::SetFret { string, fret } => {
            let strings = doc.meta.tuning.len() as i32;
            if *string < 1 || *string > strings || !(0..=30).contains(fret) {
                return None;
            }
            let open = doc.meta.tuning[(strings - string) as usize];
            let pitch = spell_midi(open + doc.meta.capo + fret, doc.meta.fifths);
            let new = NoteHead { pitch, tab: Some(Tab { string: *string, fret: *fret }), tie_next: None };
            if state.selected().is_some_and(Event::is_note) {
                return replace_selected(state.clone(), |x| {
                    match x.heads.iter().position(|h| h.tab.is_some_and(|t| t.string == *string)) {
                        Some(same) => {
                            let tie_next = x.heads[same].tied().then_some(true);
                            x.heads[same] = NoteHead { tie_next, ..new };
                        }
                        None if x.heads.len() < MAX_HEADS => x.heads.push(new),
                        None => {}
                    }
                });
            }
            insert_event(state, new_note(state, vec![new]))
        }
        Action::AddChord { symbol } => {
            // `slice(0, 16)` counts UTF-16 units; half a pair is left out.
            let mut units = 0;
            let symbol: String = symbol
                .trim()
                .chars()
                .take_while(|c| {
                    units += c.len_utf16();
                    units <= 16
                })
                .collect();
            replace_selected(state.clone(), |e| {
                if e.is_note() {
                    e.chord = (!symbol.is_empty()).then_some(symbol);
                }
            })
        }
        Action::DeleteEvent => {
            let Cursor { measure: m, event: e } = state.cursor;
            // At the end of a measure, Backspace removes the event before the cursor.
            let at = if state.selected().is_some() { e } else { e.checked_sub(1)? };
            let mut list = events(doc, m).to_vec();
            if at < list.len() {
                list.remove(at);
            }
            commit(state.clone(), with_events(doc, m, list), Cursor { measure: m, event: at })
        }
        Action::MoveCursor { delta } => Some(State { cursor: stepped(doc, state.cursor, *delta), ..state.clone() }),
        Action::MoveCursorTo { measure, event } => {
            let m = (*measure).clamp(0, doc.measures.len() as i32 - 1) as usize;
            let event = (*event).clamp(0, events(doc, m).len() as i32) as usize;
            Some(State { cursor: Cursor { measure: m, event }, ..state.clone() })
        }
        Action::AddMeasure => {
            if doc.measures.len() >= MAX_MEASURES {
                return None;
            }
            let at = state.cursor.measure + 1;
            let mut next = doc.clone();
            next.measures.insert(at.min(next.measures.len()), Measure::default());
            commit(state.clone(), next, Cursor { measure: at, event: 0 })
        }
        Action::DeleteMeasure => {
            if doc.measures.len() <= 1 {
                return None;
            }
            let m = state.cursor.measure;
            let mut next = doc.clone();
            if m < next.measures.len() {
                next.measures.remove(m);
            }
            let cursor = Cursor { measure: m.min(next.measures.len() - 1), event: 0 };
            commit(state.clone(), next, cursor)
        }
        Action::SetMeta { patch } => {
            let mut next = doc.clone();
            next.meta = patch.over(&doc.meta);
            let strings = next.meta.tuning.len() as i32;
            for measure in &mut next.measures {
                for e in &mut measure.events {
                    for h in &mut e.heads {
                        if h.tab.is_some_and(|t| t.string > strings) {
                            h.tab = None;
                        }
                    }
                }
            }
            commit(state.clone(), next, state.cursor)
        }
        Action::MarkSaved { doc: saved } => {
            let saved = saved.as_deref().cloned().unwrap_or_else(|| doc.clone());
            Some(State { saved, ..state.clone() })
        }
        Action::Undo => {
            let mut next = state.clone();
            let prev = next.past.pop()?;
            let now = Snapshot { doc: std::mem::replace(&mut next.doc, prev.doc), cursor: next.cursor };
            next.future.insert(0, now);
            next.cursor = prev.cursor;
            Some(next)
        }
        Action::Redo => {
            if state.future.is_empty() {
                return None;
            }
            let mut next = state.clone();
            let after = next.future.remove(0);
            let now = Snapshot { doc: std::mem::replace(&mut next.doc, after.doc), cursor: next.cursor };
            next.past.push(now);
            next.cursor = after.cursor;
            Some(next)
        }
    }
}

/// The key that sets a length: 1 the shortest, 7 a whole note.
pub fn duration_key(key: &str) -> Option<Dur> {
    let n: usize = key.parse().ok().filter(|n| (1..=7).contains(n) && key.len() == 1)?;
    Some(Dur::ALL[7 - n])
}
