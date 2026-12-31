//! `machines/session.ts`: a session of ten questions (ask, show whether it was right, move on, save), shared by most
//! lessons. `heard` is what the ear and metre lessons add: a question that is a sound is answered only once it has
//! played.

use serde::{Deserialize, Serialize};

use crate::engine::scoring::stars::{score_from, stars_for};

use super::CompleteOutcome;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum State<C, A> {
    Asking {
        cards: Vec<C>,
        index: usize,
        correct: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        misses: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        heard: Option<bool>,
    },
    Feedback {
        cards: Vec<C>,
        index: usize,
        correct: u32,
        right: bool,
        answer: A,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        misses: Option<u32>,
    },
    Saving {
        correct: u32,
        total: u32,
        attempt: u32,
    },
    Saved {
        correct: u32,
        total: u32,
        stars: u8,
    },
    Failed {
        correct: u32,
        total: u32,
        attempt: u32,
    },
    SignedOut {
        correct: u32,
        total: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Event<A> {
    Answer { answer: A },
    Next,
    Answered { attempt: u32, outcome: CompleteOutcome },
    Retry,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Effect {
    /// Save the completion; answer with `Answered` carrying `attempt`.
    Complete { attempt: u32, score: f64, stars: u8 },
}

/// The effect a finished session has.
pub fn complete(correct: u32, total: u32, attempt: u32) -> Effect {
    let score = score_from(f64::from(correct), f64::from(total));
    Effect::Complete { attempt, score, stars: stars_for(score) }
}

impl<C: Clone, A> State<C, A> {
    pub fn new(cards: Vec<C>) -> Self {
        Self::Asking { cards, index: 0, correct: 0, misses: None, heard: None }
    }

    /// The same state over other cards and answers: how a test compares it.
    pub fn map<D, B>(&self, card: impl Fn(&C) -> D, said: impl Fn(&A) -> B) -> State<D, B> {
        let cards = |c: &[C]| c.iter().map(&card).collect();
        match self {
            Self::Asking { cards: c, index, correct, misses, heard } => {
                State::Asking { cards: cards(c), index: *index, correct: *correct, misses: *misses, heard: *heard }
            }
            Self::Feedback { cards: c, index, correct, right, answer, misses } => State::Feedback {
                cards: cards(c),
                index: *index,
                correct: *correct,
                right: *right,
                answer: said(answer),
                misses: *misses,
            },
            &Self::Saving { correct, total, attempt } => State::Saving { correct, total, attempt },
            &Self::Saved { correct, total, stars } => State::Saved { correct, total, stars },
            &Self::Failed { correct, total, attempt } => State::Failed { correct, total, attempt },
            &Self::SignedOut { correct, total } => State::SignedOut { correct, total },
        }
    }

    /// The question being asked or answered.
    pub fn card(&self) -> Option<&C> {
        match self {
            Self::Asking { cards, index, .. } | Self::Feedback { cards, index, .. } => cards.get(*index),
            _ => None,
        }
    }

    /// `sessionStep(isRight, { learning })`. An event that does not apply changes nothing.
    pub fn step(&mut self, event: Event<A>, learning: bool, is_right: impl Fn(&C, &A) -> bool) -> Vec<Effect> {
        let mut effects = Vec::new();
        match event {
            Event::Answer { answer } => {
                let Self::Asking { cards, index, correct, misses, .. } = self else { return effects };
                let Some(card) = cards.get(*index) else { return effects };
                let right = is_right(card, &answer);
                let before = misses.unwrap_or(0);
                let (cards, index) = (std::mem::take(cards), *index);
                // Only a right first answer scores.
                let correct = *correct + u32::from(right && before == 0);
                let misses = learning.then(|| before + u32::from(!right));
                *self = Self::Feedback { cards, index, correct, right, answer, misses };
            }
            Event::Next => {
                let Self::Feedback { cards, index, correct, right, misses, .. } = self else { return effects };
                let (index, correct, right, misses) = (*index, *correct, *right, *misses);
                let total = cards.len() as u32;
                if learning && !right {
                    let cards = std::mem::take(cards);
                    *self = Self::Asking { cards, index, correct, misses: Some(misses.unwrap_or(1)), heard: None };
                } else if index + 1 < cards.len() {
                    let cards = std::mem::take(cards);
                    *self = Self::Asking { cards, index: index + 1, correct, misses: None, heard: None };
                } else {
                    *self = Self::Saving { correct, total, attempt: 1 };
                    effects.push(complete(correct, total, 1));
                }
            }
            Event::Answered { attempt, outcome } => {
                let Self::Saving { correct, total, attempt: mine } = *self else { return effects };
                if mine != attempt {
                    return effects;
                }
                *self = match outcome {
                    CompleteOutcome::Saved => {
                        let stars = stars_for(score_from(f64::from(correct), f64::from(total)));
                        Self::Saved { correct, total, stars }
                    }
                    CompleteOutcome::Unauthorized => Self::SignedOut { correct, total },
                    CompleteOutcome::Failed | CompleteOutcome::Invalid => {
                        Self::Failed { correct, total, attempt: mine }
                    }
                };
            }
            Event::Retry => {
                let Self::Failed { correct, total, attempt } = *self else { return effects };
                *self = Self::Saving { correct, total, attempt: attempt + 1 };
                effects.push(complete(correct, total, attempt + 1));
            }
        }
        effects
    }

    /// A question that must be heard first (`ear.ts`, the metre lesson in `rhythm.ts`): it takes no answer until
    /// `played`, a question reached by Next starts unheard, and one asked again was already heard.
    pub fn step_heard(&mut self, event: Event<A>, learning: bool, is_right: impl Fn(&C, &A) -> bool) -> Vec<Effect> {
        if matches!(event, Event::Answer { .. }) && matches!(self, Self::Asking { heard, .. } if *heard != Some(true)) {
            return Vec::new();
        }
        let was = match self {
            Self::Feedback { index, .. } => Some(*index),
            _ => None,
        };
        let next = matches!(event, Event::Next);
        let effects = self.step(event, learning, is_right);
        if let Self::Asking { index, heard, .. } = self
            && next
            && was.is_some()
        {
            *heard = Some(was == Some(*index));
        }
        effects
    }

    /// The sound of question `index` has played.
    pub fn played(&mut self, played: usize) {
        if let Self::Asking { index, heard, .. } = self
            && *index == played
        {
            *heard = Some(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_miss_in_learning_mode_comes_back_and_does_not_score() {
        let mut s = State::new(vec![1, 2]);
        let right = |card: &i32, answer: &i32| card == answer;
        s.step(Event::Answer { answer: 9 }, true, right);
        s.step(Event::Next, true, right);
        s.step(Event::Answer { answer: 1 }, true, right);
        assert!(matches!(s, State::Feedback { correct: 0, right: true, .. }));
    }
}
