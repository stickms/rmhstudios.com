//! `PlayScaleLesson.tsx`: play a scale one note at a time; its eight notes are one answer.

use kit::{Html, Key, html, use_t};

use super::fret::Board;
use super::quiz::{Questions, Shown, Words};
use super::{Ctx, Msg, ViewCtx};
use crate::device::{InstrumentId, NoteEvent};
use crate::engine::machines::play_scale::{self, Answer, Mark, NOTE_COUNT, Question};
use crate::engine::machines::session::{self, State};
use crate::engine::notes::midi_to_name;
use crate::engine::theory::scales::{ScaleKind, SpelledNote, note_glyphs, pitch_class, scale_midis, scale_run};
use crate::ui::input;
use crate::ui::keyboard::Keys as Piano;
use crate::ui::learner::Input;
use crate::ui::shell::{Icon, icon};
use crate::ui::social::intl::note_list;

pub struct Scale {
    pub guitar: bool,
    pub sound: InstrumentId,
    pub board: Board,
    /// The question the notes are of, and the notes played so far.
    played: (usize, Vec<i32>),
}

impl Scale {
    pub fn new(guitar: bool, sound: InstrumentId) -> Self {
        Self { guitar, sound, board: Board::default(), played: (0, Vec::new()) }
    }

    fn feed(&mut self, midi: i32, s: &State<Question, Answer>, c: &Ctx) -> Option<Answer> {
        if c.paused || !matches!(s, State::Asking { .. }) {
            return None;
        }
        let index = index_of(s);
        if self.played.0 != index {
            self.played = (index, Vec::new());
        }
        if self.played.1.len() >= NOTE_COUNT {
            return None;
        }
        self.played.1.push(midi);
        (self.played.1.len() == NOTE_COUNT).then(|| Answer { midis: self.played.1.clone() })
    }

    fn midis<'a>(&'a self, s: &'a State<Question, Answer>) -> &'a [i32] {
        match s {
            State::Feedback { answer, .. } => &answer.midis,
            State::Asking { index, .. } if *index == self.played.0 => &self.played.1,
            _ => &[],
        }
    }
}

fn index_of(s: &State<Question, Answer>) -> usize {
    match s {
        State::Asking { index, .. } | State::Feedback { index, .. } => *index,
        _ => 0,
    }
}

fn played_name(midi: i32, expected: Option<SpelledNote>) -> String {
    if let Some(note) = expected
        && pitch_class(note) == midi.rem_euclid(12)
    {
        return note_glyphs(note);
    }
    let name = midi_to_name(f64::from(midi), false);
    name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-').replace('#', "♯")
}

fn scale_name(q: &Question) -> String {
    let t = use_t("music-scales");
    let kind = if q.kind == ScaleKind::Major {
        t.s("scale-kind-major", "major")
    } else {
        t.s("scale-kind-minor", "natural minor")
    };
    let tonic = format!("\u{2066}{}\u{2069}", note_glyphs(q.tonic));
    t.with("scale-name", "{{tonic}} {{kind}}", &[("tonic", &tonic), ("kind", &kind)]).into_owned()
}

impl Questions for Scale {
    type Card = Question;
    type Answer = Answer;
    const FRAME: &'static str = "rmm-chord space-y-4";
    const BOX: &'static str = "rmm-input-region";
    const MODE: bool = false;

    fn step(&mut self, s: &mut State<Question, Answer>, e: session::Event<Answer>, _: bool) -> Vec<session::Effect> {
        play_scale::step(s, e)
    }

    fn asked(&mut self, s: &mut State<Question, Answer>, _: &mut Ctx) {
        self.played = (index_of(s), Vec::new());
    }

    fn note(&mut self, note: NoteEvent, s: &State<Question, Answer>, c: &mut Ctx) -> Option<Answer> {
        if note.on { self.feed(note.midi, s, c) } else { None }
    }

    fn press(&mut self, m: Msg, s: &State<Question, Answer>, c: &mut Ctx) -> Option<Answer> {
        match m {
            Msg::Pick(string, fret) if matches!(s, State::Asking { .. }) && !c.paused => {
                let midi = self.board.tap(string, fret, self.sound, c)?;
                self.feed(midi, s, c)
            }
            Msg::Arrow(way) => {
                self.board.arrow(way, c);
                None
            }
            _ => None,
        }
    }

    fn key(&self, key: &Key) -> Option<Msg> {
        if self.guitar { Board::key(&key.key) } else { None }
    }

