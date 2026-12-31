//! `EarLesson.tsx` and `ear-names.ts`: hear two notes in turn or three together, and name what sounded.

use kit::{Html, html};

use super::hear::Listening;
use super::parts::msg;
use super::quiz::{Answered, Questions, Shown, Words};
use super::{CARDS_URL, Ctx, Msg, ViewCtx};
use crate::device::{Command, Event, InstrumentId, Sequence, catalog};
use crate::engine::learn::ear_review::{self, EarAnswered, EarKind, EarName, ear_reviews};
use crate::engine::learn::schemas::ReviewInput;
use crate::engine::machines::ear::{self, Answer, Question};
use crate::engine::machines::session::{self, State};
use crate::ui::shell::t;

/// The gap between the two notes of an interval (`sequence.ts`).
const GAP_MS: f64 = 750.0;

pub struct Ear {
    pub chord: bool,
    /// The names on the buttons, narrowest first.
    pub choices: Vec<String>,
    pub instrument: InstrumentId,
    hear: Listening,
    playing: usize,
}

impl Ear {
    pub fn new(chord: bool, pool: &[String], instrument: InstrumentId) -> Self {
        let order: &[&str] = if chord {
            &["major", "minor", "diminished", "augmented"]
        } else {
            &["unison", "second", "third", "fourth", "fifth", "sixth", "seventh", "octave"]
        };
        let choices = order.iter().filter(|n| pool.iter().any(|p| p == *n)).map(|n| (*n).to_owned()).collect();
        Self { chord, choices, instrument, hear: Listening::default(), playing: 0 }
    }

    fn play(&mut self, s: &State<Question, Answer>, c: &mut Ctx) {
        let Some(q) = s.card() else { return };
        let id = self.hear.new_id(c.cx);
        self.playing = index_of(s);
        let sequence = Sequence {
            id,
            notes: catalog::fit_to_range(&q.notes, self.instrument),
            gaps_ms: if self.chord { Vec::new() } else { vec![GAP_MS] },
            instrument: Some(self.instrument),
            ..Sequence::default()
        };
        Command::Play(sequence).send(c.cx);
    }

    fn auto(&mut self, s: &State<Question, Answer>, c: &mut Ctx) {
        let unheard = matches!(s, State::Asking { heard: Some(false), .. });
        if self.hear.auto(index_of(s), unheard, c.paused, c.shared.devices.sound) {
            self.play(s, c);
        }
    }

    fn name(&self, name: &str) -> &'static str {
        let t = t();
        if self.chord {
            return match name {
                "major" => t.s("chord-quality-major", "major"),
                "minor" => t.s("chord-quality-minor", "minor"),
                "diminished" => t.s("chord-quality-diminished", "diminished"),
                _ => t.s("chord-quality-augmented", "augmented"),
            };
        }
        match name {
            "unison" => t.s("ear-interval-unison", "unison"),
            "second" => t.s("ear-interval-second", "second"),
            "third" => t.s("ear-interval-third", "third"),
            "fourth" => t.s("ear-interval-fourth", "fourth"),
            "fifth" => t.s("ear-interval-fifth", "fifth"),
            "sixth" => t.s("ear-interval-sixth", "sixth"),
            "seventh" => t.s("ear-interval-seventh", "seventh"),
            _ => t.s("ear-interval-octave", "octave"),
        }
    }

    fn missed(&self, given: &str, right: &str) -> Vec<String> {
        let t = t();
        let (given_name, name) = (self.name(given), self.name(right));
        let vars: [(&str, &dyn std::fmt::Display); 2] = [("given", &given_name), ("name", &name)];
        if self.chord {
            return vec![
                t.with("ear-you-answered-chord", "You answered the {{given}} chord, not the {{name}} chord.", &vars)
                    .into_owned(),
            ];
        }
        let order = ["unison", "second", "third", "fourth", "fifth", "sixth", "seventh", "octave"];
        let at = |n: &str| order.iter().position(|o| *o == n);
        vec![
            t.with("ear-you-answered-interval", "You answered the {{given}}, not the {{name}}.", &vars).into_owned(),
            if at(given) > at(right) {
                t.s("ear-miss-wider", "Your answer is the wider interval.")
            } else {
                t.s("ear-miss-narrower", "Your answer is the narrower interval.")
            }
            .to_owned(),
        ]
    }
}

fn index_of(s: &State<Question, Answer>) -> usize {
    match s {
        State::Asking { index, .. } | State::Feedback { index, .. } => *index,
        _ => 0,
    }
}

/// A dealt question as the machine has it.
pub fn question(q: &ear_review::Question) -> Question {
    Question { kind: q.kind.word().into(), notes: q.notes.clone(), answer: q.answer.word().into() }
}

impl Questions for Ear {
    type Card = Question;
    type Answer = Answer;
    const FRAME: &'static str = "rmm-ear space-y-4";
    const BOX: &'static str = "rmm-ear__answers";
    const MODE: bool = true;

    fn step(
        &mut self,
        s: &mut State<Question, Answer>,
        e: session::Event<Answer>,
        learning: bool,
    ) -> Vec<session::Effect> {
        ear::step(s, e, learning)
    }

    fn asked(&mut self, s: &mut State<Question, Answer>, c: &mut Ctx) {
        self.hear.stop(c.cx);
        self.auto(s, c);
    }

