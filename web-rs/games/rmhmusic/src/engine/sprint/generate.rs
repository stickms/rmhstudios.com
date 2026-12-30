//! `sprint/generate.ts`: prompts dealt from a seeded source. The Daily challenge is the same for everyone on a day: its
//! prompts come from `mulberry32(daily_seed(date))`.

use serde::{Deserialize, Serialize};

use super::levels::{BAR_NOTES, DAILY_LEVELS, DAILY_PROMPTS_PER_LEVEL, Kind, LevelId, MAX_STEP, MIN_STEP};
use crate::engine::history::{days_of, key_of};
use crate::engine::theory::clef::{Clef, clef_step};
use crate::engine::learn::schemas::{Instrument, VoiceRange};
use crate::engine::voice::{voice_reading, written_range};

/// A natural on a line or space (`written`, MIDI) and the accidental printed beside it (-1 flat, +1 sharp).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub written: i32,
    pub accidental: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prompt {
    pub level: LevelId,
    pub kind: Kind,
    pub clef: Clef,
    /// Written with the treble clef's small 8 (a tenor's range): the notes sound an octave lower than written.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub octave_clef: bool,
    /// One note; a chord's notes lowest first; a bar's notes in the order they are played.
    pub notes: Vec<Note>,
}

/// The pitch a written note sounds (at the written octave).
pub fn note_midi(n: Note) -> i32 {
    n.written + n.accidental
}

/// The pitches a prompt asks for on the learner's instrument.
pub fn prompt_midis(p: &Prompt, instrument: Instrument) -> Vec<i32> {
    let shift = if (instrument == Instrument::Guitar && p.clef == Clef::Treble) || p.octave_clef { -12 } else { 0 };
    p.notes.iter().map(|n| note_midi(*n) + shift).collect()
}

fn is_natural(midi: i32) -> bool {
    matches!(midi.rem_euclid(12), 0 | 2 | 4 | 5 | 7 | 9 | 11)
}

/// The natural written on `step` of `clef`. Every step a prompt asks for has one on a piano.
fn natural_at(clef: Clef, step: i32) -> i32 {
    (21..=108).find(|&m| is_natural(m) && clef_step(clef, m) == step).unwrap_or(60)
}

/// An integer in lo..=hi.
fn int(rand: &mut impl FnMut() -> f64, lo: i32, hi: i32) -> i32 {
    lo + (hi - lo).min((rand() * f64::from(hi - lo + 1)).floor() as i32)
}

fn pick<T: Copy>(rand: &mut impl FnMut() -> f64, xs: &[T]) -> T {
    xs[int(rand, 0, xs.len() as i32 - 1) as usize]
}

/// A triad on the natural at `root_step`, spelled in thirds, each note with the accidental its quality needs.
fn triad_notes(clef: Clef, root_step: i32, major: bool) -> Vec<Note> {
    let root = natural_at(clef, root_step);
    let semis = if major { [0, 4, 7] } else { [0, 3, 7] };
    (0..3)
        .map(|i| {
            let written = natural_at(clef, root_step + 2 * i);
            Note { written, accidental: root + semis[i as usize] - written }
        })
        .collect()
}

/// Raise the lowest note of a chord by an octave (seven steps up on the staff).
fn invert(clef: Clef, notes: &[Note]) -> Vec<Note> {
    let Some((low, rest)) = notes.split_first() else { return Vec::new() };
    let step = clef_step(clef, low.written) + 7;
    let mut out = rest.to_vec();
    out.push(Note { written: natural_at(clef, step), accidental: low.accidental });
    out
}

/// A natural that takes this sharp or flat is never asked: E♯, B♯, C♭ and F♭ are other keys.
fn plain_accidental(written: i32, accidental: i32) -> bool {
    let pc = written % 12;
    match accidental {
        1 => pc != 4 && pc != 11,
        -1 => pc != 0 && pc != 5,
        _ => true,
    }
}