    fn words(&self, q: &Shown<Self>, _: &ViewCtx) -> Words {
        let t = use_t("music-scales");
        let count = t
            .with("scale-count", "Scale {{n}} of {{total}}", &[("n", &(index_of(q.state) + 1)), ("total", &q.total)])
            .into_owned();
        let name = q.card.map(scale_name).unwrap_or_default();
        let run = q.card.map(|c| scale_run(c.tonic, c.kind)).unwrap_or_default();
        let midis = self.midis(q.state);
        let fingers = q.card.filter(|_| !self.guitar).and_then(play_scale::fingering);
        let line = if q.asking() {
            if self.guitar {
                t.s("scale-hint-guitar", "Play the dots in order from the lowest. Any octave will do.").to_owned()
            } else if let Some(fingers) = fingers {
                let fingers = fingers.iter().map(ToString::to_string).collect::<Vec<_>>().join(" ");
                t.with(
                    "scale-hint-fingering",
                    "Play it one note at a time, going up. Right hand fingers: {{fingers}}.",
                    &[("fingers", &fingers)],
                )
                .into_owned()
            } else {
                t.s("scale-hint", "Play it one note at a time, going up.").to_owned()
            }
        } else if q.in_session() {
            if q.wrong().is_none() {
                t.s("scale-right", "Every note in order.").to_owned()
            } else {
                let notes = note_list(&run.iter().map(|&n| note_glyphs(n)).collect::<Vec<_>>());
                t.with("scale-not-quite", "Not quite: the notes are {{notes}}.", &[("notes", &notes)]).into_owned()
            }
        } else {
            t.count(
                "scale-score",
                "You played {{correct}} of {{total}} scale.",
                "You played {{correct}} of {{total}} scales.",
                q.total as i64,
            )
            .replace("{{correct}}", &q.correct().to_string())
            .replace("{{total}}", &q.total.to_string())
        };
        let said = if q.asking() {
            match (midis.last(), q.card) {
                (Some(&last), Some(card)) => {
                    let spelled = played_name(last, run.get(midis.len() - 1).copied());
                    if play_scale::grade(card, midis).last() == Some(&Mark::Right) {
                        vec![t.with("note-said-right", "{{note}}, right", &[("note", &spelled)]).into_owned()]
                    } else {
                        vec![t.with("note-said-wrong", "{{note}}, wrong", &[("note", &spelled)]).into_owned()]
                    }
                }
                _ if q.announce => vec![count.clone(), name],
                _ => Vec::new(),
            }
        } else if q.given().is_some() {
            let first = if q.wrong().is_none() {
                t.with("scale-right-sr", "{{name}}: every note in order.", &[("name", &name)])
            } else {
                t.with("scale-wrong-sr", "{{name}}: not every note was right.", &[("name", &name)])
            };
            vec![first.into_owned(), line.clone()]
        } else {
            vec![line.clone()]
        };
        Words { count, line: vec![line], said }
    }

    fn question(&self, q: &Shown<Self>, _: &ViewCtx) -> Html {
        let t = use_t("music-scales");
        let card = q.card.filter(|_| q.in_session());
        let midis = self.midis(q.state);
        html! {
            div class="space-y-1" {
                div class="flex h-24 flex-col items-center justify-center" {
                    p class="rmm-display text-[2.5rem] leading-[3rem] text-app-text" { (card.map(scale_name).unwrap_or_default()) }
                    p class="text-sm leading-5 text-app-text-muted" { @if card.is_some() { (t.s("scale-octave", "one octave up")) } }
                }
                @if let Some(card) = card {
                    @let marks = play_scale::grade(card, midis);
                    ol class="flex min-h-14 flex-wrap items-center justify-center gap-x-2 gap-y-1" aria-label=(t.s("scale-slots", "Notes you have played")) {
                        @for (i, expected) in scale_run(card.tonic, card.kind).into_iter().enumerate() {
                            @let wrong = marks.get(i) == Some(&Mark::Wrong);
                            li data-key={ "n" (i) } class={ "flex h-12 w-10 flex-col items-center justify-center border-b text-sm "
                                (if wrong { "border-app-danger text-app-danger" } else { "border-app-border text-app-text" }) } {
                                @if let Some(&midi) = midis.get(i) {
                                    span class="rmm-display text-base" dir="ltr" { (played_name(midi, Some(expected))) }
                                    (icon(if wrong { Icon::Close } else { Icon::Check }, "h-3 w-3"))
                                    span class="sr-only" { @if wrong { (t.s("slot-wrong", "wrong")) } @else { (t.s("slot-right", "right")) } }
                                } @else {
                                    span class="text-app-text-muted" aria-hidden="true" { "·" }
                                }
                            }
                        }
                    }
                } @else {
                    div class="min-h-14" {}
                }
            }
        }
    }

    fn answers(&self, q: &Shown<Self>, c: &ViewCtx) -> Html {
        let t = use_t("music-scales");
        let region = t.s("scale-region", "Where you play");
        if self.guitar {
            let right = q.card.map(play_scale::guitar_position).unwrap_or_default();
            return html! { div class="h-full" { (self.board.view(q.asking(), &right, None)) } };
        }
        // The computer keys reach only from C4 to C5.
        let reachable =
            q.card.is_none_or(|card| scale_midis(card.kind, card.start).iter().all(|m| (60..=72).contains(m)));
        match c.input {
            Input::Mic | Input::Midi => html! {
                div role="group" aria-label=(region) class="h-full" { (input::device_region(c.shared, c.input)) }
            },
            Input::Keys if reachable => html! {
                div role="group" aria-label=(region) class="rmm-sheet flex h-full items-center justify-center p-4 text-center" {
                    p class="text-sm leading-6 text-app-text-muted" {
                        (t.s("scale-keys-region", "Your computer keys are a piano: A, S, D, F, G, H, J and K play C, D, E, F, G, A, B and C."))
                    }
                }
            },
            _ => {
                html! { div class="h-full" { (Piano::view(&c.shared.keys, c.shared, "-mx-2 max-[332px]:-mx-3.5 sm:mx-0")) } }
            }
        }
    }
}
