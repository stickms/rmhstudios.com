//! `IntervalReadLesson.tsx` and `interval-text.ts`: name the interval two written notes make.

use kit::{Html, html};

use super::card::STAFF_BOX;
use super::parts::msg;
use super::quiz::{Answered, Questions, Shown, Words};
use super::{CARDS_URL, Ctx, Msg, ViewCtx};
use crate::engine::learn::interval_review::{IntervalAnswered, interval_reviews};
use crate::engine::learn::schemas::ReviewInput;
use crate::engine::learn::staff_card_layout::{BAR_X, CARD_NOTE_X};
use crate::engine::machines::session::{self, State};
use crate::engine::machines::staff_intervals;
use crate::engine::sprint::generate::Note;
use crate::engine::theory::staff_intervals::{
    IntervalAnswer, IntervalQuestion, MissUnit, StaffIntervalName, Tier, describe_interval_miss, implied_second,
};
use crate::ui::shell::t;
use crate::ui::sprint::sheet::{self, CardState, Sheet, sheet_note_name};

pub struct Intervals {
    pub tier: Tier,
    pub pool: Vec<StaffIntervalName>,
}

/// An interval's name as the buttons and the sentences say it.
fn label(name: StaffIntervalName) -> &'static str {
    let t = t();
    match name.word() {
        "second" => t.s("interval-name-second", "Second"),
        "third" => t.s("interval-name-third", "Third"),
        "fourth" => t.s("interval-name-fourth", "Fourth"),
        "fifth" => t.s("interval-name-fifth", "Fifth"),
        "sixth" => t.s("interval-name-sixth", "Sixth"),
        "seventh" => t.s("interval-name-seventh", "Seventh"),
        "octave" => t.s("interval-name-octave", "Octave"),
        "minor-second" => t.s("interval-name-minor-second", "Minor second"),
        "major-second" => t.s("interval-name-major-second", "Major second"),
        "minor-third" => t.s("interval-name-minor-third", "Minor third"),
        "major-third" => t.s("interval-name-major-third", "Major third"),
        "perfect-fourth" => t.s("interval-name-perfect-fourth", "Perfect fourth"),
        "tritone" => t.s("interval-name-tritone", "Tritone"),
        "perfect-fifth" => t.s("interval-name-perfect-fifth", "Perfect fifth"),
        "minor-sixth" => t.s("interval-name-minor-sixth", "Minor sixth"),
        "major-sixth" => t.s("interval-name-major-sixth", "Major sixth"),
        "minor-seventh" => t.s("interval-name-minor-seventh", "Minor seventh"),
        "major-seventh" => t.s("interval-name-major-seventh", "Major seventh"),
        _ => t.s("interval-name-perfect-octave", "Perfect octave"),
    }
}

/// What a wrong answer says.
fn miss_sentences(q: &IntervalQuestion, said: StaffIntervalName) -> Vec<String> {
    let t = t();
    let (said_name, right) = (label(said), label(q.answer));
    let lead = t
        .with("interval-read-said", "You said {{said}}; it is {{right}}.", &[("said", &said_name), ("right", &right)])
        .into_owned();
    let Some(miss) = describe_interval_miss(q.answer, said) else { return vec![lead] };
    let single = miss.n == 1;
    let n = i64::from(miss.n);
    let counted = |key: &str, one: &'static str, other: &'static str| {
        t.count(key, one, other, n).replace("{{n}}", &n.to_string())
    };
    let how = match (miss.unit, miss.wider, single) {
        (MissUnit::Steps, true, true) => {
            t.s("interval-read-wide-step-single", "Your answer is one step too wide.").to_owned()
        }
        (MissUnit::Steps, true, false) => counted(
            "interval-read-wide-steps",
            "Your answer is {{n}} step too wide.",
            "Your answer is {{n}} steps too wide.",
        ),
        (MissUnit::Steps, false, true) => {
            t.s("interval-read-narrow-step-single", "Your answer is one step too narrow.").to_owned()
        }
        (MissUnit::Steps, false, false) => counted(
            "interval-read-narrow-steps",
            "Your answer is {{n}} step too narrow.",
            "Your answer is {{n}} steps too narrow.",
        ),
        (MissUnit::Semitones, true, true) => {
            t.s("interval-read-wide-semitone-single", "Your answer is one semitone too wide.").to_owned()
        }
        (MissUnit::Semitones, true, false) => counted(
            "interval-read-wide-semitones",
            "Your answer is {{n}} semitone too wide.",
            "Your answer is {{n}} semitones too wide.",
        ),
        (MissUnit::Semitones, false, true) => {
            t.s("interval-read-narrow-semitone-single", "Your answer is one semitone too narrow.").to_owned()
        }
        (MissUnit::Semitones, false, false) => counted(
            "interval-read-narrow-semitones",
            "Your answer is {{n}} semitone too narrow.",
            "Your answer is {{n}} semitones too narrow.",
        ),
    };
    vec![lead, how]
}

fn card_label(q: &IntervalQuestion, answered: bool) -> String {
    let t = t();
    let treble = q.clef == crate::engine::theory::clef::Clef::Treble;
    if !answered {
        return if treble {
            t.s("interval-read-card-ask-treble", "Two notes, one after the other, on the treble staff")
        } else {
            t.s("interval-read-card-ask-bass", "Two notes, one after the other, on the bass staff")
        }
        .to_owned();
    }
    let note = |n: crate::engine::theory::staff_intervals::IntervalNote| {
        sheet_note_name(&Note { written: n.written, accidental: n.accidental })
    };
    let (first, second) = (note(q.first), note(q.second));
    let vars: [(&str, &dyn std::fmt::Display); 2] = [("first", &first), ("second", &second)];
    if treble {
        t.with("interval-read-card-named-treble", "{{first}} then {{second}} on the treble staff", &vars)
    } else {
        t.with("interval-read-card-named-bass", "{{first}} then {{second}} on the bass staff", &vars)
    }
    .into_owned()
}

