//! `FindNoteLesson.tsx`: find the note on the keys or the fretboard, or play it.

use kit::{Html, Key, html};

use super::card::{self, Look, STAFF_BOX, View};
use super::fret::Board;
use super::quiz::{Questions, Shown, Words};
use super::{Ctx, Msg, ViewCtx, device_line};
use crate::device::{InstrumentId, NoteEvent, Source};
use crate::engine::content::decks::Card;
use crate::engine::learn::grand_staff_layout::grand_staff_layout;
use crate::engine::machines::find_note::{self, Answer, Target, answer_midi};
use crate::engine::machines::session::{self, State};
use crate::engine::notes::midi_to_name;
use crate::engine::theory::clef::{Clef, note_letter};
use crate::engine::theory::fretboard::{FIRST_FRETS, FretPosition, positions_of, string_number, written_midi};
use crate::ui::Msg as App;
use crate::ui::keyboard::{self, Keys as Piano};
use crate::ui::learner::Input;
use crate::ui::shell::t;

pub struct Find {
    pub mode: &'static str,
    pub guitar: bool,
    pub sound: InstrumentId,
    pub board: Board,
}

fn index_of(s: &State<Target, Answer>) -> usize {
    match s {
        State::Asking { index, .. } | State::Feedback { index, .. } => *index,
        _ => 0,
    }
}

fn name(midi: i32) -> String {
    midi_to_name(f64::from(midi), false)
}

/// Whether "or play it" is true for a target on this input.
fn plays(input: Input, midi: i32) -> bool {
    match input {
        Input::Screen => false,
        Input::Keys => (60..=72).contains(&midi),
        _ => true,
    }
}

fn group_hint(letter: char) -> &'static str {
    let t = t();
    match letter {
        'C' => t.s("find-group-c", "C is just left of the two black keys."),
        'D' => t.s("find-group-d", "D sits between the two black keys."),
        'E' => t.s("find-group-e", "E is just right of the two black keys."),
        'F' => t.s("find-group-f", "F is just left of the three black keys."),
        'G' => t.s("find-group-g", "G sits between the first two of the three black keys."),
        'A' => t.s("find-group-a", "A sits between the last two of the three black keys."),
        _ => t.s("find-group-b", "B is just right of the three black keys."),
    }
}

impl Questions for Find {
    type Card = Target;
    type Answer = Answer;
    const FRAME: &'static str = "rmm-find space-y-4";
    const BOX: &'static str = "rmm-find__answers";
    const MODE: bool = true;

    fn step(
        &mut self,
        s: &mut State<Target, Answer>,
        e: session::Event<Answer>,
        learning: bool,
    ) -> Vec<session::Effect> {
        find_note::step(s, e, learning)
    }

    /// Every lesson but the keyboard's own map opens the keys an octave lower.
    fn asked(&mut self, s: &mut State<Target, Answer>, c: &mut Ctx) {
        if !self.guitar && self.mode != "keyboard-map" && matches!(s, State::Asking { index: 0, misses: None, .. }) {
            c.cx.later(0.0, App::Keys(keyboard::Msg::Octave(-1)));
        }
    }

    fn note(&mut self, note: NoteEvent, _: &State<Target, Answer>, _: &mut Ctx) -> Option<Answer> {
        note.on.then(|| Answer::Midi { midi: note.midi, tapped: Some(note.source == Source::Screen) })
    }

