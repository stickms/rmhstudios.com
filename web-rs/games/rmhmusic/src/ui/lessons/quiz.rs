//! `QuestionSession.tsx` and the lessons that are ten questions and buttons: key signatures, intervals, chords on the
//! staff, note values and 4/4 or 3/4.

use kit::{Html, Key, html};

use super::parts::{self, Sheet};
use super::{Activity, Ctx, Msg, ViewCtx, ended};
use crate::device::{Event, NoteEvent};
use crate::engine::learn::practice_mode::PracticeMode;
use crate::engine::machines::CompleteOutcome;
use crate::engine::machines::session::{self, State};
use crate::ui::learner::Input;
use crate::ui::shell::t;

/// What a lesson of this kind asks, and how it looks.
pub trait Questions: Sized + 'static {
    type Card: Clone + 'static;
    type Answer: Clone + 'static;
    /// The wrapper of the whole lesson.
    const FRAME: &'static str;
    /// The box the answers are in.
    const BOX: &'static str;
    /// Learning or Test mode is chosen above the sheet.
    const MODE: bool;

    fn step(
        &mut self,
        state: &mut State<Self::Card, Self::Answer>,
        event: session::Event<Self::Answer>,
        learning: bool,
    ) -> Vec<session::Effect>;
    /// A press that is not Next or Retry: the answer it gives, if any.
    fn press(&mut self, msg: Msg, state: &State<Self::Card, Self::Answer>, c: &mut Ctx) -> Option<Self::Answer>;
    /// A new question (or the same one again) is on screen.
    fn asked(&mut self, _state: &mut State<Self::Card, Self::Answer>, _c: &mut Ctx) {}
    /// A note from what the learner plays on. A lesson that answers with notes gathers them here and answers from
    /// `press`.
    fn note(
        &mut self,
        _note: NoteEvent,
        _state: &State<Self::Card, Self::Answer>,
        _c: &mut Ctx,
    ) -> Option<Self::Answer> {
        None
    }
    fn key(&self, _key: &Key) -> Option<Msg> {
        None
    }
    fn device(&mut self, _event: &Event, _state: &mut State<Self::Card, Self::Answer>, _c: &mut Ctx) {}
    /// Cards of the finished session, once its save went through.
    fn saved(&mut self, _answered: &[Answered<Self::Card>], _c: &mut Ctx) {}
    fn words(&self, q: &Shown<Self>, c: &ViewCtx) -> Words;
    /// The question on the sheet.
    fn question(&self, q: &Shown<Self>, c: &ViewCtx) -> Html;
    fn answers(&self, q: &Shown<Self>, c: &ViewCtx) -> Html;
}

/// One question's result.
pub struct Answered<C> {
    pub card: C,
    /// Right on the first answer.
    pub right: bool,
    pub ms: Option<f64>,
}

/// The session as a view reads it.
pub struct Shown<'a, Q: Questions> {
    pub state: &'a State<Q::Card, Q::Answer>,
    /// The question on screen, or once the session is over the last one answered.
    pub card: Option<&'a Q::Card>,
    /// Whether that last question was right.
    pub last_right: bool,
    pub total: usize,
    pub announce: bool,
}

impl<Q: Questions> Shown<'_, Q> {
    pub fn asking(&self) -> bool {
        matches!(self.state, State::Asking { .. })
    }

    pub fn in_session(&self) -> bool {
        matches!(self.state, State::Asking { .. } | State::Feedback { .. })
    }

    /// The answer just given, when it was wrong.
    pub fn wrong(&self) -> Option<&Q::Answer> {
        match self.state {
            State::Feedback { right: false, answer, .. } => Some(answer),
            _ => None,
        }
    }

    pub fn given(&self) -> Option<&Q::Answer> {
        match self.state {
            State::Feedback { answer, .. } => Some(answer),
            _ => None,
        }
    }

    pub fn correct(&self) -> u32 {
        correct_of(self.state)
    }
}

fn correct_of<C, A>(state: &State<C, A>) -> u32 {
    match *state {
        State::Asking { correct, .. }
        | State::Feedback { correct, .. }
        | State::Saving { correct, .. }
        | State::Saved { correct, .. }
        | State::Failed { correct, .. }
        | State::SignedOut { correct, .. } => correct,
    }
}

/// The sentences of the sheet.
pub struct Words {
    /// The title while in session ("Question 2 of 10").
    pub count: String,
    /// The line beside Next.
    pub line: Vec<String>,
    /// What the live region says.
    pub said: Vec<String>,
}

pub struct Quiz<Q: Questions> {
    pub state: State<Q::Card, Q::Answer>,
    q: Q,
    total: usize,
    answered: Vec<Answered<Q::Card>>,
    return_to: String,
    announce: bool,
    shown_at: f64,
    first_ms: Option<f64>,
}

impl<Q: Questions> Quiz<Q> {
    pub fn new(q: Q, state: State<Q::Card, Q::Answer>, return_to: String) -> Self {
        let total = match &state {
            State::Asking { cards, .. } => cards.len(),
            _ => 0,
        };
        Self { state, q, total, answered: Vec::new(), return_to, announce: false, shown_at: 0.0, first_ms: None }
    }

    fn step(&mut self, event: session::Event<Q::Answer>, c: &mut Ctx) {
        let learning = c.mode() == PracticeMode::Learning;
        for effect in self.q.step(&mut self.state, event, learning) {
            c.complete(effect);
        }
    }