/// One prompt of a level.
pub fn make_prompt(level: LevelId, rand: &mut impl FnMut() -> f64) -> Prompt {
    let def = level.level();
    let clef = pick(rand, def.clefs);
    let notes = match level {
        LevelId::Note | LevelId::NoteBoth => {
            vec![Note { written: natural_at(clef, int(rand, MIN_STEP, MAX_STEP)), accidental: 0 }]
        }
        LevelId::Accidental => loop {
            let written = natural_at(clef, int(rand, MIN_STEP, MAX_STEP));
            let accidental = if rand() < 0.5 { -1 } else { 1 };
            if plain_accidental(written, accidental) {
                break vec![Note { written, accidental }];
            }
        },
        LevelId::Triad => {
            let root = int(rand, MIN_STEP, MAX_STEP - 4);
            triad_notes(clef, root, rand() < 0.5)
        }
        LevelId::Inversion => {
            let second = rand() < 0.5;
            let low = if second { 4 } else { 2 };
            let high = if second { 9 } else { 7 };
            let root = int(rand, MIN_STEP - low, MAX_STEP - high);
            let mut notes = triad_notes(clef, root, rand() < 0.5);
            notes = invert(clef, &notes);
            if second {
                notes = invert(clef, &notes);
            }
            notes
        }
        LevelId::Bar => {
            let mut steps = vec![int(rand, MIN_STEP, MAX_STEP)];
            while steps.len() < BAR_NOTES {
                let prev = steps[steps.len() - 1];
                let moves: Vec<i32> =
                    [-3, -2, -1, 1, 2, 3].into_iter().filter(|d| (MIN_STEP..=MAX_STEP).contains(&(prev + d))).collect();
                steps.push(prev + pick(rand, &moves));
            }
            steps.into_iter().map(|s| Note { written: natural_at(clef, s), accidental: 0 }).collect()
        }
    };
    Prompt { level, kind: def.kind, clef, octave_clef: false, notes }
}

fn same_prompt(a: &Prompt, b: &Prompt) -> bool {
    a.clef == b.clef && a.notes == b.notes
}

/// A prompt as the learner's instrument reads it. Guitar music is written on the treble staff only.
pub fn for_instrument(mut p: Prompt, instrument: Instrument, range: Option<VoiceRange>) -> Prompt {
    if instrument == Instrument::Voice {
        return for_voice(p, range.unwrap_or(crate::engine::voice::DEFAULT_VOICE_RANGE));
    }
    if instrument != Instrument::Guitar || p.clef != Clef::Bass {
        return p;
    }
    p.clef = Clef::Treble;
    for n in &mut p.notes {
        n.written += 12;
    }
    p
}

/// A prompt as a singer reads it: on the range's staff, moved by whole octaves so every note is written inside it.
pub fn for_voice(mut p: Prompt, range: VoiceRange) -> Prompt {
    let reading = voice_reading(range);
    let (lo, hi) = written_range(range);
    let fold = |m: i32| {
        let mut x = m;
        while x < lo {
            x += 12;
        }
        while x > hi {
            x -= 12;
        }
        x
    };
    let min = p.notes.iter().map(|n| n.written).min().unwrap_or(lo);
    let max = p.notes.iter().map(|n| n.written).max().unwrap_or(lo);
    let mut shift: Option<i32> = None;
    for k in -4..=4i32 {
        if min + 12 * k >= lo && max + 12 * k <= hi && shift.is_none_or(|s| k.abs() < (s / 12).abs()) {
            shift = Some(12 * k);
        }
    }
    for n in &mut p.notes {
        n.written = shift.map_or_else(|| fold(n.written), |s| n.written + s);
    }
    p.clef = reading.clef;
    if reading.octave_clef {
        p.octave_clef = true;
    }
    p
}

/// `count` prompts of a level, never the same one twice in a row, as `instrument` reads them.
pub fn make_run(
    level: LevelId,
    count: usize,
    rand: &mut impl FnMut() -> f64,
    instrument: Instrument,
    range: Option<VoiceRange>,
) -> Vec<Prompt> {
    let mut out: Vec<Prompt> = Vec::with_capacity(count);
    while out.len() < count {
        let p = make_prompt(level, rand);
        if out.last().is_some_and(|prev| same_prompt(prev, &p)) {
            continue;
        }
        out.push(p);
    }
    out.into_iter().map(|p| for_instrument(p, instrument, range)).collect()
}

/// Whether `s` is a real calendar date written `YYYY-MM-DD`.
pub fn is_utc_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
        && key_of(days_of(s)) == s
}

/// The UTC calendar day `now` (ms since the epoch) falls on. The only place the day is decided.
pub fn utc_date(now: f64) -> String {
    key_of((now / 86_400_000.0).floor() as i64)
}

/// FNV-1a (32-bit) of the date: the daily run's seed.
pub fn daily_seed(date: &str) -> u32 {
    date.bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// The day's challenge: every daily level in order, five prompts each, the same for everyone.
pub fn daily_run(date: &str, instrument: Instrument, range: Option<VoiceRange>) -> Vec<Prompt> {
    let mut state = daily_seed(date) as i32;
    let mut rand = move || kit::js::mulberry32(&mut state);
    DAILY_LEVELS.iter().flat_map(|&id| make_run(id, DAILY_PROMPTS_PER_LEVEL, &mut rand, instrument, range)).collect()
}
