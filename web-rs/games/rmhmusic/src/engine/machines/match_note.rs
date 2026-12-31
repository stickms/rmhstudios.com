//! `machines/match-note.ts`: ten target notes, each played or sung with up to three tries; the best try is the
//! target's points, the score their mean.

use serde::{Deserialize, Serialize};

use crate::engine::content::decks::deal_rounds;
use crate::engine::learn::schemas::VoiceRange;
use crate::engine::scoring::pitch::{PlayedPitch, pitch_points};
use crate::engine::scoring::stars::{score_from_points, stars_for};
use crate::engine::theory::intervals::IntervalName;
use crate::engine::voice::{range_naturals, voice_range};

use super::CompleteOutcome;

pub const TARGET_COUNT: usize = 10;
pub const TRIES: usize = 3;
/// Notes closer together than this are one try.
pub const SAME_TICK_MS: f64 = 100.0;
pub const HEAR_MS: f64 = 900.0;
pub const INTERVAL_GAP_MS: f64 = 700.0;

/// One note to match; interval singing also gives the first note and the interval's name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Target {
    pub midi: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<i32>,
    /// The interval's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interval: Option<String>,
}

/// A note as the hub reports it (cents only from the microphone).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Played {
    #[serde(rename = "type", with = "on_off")]
    pub on: bool,
    pub midi: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cents: Option<f64>,
    pub time: f64,
}