    fn answer(&mut self, answer: Q::Answer, c: &mut Ctx) {
        if c.paused || !matches!(self.state, State::Asking { .. }) {
            return;
        }
        let first = matches!(&self.state, State::Asking { misses, .. } if misses.unwrap_or(0) == 0);
        let took = (c.cx.now - self.shown_at + 0.5).floor().max(0.0);
        self.step(session::Event::Answer { answer }, c);
        // Only an answer the question took counts: one before its sound was heard does not.
        if first && self.first_ms.is_none() && matches!(self.state, State::Feedback { .. }) {
            self.first_ms = Some(took);
        }
        if matches!(self.state, State::Feedback { .. }) {
            c.focus("[data-next]");
        }
    }

    fn next(&mut self, c: &mut Ctx) {
        let State::Feedback { cards, index, right, misses, .. } = &self.state else { return };
        let (card, index) = (cards[*index].clone(), *index);
        let right = *right && misses.unwrap_or(0) == 0;
        self.answered.truncate(index);
        self.answered.push(Answered { card, right, ms: self.first_ms });
        self.announce = true;
        self.step(session::Event::Next, c);
        if let State::Asking { misses, .. } = &self.state {
            if misses.unwrap_or(0) == 0 {
                self.shown_at = c.cx.now;
                self.first_ms = None;
            }
            c.focus("[data-answers] button");
            self.q.asked(&mut self.state, c);
        }
    }
}

impl<Q: Questions> Activity for Quiz<Q> {
    fn start(&mut self, c: &mut Ctx) {
        self.shown_at = c.cx.now;
        self.q.asked(&mut self.state, c);
    }

    fn update(&mut self, msg: Msg, c: &mut Ctx) {
        match msg {
            Msg::Next => self.next(c),
            Msg::Retry => {
                self.announce = true;
                self.step(session::Event::Retry, c);
            }
            msg => {
                if let Some(answer) = self.q.press(msg, &self.state, c) {
                    self.answer(answer, c);
                }
            }
        }
    }

    fn note(&mut self, note: NoteEvent, c: &mut Ctx) {
        if let Some(answer) = self.q.note(note, &self.state, c) {
            self.answer(answer, c);
        }
    }

    fn key(&self, key: &Key, _: Input, _: bool) -> Option<Msg> {
        self.q.key(key)
    }

    fn device(&mut self, event: &Event, c: &mut Ctx) {
        let unheard = matches!(self.state, State::Asking { heard: Some(false), .. });
        self.q.device(event, &mut self.state, c);
        // A question that is a sound is timed from when it was heard.
        if unheard && matches!(self.state, State::Asking { heard: Some(true), .. }) {
            self.shown_at = c.cx.now;
        }
    }

    fn answered(&mut self, attempt: u32, outcome: CompleteOutcome, c: &mut Ctx) {
        self.step(session::Event::Answered { attempt, outcome }, c);
        if outcome == CompleteOutcome::Saved {
            self.q.saved(&self.answered, c);
        }
    }

    fn view(&self, c: &ViewCtx) -> Html {
        let t = t();
        let shown: Shown<Q> = Shown {
            state: &self.state,
            card: self.state.card().or_else(|| self.answered.last().map(|a| &a.card)),
            last_right: self.answered.last().is_some_and(|a| a.right),
            total: self.total,
            announce: self.announce,
        };
        let words = self.q.words(&shown, c);
        let title = match &self.state {
            State::Asking { .. } | State::Feedback { .. } => words.count.clone(),
            State::Saved { .. } | State::Saving { .. } => t.s("lesson-complete", "Lesson complete").to_owned(),
            _ => t.s("lesson-not-saved", "Not saved yet").to_owned(),
        };
        let (line_key, title_key) = match &self.state {
            State::Asking { index, .. } => ("hint".to_owned(), format!("card-{index}")),
            State::Feedback { index, misses, .. } => {
                (format!("fb-{index}-{}", misses.unwrap_or(0)), format!("card-{index}"))
            }
            _ => ("score".to_owned(), "over".to_owned()),
        };
        let mode_toggle = Q::MODE.then(|| parts::mode_toggle(c.mode));
        let kind = match self.state {
            State::Saving { .. } => Some(parts::Ended::Saving),
            State::Saved { .. } => Some(parts::Ended::Saved),
            State::Failed { .. } => Some(parts::Ended::Failed),
            State::SignedOut { .. } => Some(parts::Ended::SignedOut),
            _ => None,
        };
        let retry = shown.wrong().is_some() && c.mode == PracticeMode::Learning && Q::MODE;
        html! {
            div class=(Q::FRAME) data-key="quiz" {
                @if let Some(toggle) = mode_toggle { (toggle) }
                (parts::sheet(Sheet {
                    title: &title,
                    title_key,
                    question: self.q.question(&shown, c),
                    line: &words.line,
                    line_key,
                    said: &words.said,
                    feedback: matches!(self.state, State::Feedback { .. }),
                    retry,
                }))
                div class=(Q::BOX) data-answers="" {
                    @if let Some(kind) = kind {
                        @let saved = match self.state { State::Saved { stars, .. } => Some(stars), _ => None };
                        (parts::result(kind, Some(ended::stars(saved, correct_of(&self.state), self.total as u32)), &self.return_to, "flex-1"))
                    } @else {
                        (self.q.answers(&shown, c))
                    }
                }
            }
        }
    }
}
