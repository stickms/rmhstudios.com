//! `machines/staff-chords.ts`: ten triads written on one stem, each named by root and quality (and, in the inversion
//! lesson, the inversion).

use serde::{Deserialize, Serialize};

use crate::engine::content::decks::shuffle;
use crate::engine::theory::chords::{
    CHORD_QUALITIES, ChordQuality, Triad, has_double_accidental, spell_triad, triads_of,
};
use crate::engine::theory::clef::Clef;
use crate::engine::theory::scales::{Letter, SpelledNote, pitch_class};

use super::{session, unit};

pub const QUESTION_COUNT: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lesson {
    /// The qualities on the answer buttons, and the ones drawn.
    pub qualities: &'static [ChordQuality],
    pub inversions: bool,
}

pub fn lesson(lesson_id: &str) -> Option<Lesson> {
    match lesson_id {
        "chords-read-root-position" => Some(Lesson { qualities: &CHORD_QUALITIES, inversions: false }),
        "chords-read-inversions" => {
            Some(Lesson { qualities: &[ChordQuality::Major, ChordQuality::Minor], inversions: true })
        }
        _ => None,
    }
}

/// One written note: the natural it sits on and the sign before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub written: i32,
    pub accidental: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub clef: Clef,
    pub root: SpelledNote,
    pub quality: ChordQuality,
    pub inversion: u8,
    /// Lowest first.
    pub notes: Vec<Note>,
    pub midis: Vec<i32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub letter: Letter,
    pub accidental: i32,
    pub quality: ChordQuality,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inversion: Option<u8>,
}

pub type State = session::State<Question, Answer>;
pub type Event = session::Event<Answer>;

pub fn is_right(q: &Question, a: &Answer) -> bool {
    a.letter == q.root.letter
        && a.accidental == q.root.accidental
        && a.quality == q.quality
        && a.inversion.is_none_or(|i| i == q.inversion)
}

/// A lesson that asks the inversion needs one in the answer.
pub fn step(s: &mut State, event: Event, lesson: Lesson) -> Vec<session::Effect> {
    s.step(event, false, |q, a| is_right(q, a) && (!lesson.inversions || a.inversion.is_some()))
}

/// The triads a lesson draws: those that need no double sharp or flat.
pub fn triads(lesson: Lesson) -> Vec<Triad> {
    triads_of(lesson.qualities)
        .into_iter()
        .filter(|t| !has_double_accidental(&spell_triad(t.root, t.quality)))
        .collect()
}

fn pick(length: usize, rand: &mut dyn FnMut() -> f64) -> usize {
    (unit(rand()) * length as f64).floor() as usize
}

pub fn write_triad(triad: &Triad, clef: Clef, inversion: u8, rand: &mut dyn FnMut() -> f64) -> Question {
    let spelled = spell_triad(triad.root, triad.quality);
    let (lo, hi) = match (clef, inversion == 0) {
        (Clef::Treble, true) => (60, 71),
        (Clef::Treble, false) => (55, 66),
        (Clef::Bass, true) => (38, 49),
        (Clef::Bass, false) => (36, 47),
    };
    let root_pc = pitch_class(triad.root);
    let candidates: Vec<i32> = (lo..=hi).filter(|m| m % 12 == root_pc).collect();
    let root = candidates[pick(candidates.len(), rand)];
    let mut stack: Vec<(i32, i32, i32)> = triad
        .quality
        .semitones()
        .iter()
        .zip(&spelled)
        .map(|(semitones, note)| (root + semitones, root + semitones - note.accidental, note.accidental))
        .collect();
    // First inversion lifts the root, second the root and the third.
    for note in stack.iter_mut().take(usize::from(inversion)) {
        note.0 += 12;
        note.1 += 12;
    }
    kit::js::sort_few(&mut stack, |n| n.0);
    Question {
        clef,
        root: triad.root,
        quality: triad.quality,
        inversion,
        notes: stack.iter().map(|&(_, written, accidental)| Note { written, accidental }).collect(),
        midis: stack.iter().map(|n| n.0).collect(),
    }
}

/// The questions of one lesson; on the piano path (`bass`) every other one is on the bass staff.
pub fn questions(lesson_id: &str, bass: bool, rand: &mut dyn FnMut() -> f64, count: usize) -> Vec<Question> {
    let Some(lesson) = lesson(lesson_id) else { return Vec::new() };
    let all = triads(lesson);
    let mut order = lesson.qualities.to_vec();
    shuffle(&mut order, rand);
    let offset = pick(3, rand);
    let mut plan: Vec<(ChordQuality, u8)> = (0..count)
        .map(|i| (order[i % order.len()], if lesson.inversions { ((i + offset) % 3) as u8 } else { 0 }))
        .collect();
    shuffle(&mut plan, rand);
    let key = |t: &Triad| (t.root.letter, t.root.accidental, t.quality);
    let mut used: Vec<(Letter, i32, ChordQuality)> = Vec::new();
    plan.into_iter()
        .enumerate()
        .map(|(i, (quality, inversion))| {
            let pool: Vec<&Triad> = all.iter().filter(|t| t.quality == quality).collect();
            let fresh: Vec<&Triad> = pool.iter().copied().filter(|t| !used.contains(&key(t))).collect();
            let from = if fresh.is_empty() { &pool } else { &fresh };
            let triad = from[pick(from.len(), rand)];
            used.push(key(triad));
            write_triad(triad, if bass && i % 2 == 1 { Clef::Bass } else { Clef::Treble }, inversion, rand)
        })
        .collect()
}