mod on_off {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(on: &bool, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(if *on { "on" } else { "off" })
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<bool, D::Error> {
        Ok(String::deserialize(from)? == "on")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Try {
    pub midi: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cents: Option<f64>,
    pub time: f64,
    pub points: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum State {
    Asking {
        cards: Vec<Target>,
        index: usize,
        correct: u32,
        points: Vec<f64>,
        tries: Vec<Try>,
        /// Interval targets only: whether the first note has sounded.
        #[serde(skip_serializing_if = "Option::is_none")]
        heard: Option<bool>,
    },
    Feedback {
        cards: Vec<Target>,
        index: usize,
        correct: u32,
        points: Vec<f64>,
        tries: Vec<Try>,
        right: bool,
        best: f64,
        answer: Played,
    },
    Saving {
        correct: u32,
        total: u32,
        score: f64,
        attempt: u32,
    },
    Saved {
        correct: u32,
        total: u32,
        score: f64,
        stars: u8,
    },
    Failed {
        correct: u32,
        total: u32,
        score: f64,
        attempt: u32,
    },
    SignedOut {
        correct: u32,
        total: u32,
        score: f64,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event {
    Answer {
        answer: Played,
    },
    Hear,
    /// Interval targets, after a miss: sound both notes.
    HearAnswer,
    Next,
    Answered {
        attempt: u32,
        outcome: CompleteOutcome,
    },
    Retry,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Effect {
    Play {
        midi: i32,
        #[serde(skip_serializing_if = "Option::is_none")]
        from: Option<i32>,
    },
    Complete {
        attempt: u32,
        score: f64,
        stars: u8,
    },
}

/// What a `Play` sounds: the notes with their start (ms), and the hint's whole length.
pub fn hint_schedule(midi: i32, from: Option<i32>) -> (Vec<(i32, f64)>, f64) {
    match from {
        None => (vec![(midi, 0.0)], HEAR_MS),
        Some(from) => (vec![(from, 0.0), (midi, INTERVAL_GAP_MS)], INTERVAL_GAP_MS + HEAR_MS),
    }
}

fn unheard(card: Option<&Target>) -> Option<bool> {
    card.and_then(|c| c.from).map(|_| false)
}

impl State {
    pub fn new(cards: Vec<Target>) -> Self {
        let heard = unheard(cards.first());
        Self::Asking { cards, index: 0, correct: 0, points: Vec::new(), tries: Vec::new(), heard }
    }

    pub fn step(&mut self, event: Event) -> Vec<Effect> {
        match event {
            Event::Answer { answer: note } => {
                let Self::Asking { cards, index, correct, points, tries, heard } = self else { return Vec::new() };
                // Echo matching: nothing counts before the first note was heard.
                if *heard == Some(false) || !note.on || !note.time.is_finite() {
                    return Vec::new();
                }
                let Some(card) = cards.get(*index) else { return Vec::new() };
                if tries.last().is_some_and(|last| (note.time - last.time).abs() < SAME_TICK_MS) {
                    return Vec::new();
                }
                let played = PlayedPitch { midi: f64::from(note.midi), cents: note.cents };
                tries.push(Try {
                    midi: note.midi,
                    cents: note.cents,
                    time: note.time,
                    points: pitch_points(f64::from(card.midi), played),
                });
                let best = tries.iter().fold(0.0_f64, |best, t| best.max(t.points));
                if best < 100.0 && tries.len() < TRIES {
                    return Vec::new();
                }
                let right = best >= 100.0;
                points.push(best);
                let (cards, index, points, tries) =
                    (std::mem::take(cards), *index, std::mem::take(points), std::mem::take(tries));
                let correct = *correct + u32::from(right);
                *self = Self::Feedback { cards, index, correct, points, tries, right, best, answer: note };
            }
            Event::Hear => {
                let asking = matches!(self, Self::Asking { .. });
                let (Self::Asking { cards, index, .. } | Self::Feedback { cards, index, .. }) = self else {
                    return Vec::new();
                };
                let Some(card) = cards.get(*index) else { return Vec::new() };
                let midi = card.from.unwrap_or(card.midi);
                if asking
                    && let Self::Asking { heard, .. } = self
                    && *heard == Some(false)
                {
                    *heard = Some(true);
                }
                return vec![Effect::Play { midi, from: None }];
            }
            Event::HearAnswer => {
                let (card, missed) = match self {
                    Self::Asking { cards, index, tries, .. } => (cards.get(*index), !tries.is_empty()),
                    Self::Feedback { cards, index, right, .. } => (cards.get(*index), !*right),
                    _ => return Vec::new(),
                };
                if let Some(Target { midi, from: Some(from), .. }) = card
                    && missed
                {
                    return vec![Effect::Play { midi: *midi, from: Some(*from) }];
                }
            }
            Event::Next => {
                let Self::Feedback { cards, index, correct, points, .. } = self else { return Vec::new() };
                let (index, correct) = (*index, *correct);
                if index + 1 < cards.len() {
                    let heard = unheard(cards.get(index + 1));
                    let (cards, points) = (std::mem::take(cards), std::mem::take(points));
                    *self = Self::Asking { cards, index: index + 1, correct, points, tries: Vec::new(), heard };
                } else {
                    let score = score_from_points(points);
                    let total = cards.len() as u32;
                    *self = Self::Saving { correct, total, score, attempt: 1 };
                    return vec![Effect::Complete { attempt: 1, score, stars: stars_for(score) }];
                }
            }
            Event::Answered { attempt, outcome } => {
                let Self::Saving { correct, total, score, attempt: mine } = *self else { return Vec::new() };
                if mine != attempt {
                    return Vec::new();
                }
                *self = match outcome {
                    CompleteOutcome::Saved => Self::Saved { correct, total, score, stars: stars_for(score) },
                    CompleteOutcome::Unauthorized => Self::SignedOut { correct, total, score },
                    CompleteOutcome::Failed | CompleteOutcome::Invalid => {
                        Self::Failed { correct, total, score, attempt }
                    }
                };
            }
            Event::Retry => {
                let Self::Failed { correct, total, score, attempt } = *self else { return Vec::new() };
                let attempt = attempt + 1;
                *self = Self::Saving { correct, total, score, attempt };
                return vec![Effect::Complete { attempt, score, stars: stars_for(score) }];
            }
        }
        Vec::new()
    }
}

/// The sounding pitches a lesson asks for.
pub fn pool(lesson_id: &str, range: Option<VoiceRange>) -> Vec<i32> {
    if lesson_id == "voice-match-five" || lesson_id == "voice-match-range" {
        let mut naturals = range_naturals(range.unwrap_or(VoiceRange::Alto));
        if lesson_id == "voice-match-five" {
            naturals.truncate(5);
        }
        return naturals;
    }
    if lesson_id == "match-white-keys" { vec![60, 62, 64, 65, 67, 69, 71, 72] } else { vec![60, 62, 64, 65, 67] }
}

/// Interval singing: a natural first note of the range and a natural one of the pool's intervals above it.
pub fn sing_targets(pool: &[&str], range: VoiceRange, count: usize, rand: &mut dyn FnMut() -> f64) -> Vec<Target> {
    let high = voice_range(range).high;
    let naturals = range_naturals(range);
    let mut pairs = Vec::new();
    for &from in &naturals {
        for &name in pool {
            let Some(interval) = IntervalName::parse(name) else { continue };
            for &size in interval.semitones() {
                let midi = from + size;
                if midi <= high && naturals.contains(&midi) {
                    pairs.push(Target { midi, from: Some(from), interval: Some(name.to_owned()) });
                }
            }
        }
    }
    if pairs.is_empty() {
        return Vec::new();
    }
    let places: Vec<i32> = (0..pairs.len() as i32).collect();
    deal_rounds(&places, count, rand).into_iter().map(|i| pairs[i as usize].clone()).collect()
}
