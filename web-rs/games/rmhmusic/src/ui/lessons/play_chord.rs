//! `PlayChordLesson.tsx`: play the chord named. The notes of one chord arrive apart, so they are gathered for a
//! moment; a lone tap or two notes are not graded.

use kit::{Html, act, html, use_t};

use super::quiz::{Questions, Shown, Words};
use super::{Ctx, Msg, ViewCtx};
use crate::device::NoteEvent;
use crate::engine::input::chord_window::{CHORD_WINDOW_MS, ChordWindow, Closed, Push};
use crate::engine::machines::play_chord::{self, Answer, Question};
use crate::engine::machines::session::{self, State};
use crate::engine::notes::midi_to_name;
use crate::engine::theory::chords::{ChordQuality, chord_notes, spell_triad};
use crate::engine::theory::clef::note_letter;
use crate::engine::theory::scales::{SpelledNote, note_glyphs};
use crate::ui::keyboard::Keys as Piano;
use crate::ui::learner::Input;
use crate::ui::shell::t;
use crate::ui::social::intl::note_list;
use crate::ui::{Msg as App, input};

#[derive(Default)]
pub struct PlayChord {
    window: ChordWindow,
    /// How many times this question had too few notes.
    few: (usize, u32),
}

fn index_of(s: &State<Question, Answer>) -> usize {
    match s {
        State::Asking { index, .. } | State::Feedback { index, .. } => *index,
        _ => 0,
    }
}

fn quality(q: ChordQuality) -> &'static str {
    let t = t();
    match q {
        ChordQuality::Major => t.s("chord-quality-major", "major"),
        ChordQuality::Minor => t.s("chord-quality-minor", "minor"),
        ChordQuality::Diminished => t.s("chord-quality-diminished", "diminished"),
        ChordQuality::Augmented => t.s("chord-quality-augmented", "augmented"),
    }
}

fn name(q: &Question) -> String {
    let root = q.spelled.map_or_else(|| note_letter(q.root).to_string(), note_glyphs);
    let quality = quality(q.quality);
    t().with("chord-name", "{{root}} {{quality}}", &[("root", &root), ("quality", &quality)]).into_owned()
}

fn spelled_word(n: SpelledNote) -> String {
    let t = use_t("music-chords");
    let letter = n.letter.word();
    if n.accidental >= 2 {
        t.with("note-double-sharp", "{{letter}} double sharp", &[("letter", &letter)]).into_owned()
    } else if n.accidental <= -2 {
        t.with("note-double-flat", "{{letter}} double flat", &[("letter", &letter)]).into_owned()
    } else {
        note_glyphs(n)
    }
}

fn notes(q: &Question) -> String {
    let names: Vec<String> = match q.spelled {
        Some(root) => spell_triad(root, q.quality).into_iter().map(spelled_word).collect(),
        None => chord_notes(q.root, q.quality).into_iter().map(|m| note_letter(m).to_string()).collect(),
    };
    note_list(&names)
}

impl Questions for PlayChord {
    type Card = Question;
    type Answer = Answer;
    const FRAME: &'static str = "rmm-chord space-y-4";
    const BOX: &'static str = "rmm-input-region";
    const MODE: bool = false;

    fn step(&mut self, s: &mut State<Question, Answer>, e: session::Event<Answer>, _: bool) -> Vec<session::Effect> {
        play_chord::step(s, e)
    }

    fn asked(&mut self, _: &mut State<Question, Answer>, _: &mut Ctx) {
        self.window.reset();
    }

    fn note(&mut self, note: NoteEvent, s: &State<Question, Answer>, c: &mut Ctx) -> Option<Answer> {
        let collect = !c.paused
            && matches!(s, State::Asking { .. })
            && c.shared.learner.profile().is_none_or(|p| p.input != Input::Mic);
        if self.window.push(&note, collect) == Push::Opened {
            c.cx.later(CHORD_WINDOW_MS, App::Lessons(Msg::Tick(self.window.opened())));
        }
        None
    }

    fn press(&mut self, m: Msg, s: &State<Question, Answer>, _: &mut Ctx) -> Option<Answer> {
        let Msg::Tick(opened) = m else { return None };
        match self.window.close(opened)? {
            Closed::Attempt(midis) => Some(Answer { midis }),
            Closed::TooFew(_) => {
                let at = index_of(s);
                self.few = (at, if self.few.0 == at { self.few.1 + 1 } else { 1 });
                None
            }
        }
    }