    fn press(&mut self, m: Msg, s: &State<Target, Answer>, c: &mut Ctx) -> Option<Answer> {
        match m {
            Msg::Pick(string, fret) if matches!(s, State::Asking { .. }) && !c.paused => {
                self.board.tap(string, fret, self.sound, c)?;
                Some(Answer::Position { string: i32::from(string), fret: i32::from(fret) })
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

    fn words(&self, q: &Shown<Self>, c: &ViewCtx) -> Words {
        let t = t();
        let count = t
            .with("find-count", "Note {{n}} of {{total}}", &[("n", &(index_of(q.state) + 1)), ("total", &q.total)])
            .into_owned();
        let target = q.card.map(|x| x.midi);
        let target_name = target.map(name).unwrap_or_default();
        let line = if q.asking() {
            let play = target.map_or(c.input != Input::Screen, |m| plays(c.input, m));
            if self.guitar {
                if self.mode == "keyboard-map" {
                    t.s("find-hint-open", "The open strings are the column left of the nut.")
                } else if play {
                    t.s("find-hint-guitar-play", "Find it on the fretboard, or play it.")
                } else {
                    t.s("find-hint-guitar", "Find it on the fretboard.")
                }
            } else if self.mode == "keyboard-map" && target.is_some() {
                group_hint(note_letter(target.unwrap_or(60)))
            } else if play {
                t.s("find-hint-piano-play", "Find that key, or play it.")
            } else {
                t.s("find-hint-piano", "Find that key on the piano below.")
            }
            .to_owned()
        } else if q.in_session() {
            match (q.wrong(), target) {
                (Some(answer), Some(target)) => {
                    let played = answer_midi(answer).map_or_else(|| "?".to_owned(), name);
                    let found = if matches!(answer, Answer::Position { .. } | Answer::Midi { tapped: Some(true), .. }) {
                        t.with("find-that-is", "That is {{note}}.", &[("note", &played)])
                    } else {
                        t.with("first-note-played", "You played {{note}}.", &[("note", &played)])
                    };
                    let place = if self.guitar {
                        let mut places = positions_of(target, FIRST_FRETS);
                        places.sort_by_key(|p| p.fret);
                        places
                            .first()
                            .map(|p| {
                                let n = string_number(p.string);
                                if p.fret == 0 {
                                    t.with(
                                        "find-where-open",
                                        "{{note}} is string {{n}}, open.",
                                        &[("note", &target_name), ("n", &n)],
                                    )
                                    .into_owned()
                                } else {
                                    t.with(
                                        "find-where-fret",
                                        "{{note}} is on string {{n}}, fret {{fret}}.",
                                        &[("note", &target_name), ("n", &n), ("fret", &p.fret)],
                                    )
                                    .into_owned()
                                }
                            })
                            .unwrap_or_default()
                    } else {
                        t.with("find-where-key", "{{note}} is marked.", &[("note", &target_name)]).into_owned()
                    };
                    format!("{found} {place}").trim().to_owned()
                }
                _ => String::new(),
            }
        } else {
            t.count(
                "find-score",
                "You found {{correct}} of {{total}} note.",
                "You found {{correct}} of {{total}} notes.",
                q.total as i64,
            )
            .replace("{{correct}}", &q.correct().to_string())
            .replace("{{total}}", &q.total.to_string())
        };
        let said = if q.asking() {
            if q.announce { vec![count.clone(), target_name] } else { Vec::new() }
        } else if q.given().is_some() && q.wrong().is_none() {
            vec![t.with("flash-right-sr", "Right: {{note}}.", &[("note", &target_name)]).into_owned()]
        } else {
            vec![line.clone()]
        };
        Words { count, line: vec![line], said }
    }

    fn question(&self, q: &Shown<Self>, _: &ViewCtx) -> Html {
        let grand = self.mode == "grand-staff-find";
        let Some(target) = q.card else {
            let class = if grand { "w-full aspect-[212/180]" } else { "w-full aspect-[200/117]" };
            return html! { div aria-hidden="true" class=(STAFF_BOX) { div class=(class) {} } };
        };
        let t = t();
        let note = name(target.midi);
        let (clef, midi) = if self.guitar {
            (Clef::Treble, written_midi(target.midi))
        } else {
            (if target.midi < 60 { Clef::Bass } else { Clef::Treble }, target.midi)
        };
        let written = name(midi);
        let label = if grand {
            card::spot(clef, grand_staff_layout(clef, midi).step, true, Some(&note))
        } else if self.guitar {
            t.with(
                "find-staff-guitar",
                "{{note}}, written as {{written}} on the treble staff",
                &[("note", &note), ("written", &written)],
            )
            .into_owned()
        } else if clef == Clef::Bass {
            t.with("flash-card-named-bass", "{{note}} on the bass staff", &[("note", &note)]).into_owned()
        } else {
            t.with("flash-card-named-treble", "{{note}} on the treble staff", &[("note", &note)]).into_owned()
        };
        let drawn = Card::natural(format!("find:{}", target.midi), clef, midi);
        let look = match q.state {
            State::Asking { .. } => Look::Ask,
            State::Feedback { right: true, .. } => Look::Right,
            State::Feedback { .. } => Look::Wrong,
            _ if q.last_right => Look::Right,
            _ => Look::Wrong,
        };
        let mut view = View::of(&drawn, look);
        view.low = true;
        view.grand = grand;
        view.octave_clef = self.guitar;
        view.caption = Some(&note);
        view.label = Some(label);
        card::card(view)
    }

    fn answers(&self, q: &Shown<Self>, c: &ViewCtx) -> Html {
        let feedback = q.given().is_some();
        let board = if self.guitar {
            let right: Vec<FretPosition> = if feedback {
                q.card.map(|x| positions_of(x.midi, FIRST_FRETS)).unwrap_or_default()
            } else {
                Vec::new()
            };
            let wrong = match q.wrong() {
                Some(&Answer::Position { string, fret }) => Some((string, fret)),
                _ => None,
            };
            self.board.view(q.asking(), &right, wrong)
        } else {
            let right = q.card.filter(|_| feedback).map(|x| x.midi);
            let wrong = q.wrong().and_then(answer_midi);
            Piano::view_marked(&c.shared.keys, c.shared, "", right, wrong, true)
        };
        html! {
            div class="rmm-find__board max-[359px]:-mx-2 max-[332px]:-mx-3.5" { (board) }
            (device_line(c))
        }
    }
}
