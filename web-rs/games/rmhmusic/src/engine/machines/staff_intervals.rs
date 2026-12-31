//! `machines/staff-intervals.ts`: ten questions, each two written notes the learner names.

use crate::engine::theory::staff_intervals::{IntervalAnswer, IntervalQuestion};

use super::session;

pub const QUESTION_COUNT: usize = 10;

pub type State = session::State<IntervalQuestion, IntervalAnswer>;
pub type Event = session::Event<IntervalAnswer>;

pub fn is_right(q: &IntervalQuestion, a: &IntervalAnswer) -> bool {
    q.answer == a.name
}

pub fn step(s: &mut State, event: Event, learning: bool) -> Vec<session::Effect> {
    s.step(event, learning, is_right)
}