    fn words(&self, q: &Shown<Self>, c: &ViewCtx) -> Words {
        let t = t();
        let index = index_of(q.state);
        let count =
            t.with("chord-count", "Chord {{n}} of {{total}}", &[("n", &(index + 1)), ("total", &q.total)]).into_owned();
        let notes = q.card.map(notes).unwrap_or_default();
        let too_few = q.asking() && self.few.0 == index && self.few.1 > 0;
        let line = if too_few {
            t.with("chord-too-few", "That was only part of it. Play {{notes}} together.", &[("notes", &notes)])
                .into_owned()
        } else if q.asking() {
            if c.input == Input::Screen {
                t.with(
                    "chord-hint-screen",
                    "Tap {{notes}} together: use several fingers, or tap quickly.",
                    &[("notes", &notes)],
                )
                .into_owned()
            } else {
                t.with("chord-hint", "Play {{notes}} together.", &[("notes", &notes)]).into_owned()
            }
        } else if q.in_session() {
            match q.wrong() {
                Some(a) => {
                    let played =
                        note_list(&a.midis.iter().map(|&m| midi_to_name(f64::from(m), false)).collect::<Vec<_>>());
                    t.with("chord-not-quite", "Not quite: you played {{played}}.", &[("played", &played)]).into_owned()
                }
                None => String::new(),
            }
        } else {
            t.count(
                "chord-score",
                "You played {{correct}} of {{total}} chord.",
                "You played {{correct}} of {{total}} chords.",
                q.total as i64,
            )
            .replace("{{correct}}", &q.correct().to_string())
            .replace("{{total}}", &q.total.to_string())
        };
        let chord = q.card.map(name).unwrap_or_default();
        let said = if q.asking() {
            if too_few {
                vec![line.clone()]
            } else if q.announce {
                vec![count.clone(), chord]
            } else {
                Vec::new()
            }
        } else if q.given().is_some() && q.wrong().is_none() {
            vec![t.with("chord-right-sr", "Right: {{name}}.", &[("name", &chord)]).into_owned()]
        } else {
            vec![line.clone()]
        };
        Words { count, line: vec![line], said }
    }

    fn question(&self, q: &Shown<Self>, _: &ViewCtx) -> Html {
        let chord = if q.in_session() { q.card.map(name).unwrap_or_default() } else { String::new() };
        html! {
            div class="flex h-24 items-center justify-center" {
                p class="rmm-display text-[2.5rem] leading-[3rem] text-app-text" { (chord) }
            }
        }
    }

    fn answers(&self, _: &Shown<Self>, c: &ViewCtx) -> Html {
        let t = t();
        match c.input {
            Input::Mic => html! {
                div class="rmm-sheet flex h-full flex-col items-center justify-center gap-1 p-4 text-center" {
                    p class="text-sm leading-6 text-app-text-muted" {
                        (t.s("chord-mic", "The microphone hears one note at a time, so it cannot hear a chord."))
                    }
                    button type="button" data-do=(act(&App::Input(input::Msg::Open)))
                        class="inline-flex min-h-11 items-center gap-2 rounded-app-sm text-sm font-medium text-app-accent underline decoration-1 underline-offset-4 transition-colors hover:text-app-accent-hover" {
                        (t.s("chord-change-input", "Change input"))
                    }
                }
            },
            Input::Midi => html! {
                div class="h-full" role="group" aria-label=(t.s("chord-region", "Where you play")) {
                    (input::device_region(c.shared, Input::Midi))
                }
            },
            Input::Keys => html! {
                div role="group" aria-label=(t.s("chord-region", "Where you play"))
                    class="rmm-sheet flex h-full items-center justify-center p-4 text-center" {
                    p class="text-sm leading-6 text-app-text-muted" {
                        (t.s("flash-keys-region", "Your computer keys are a piano: A, S, D, F, G, H, J and K play C, D, E, F, G, A, B and C."))
                    }
                }
            },
            Input::Screen => {
                html! { div class="h-full" { (Piano::view(&c.shared.keys, c.shared, "-mx-2 max-[332px]:-mx-3.5 sm:mx-0")) } }
            }
        }
    }
}