impl Questions for Intervals {
    type Card = IntervalQuestion;
    type Answer = IntervalAnswer;
    const FRAME: &'static str = "rmm-interval space-y-4";
    const BOX: &'static str = "rmm-interval__answers";
    const MODE: bool = true;

    fn step(
        &mut self,
        s: &mut State<IntervalQuestion, IntervalAnswer>,
        e: session::Event<IntervalAnswer>,
        learning: bool,
    ) -> Vec<session::Effect> {
        staff_intervals::step(s, e, learning)
    }

    fn press(&mut self, m: Msg, _: &State<IntervalQuestion, IntervalAnswer>, _: &mut Ctx) -> Option<IntervalAnswer> {
        let Msg::Choice(i) = m else { return None };
        self.pool.get(usize::from(i)).map(|&name| IntervalAnswer { name })
    }

    /// The reviews follow the lesson's own save and never change its outcome.
    fn saved(&mut self, answered: &[Answered<IntervalQuestion>], c: &mut Ctx) {
        #[derive(serde::Serialize)]
        struct Batch {
            reviews: Vec<ReviewInput>,
        }
        let answered: Vec<IntervalAnswered> =
            answered.iter().map(|a| IntervalAnswered { card: a.card, right: a.right, ms: a.ms }).collect();
        let reviews = interval_reviews(&answered);
        if !reviews.is_empty() {
            c.cx.tell("POST", CARDS_URL, Some(&Batch { reviews }));
        }
    }

    fn words(&self, q: &Shown<Self>, _: &ViewCtx) -> Words {
        let t = t();
        let index = match q.state {
            State::Asking { index, .. } | State::Feedback { index, .. } => *index,
            _ => 0,
        };
        let count = t
            .with("interval-read-count", "Interval {{n}} of {{total}}", &[("n", &(index + 1)), ("total", &q.total)])
            .into_owned();
        let line = if q.asking() {
            vec![
                if self.tier == Tier::Size {
                    t.s(
                        "interval-read-hint-size",
                        "Count the lines and spaces from the first note to the second, counting both.",
                    )
                } else {
                    t.s("interval-read-hint-quality", "Name the size, then say whether it is minor, major or perfect.")
                }
                .to_owned(),
            ]
        } else if q.in_session() {
            match (q.wrong(), q.card) {
                (Some(a), Some(card)) => miss_sentences(card, a.name),
                _ => vec![String::new()],
            }
        } else {
            vec![
                t.count(
                    "interval-read-score",
                    "You named {{correct}} of {{total}} interval.",
                    "You named {{correct}} of {{total}} intervals.",
                    q.total as i64,
                )
                .replace("{{correct}}", &q.correct().to_string())
                .replace("{{total}}", &q.total.to_string()),
            ]
        };
        let said = if q.asking() {
            q.announce.then(|| count.clone()).into_iter().collect()
        } else if q.given().is_some() && q.wrong().is_none() {
            let name = q.card.map_or("", |c| label(c.answer));
            vec![t.with("interval-read-right-sr", "Right: {{name}}.", &[("name", &name)]).into_owned()]
        } else {
            line.clone()
        };
        Words { count, line, said }
    }

    fn question(&self, q: &Shown<Self>, _: &ViewCtx) -> Html {
        let Some(card) = q.card else {
            return html! { div aria-hidden="true" class=(STAFF_BOX) { div class="aspect-[200/102] w-full" {} div class="h-9" {} } };
        };
        let state = match q.state {
            State::Asking { .. } => CardState::Ask,
            State::Feedback { right: true, .. } => CardState::Right,
            State::Feedback { .. } => CardState::Wrong,
            _ if q.last_right => CardState::Right,
            _ => CardState::Wrong,
        };
        let note = |n: crate::engine::theory::staff_intervals::IntervalNote| Note {
            written: n.written,
            accidental: n.accidental,
        };
        let notes = [note(card.first), note(card.second)];
        let played = q.wrong().map(|a| [note(implied_second(card, a.name))]);
        let answered = matches!(q.state, State::Feedback { .. }) || !q.in_session();
        sheet::view(&Sheet {
            clef: card.clef,
            notes: &notes,
            bar: true,
            now: None,
            state,
            label: &card_label(card, answered),
            low: false,
            octave_clef: false,
            // Clear of the written second note and its own accidental.
            played: played.as_ref().map(|p| (p.as_slice(), BAR_X[1] + 28.0 - CARD_NOTE_X)),
        })
    }

    fn answers(&self, q: &Shown<Self>, _: &ViewCtx) -> Html {
        let t = t();
        let asking = q.asking();
        let given = q.wrong().map(|a| a.name);
        html! {
            div role="group" aria-label=(t.s("interval-read-choices", "Interval names")) class="rmm-interval__choices" {
                @for (i, name) in self.pool.iter().enumerate() {
                    @let tone = if asking {
                        "border-app-border-bright text-app-text"
                    } else if q.card.is_some_and(|c| c.answer == *name) {
                        "border-app-accent text-app-accent"
                    } else if given == Some(*name) {
                        "rmm-flash__struck border-app-border text-app-text-muted"
                    } else {
                        "border-app-border text-app-text-muted"
                    };
                    button type="button" data-key=(name.word()) aria-disabled=[(!asking).then_some("true")] data-do=(msg(Msg::Choice(i as u8)))
                        class={ "rmm-display flex h-9 min-w-0 items-center justify-center rounded-app-sm border px-2 text-center text-base leading-5 transition-colors " (tone) } {
                        (label(*name))
                    }
                }
            }
        }
    }
}
