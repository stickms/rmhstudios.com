//! `sprint/reviews.ts`: what a run teaches the scheduler.

use super::generate::{Prompt, note_midi};
use super::levels::Kind;
use super::scoring::PromptResult;
use crate::engine::learn::schemas::{MAX_REVIEWS_PER_BATCH, ReviewInput};
use crate::engine::srs::grade::{Attempt, SPRINT_TIMES, grade_attempt};
use crate::engine::srs::items::{sprint_chord_item_id, sprint_note_item_id};
use crate::engine::srs::schedule::Grade;
use crate::engine::theory::chords::chord_quality;

/// The FSRS item a prompt is, or `None` when it is none (a bar, or a chord that is not a triad).
pub fn item_id(p: &Prompt) -> Option<String> {
    let first = p.notes.first()?;
    match p.kind {
        Kind::Note | Kind::Accidental => {
            (p.notes.len() == 1).then(|| sprint_note_item_id(p.clef, first.written, first.accidental))
        }
        Kind::Chord => {
            let midis: Vec<i32> = p.notes.iter().map(|&n| note_midi(n)).collect();
            let quality = chord_quality(&midis)?;
            let low = p.notes.iter().map(|n| n.written).min()?;
            Some(sprint_chord_item_id(p.clef, low, quality))
        }
        Kind::Bar => None,
    }
}

fn worse(g: Grade) -> u8 {
    match g {
        Grade::Again => 0,
        Grade::Hard => 1,
        Grade::Good => 2,
        Grade::Easy => 3,
    }
}

/// The reviews of a finished run: `results[i]` answers `prompts[i]`.
pub fn reviews_of_run(prompts: &[Prompt], results: &[PromptResult]) -> Vec<ReviewInput> {
    let mut by_item: Vec<ReviewInput> = Vec::new();
    for (p, r) in prompts.iter().zip(results) {
        if r.skipped {
            continue;
        }
        let Some(card_id) = item_id(p) else { continue };
        let grade = grade_attempt(Attempt { right: r.correct, ms: r.ms }, SPRINT_TIMES);
        match by_item.iter_mut().find(|had| had.card_id == card_id) {
            Some(had) if worse(grade) < worse(had.grade) => had.grade = grade,
            Some(_) => {}
            None => by_item.push(ReviewInput { card_id, grade }),
        }
    }
    by_item.truncate(MAX_REVIEWS_PER_BATCH);
    by_item
}
