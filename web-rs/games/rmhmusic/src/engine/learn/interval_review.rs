//! `learn/interval-review.ts`: interval reading's side of spaced repetition.

use crate::engine::content::decks::shuffle;
use crate::engine::content::practice::{CardRow, state_from_row};
use crate::engine::learn::schemas::{MAX_REVIEWS_PER_BATCH, ReviewInput};
use crate::engine::srs::grade::{Attempt, Grade, INTERVAL_TIMES, grade_attempt};
use crate::engine::srs::items::interval_item_id;
use crate::engine::srs::schedule::{is_due, recall_chance};
use crate::engine::theory::clef::Clef;
use crate::engine::theory::staff_intervals::{
    IntervalDirection, IntervalQuestion, Spelling, StaffIntervalLesson, StaffIntervalName, spellings,
};

pub fn interval_item_of(q: &IntervalQuestion) -> String {
    interval_item_id(q.direction, q.answer)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IntervalAnswered {
    pub card: IntervalQuestion,
    /// Right on the first answer.
    pub right: bool,
    pub ms: Option<f64>,
}

fn worse(a: Grade) -> u8 {
    match a {
        Grade::Again => 0,
        Grade::Hard => 1,
        Grade::Good => 2,
        Grade::Easy => 3,
    }
}

/// One review per item, graded from the first answer; of two, the worse.
pub fn interval_reviews(answered: &[IntervalAnswered]) -> Vec<ReviewInput> {
    let mut by_item: Vec<ReviewInput> = Vec::new();
    for a in answered {
        let id = interval_item_of(&a.card);
        let grade = grade_attempt(Attempt { right: a.right, ms: a.ms }, INTERVAL_TIMES);
        match by_item.iter_mut().find(|r| r.card_id == id) {
            Some(had) if worse(grade) < worse(had.grade) => had.grade = grade,
            Some(_) => {}
            None => by_item.push(ReviewInput { card_id: id, grade }),
        }
    }
    by_item.truncate(MAX_REVIEWS_PER_BATCH);
    by_item
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: StaffIntervalName,
    pub direction: IntervalDirection,
    pub id: String,
}

fn items_of(lesson: &StaffIntervalLesson) -> Vec<Item> {
    lesson
        .pool
        .iter()
        .flat_map(|&name| {
            lesson.directions.iter().map(move |&direction| Item {
                name,
                direction,
                id: interval_item_id(direction, name),
            })
        })
        .collect()
}

fn index(n: usize, rand: &mut dyn FnMut() -> f64) -> usize {
    ((rand().clamp(0.0, 0.999_999) * n as f64).floor() as usize).min(n - 1)
}

/// One question for an item, other than `avoid` when there is another way to write it.
pub fn make_interval_question(
    lesson: &StaffIntervalLesson,
    name: StaffIntervalName,
    direction: IntervalDirection,
    rand: &mut dyn FnMut() -> f64,
    avoid: Option<&IntervalQuestion>,
) -> Option<IntervalQuestion> {
    let all: Vec<(Clef, Spelling)> = lesson
        .clefs
        .iter()
        .flat_map(|&clef| spellings(clef, name, direction, lesson.accidentals).into_iter().map(move |s| (clef, s)))
        .collect();
    if all.is_empty() {
        return None;
    }
    let same = |(clef, s): &(Clef, Spelling)| {
        avoid.is_some_and(|a| {
            *clef == a.clef
                && s.first.written == a.first.written
                && s.second.written == a.second.written
                && s.second.accidental == a.second.accidental
        })
    };
    let fresh: Vec<&(Clef, Spelling)> = all.iter().filter(|c| !same(c)).collect();
    let (clef, spelling) =
        if fresh.is_empty() { all[index(all.len(), rand)] } else { *fresh[index(fresh.len(), rand)] };
    Some(IntervalQuestion { clef, first: spelling.first, second: spelling.second, direction, answer: name })
}

/// `items` in a random order with no item next to itself, when that can be done.
pub fn arrange<T: Clone>(items: &[T], id: impl Fn(&T) -> &str, rand: &mut dyn FnMut() -> f64) -> Vec<T> {
    let mut left: Vec<(&T, usize)> = Vec::new();
    for item in items {
        match left.iter_mut().find(|(had, _)| id(had) == id(item)) {
            Some(e) => e.1 += 1,
            None => left.push((item, 1)),
        }
    }
    let mut out: Vec<T> = Vec::new();
    let mut prev: Option<String> = None;
    for total in (1..=items.len()).rev() {
        let live: Vec<usize> = (0..left.len()).filter(|&i| left[i].1 > 0).collect();
        let is_prev = |i: usize| prev.as_deref() == Some(id(left[i].0));
        let rest = total - 1;
        let valid: Vec<usize> = live
            .iter()
            .copied()
            .filter(|&c| {
                !is_prev(c)
                    && live.iter().all(|&e| {
                        let n = if e == c { left[e].1 - 1 } else { left[e].1 };
                        n <= rest.div_ceil(2) && (e != c || n <= rest / 2)
                    })
            })
            .collect();
        let others: Vec<usize> = live.iter().copied().filter(|&e| !is_prev(e)).collect();
        let pool = if !valid.is_empty() {
            valid
        } else if !others.is_empty() {
            others
        } else {
            live
        };
        let chosen = pool[index(pool.len(), rand)];
        left[chosen].1 -= 1;
        out.push(left[chosen].0.clone());
        prev = Some(id(left[chosen].0).to_string());
    }
    out
}

/// `count` questions for a lesson, the learner's due and weak items first.
pub fn build_interval_session(
    lesson: &StaffIntervalLesson,
    rows: &[CardRow],
    now: f64,
    count: usize,
    rand: &mut dyn FnMut() -> f64,
) -> Vec<IntervalQuestion> {
    if count < 1 {
        return Vec::new();
    }
    let items = items_of(lesson);
    if items.is_empty() {
        return Vec::new();
    }
    // (item, tier, due, recall)
    let mut order = items;
    shuffle(&mut order, rand);
    let mut ranked: Vec<(Item, u8, f64, f64)> = order
        .into_iter()
        .map(|item| {
            let row = rows.iter().rev().find(|r| r.card_id == item.id).filter(|r| r.reps != 0.0 && now.is_finite());
            match row {
                None => (item, 1, f64::INFINITY, 1.0),
                Some(row) => {
                    let state = state_from_row(row);
                    if is_due(&state, now) {
                        (item, 0, state.due, 0.0)
                    } else {
                        (item, 2, f64::INFINITY, recall_chance(&state, now).unwrap_or(1.0))
                    }
                }
            }
        })
        .collect();
    ranked.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| if a.1 == 0 { a.2.total_cmp(&b.2) } else { a.3.total_cmp(&b.3) }));
    let dealt: Vec<Item> = (0..count).map(|i| ranked[i % ranked.len()].0.clone()).collect();
    let picks = arrange(&dealt, |i| &i.id, rand);
    let mut out: Vec<IntervalQuestion> = Vec::new();
    for item in picks {
        let q = make_interval_question(lesson, item.name, item.direction, rand, out.last());
        out.extend(q);
    }
    out
}