    fn press(&mut self, m: Msg, s: &State<Question, Answer>, c: &mut Ctx) -> Option<Answer> {
        match m {
            Msg::Hear => {
                if self.hear.tap(c) {
                    self.play(s, c);
                }
                None
            }
            Msg::Choice(i) => self.choices.get(usize::from(i)).map(|name| Answer { name: name.clone() }),
            _ => None,
        }
    }

    fn device(&mut self, event: &Event, s: &mut State<Question, Answer>, c: &mut Ctx) {
        match *event {
            Event::Heard(id) if self.hear.is_playing(id) => s.played(self.playing),
            Event::Sound { status, .. } => {
                if self.hear.sound(status) && !c.paused {
                    self.play(s, c);
                } else {
                    self.auto(s, c);
                }
            }
            _ => {}
        }
    }

    /// The reviews follow the lesson's own save and never change its outcome.
    fn saved(&mut self, answered: &[Answered<Question>], c: &mut Ctx) {
        #[derive(serde::Serialize)]
        struct Batch {
            reviews: Vec<ReviewInput>,
        }
        let questions: Vec<ear_review::Question> = answered
            .iter()
            .filter_map(|a| {
                let kind = if self.chord { EarKind::Chord } else { EarKind::Interval };
                Some(ear_review::Question {
                    kind,
                    notes: a.card.notes.clone(),
                    answer: EarName::parse(kind, &a.card.answer)?,
                })
            })
            .collect();
        let ms: Vec<Option<f64>> = answered.iter().map(|a| a.ms).collect();
        let answered: Vec<EarAnswered> =
            answered.iter().enumerate().map(|(index, a)| EarAnswered { index, right: a.right }).collect();
        let reviews = ear_reviews(&questions, &answered, &ms);
        if !reviews.is_empty() {
            c.cx.tell("POST", CARDS_URL, Some(&Batch { reviews }));
        }
    }

    fn words(&self, q: &Shown<Self>, c: &ViewCtx) -> Words {
        let t = t();
        let count = t
            .with("ear-count", "Question {{n}} of {{total}}", &[("n", &(index_of(q.state) + 1)), ("total", &q.total)])
            .into_owned();
        let line = if q.asking() {
            vec![
                if self.chord {
                    t.s("ear-hint-chord", "Listen, then pick the chord.")
                } else {
                    t.s("ear-hint-interval", "Listen, then pick the interval.")
                }
                .to_owned(),
            ]
        } else if q.in_session() {
            match (q.wrong(), q.card) {
                (Some(a), Some(card)) => self.missed(&a.name, &card.answer),
                _ => vec![String::new()],
            }
        } else {
            vec![
                t.with(
                    "ear-score",
                    "You named {{correct}} of {{total}}.",
                    &[("correct", &q.correct()), ("total", &q.total)],
                )
                .into_owned(),
            ]
        };
        let said = if q.asking() {
            let title = if q.announce { count.clone() } else { String::new() };
            vec![title, self.hear.problem(c.shared.devices.sound).to_owned()]
        } else if q.given().is_some() && q.wrong().is_none() {
            let name = q.card.map_or("", |card| self.name(&card.answer));
            vec![t.with("ear-right-sr", "Right: {{name}}.", &[("name", &name)]).into_owned()]
        } else {
            line.clone()
        };
        Words { count, line, said }
    }

    fn question(&self, q: &Shown<Self>, c: &ViewCtx) -> Html {
        html! {
            div class="pt-1" {
                div aria-hidden="true" class="rmm-unit__staff mx-auto max-w-64" {}
                div class="flex min-h-14 items-center justify-center" {
                    (self.hear.row(c.shared.devices.sound, q.in_session()))
                }
            }
        }
    }

    fn answers(&self, q: &Shown<Self>, _: &ViewCtx) -> Html {
        let t = t();
        let asking = q.asking();
        let open = matches!(q.state, State::Asking { heard: Some(true), .. });
        let right = q.given().and(q.card).map(|c| c.answer.as_str());
        let given = q.wrong().map(|a| a.name.as_str());
        let label =
            if self.chord { t.s("ear-choices-chord", "Chords") } else { t.s("ear-choices-interval", "Intervals") };
        html! {
            div role="group" aria-label=(label) class="rmm-ear__choices" {
                span id="rmm-listen-first" class="sr-only" { (t.s("ear-listen-first", "Listen first.")) }
                @for (i, name) in self.choices.iter().enumerate() {
                    @let tone = if asking {
                        if open { "border-app-border-bright text-app-text" } else { "border-app-border text-app-text-muted" }
                    } else if right == Some(name.as_str()) {
                        "border-app-accent text-app-accent"
                    } else if given == Some(name.as_str()) {
                        "rmm-flash__struck border-app-border text-app-text-muted"
                    } else {
                        "border-app-border text-app-text-muted"
                    };
                    button type="button" data-key=(name) aria-disabled=[(!open).then_some("true")]
                        aria-describedby=[(asking && !open).then_some("rmm-listen-first")] data-do=(msg(Msg::Choice(i as u8)))
                        class={ "rmm-display flex h-9 w-full items-center justify-center rounded-app-sm border text-[1.375rem] leading-none transition-colors " (tone) } {
                        (self.name(name))
                    }
                }
            }
        }
    }
}
