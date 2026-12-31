//! `StaffChordsLesson.tsx`: name the chord written on the staff.

use kit::{Html, T, html, use_t};

use super::parts::{mark, msg};
use super::quiz::{Questions, Shown, Words};
use super::{Ctx, Msg, ViewCtx};
use crate::engine::machines::session::{self, State};
use crate::engine::machines::staff_chords::{self, Answer, Lesson, Question};
use crate::engine::sprint::generate::Note;
use crate::engine::theory::chords::ChordQuality;
use crate::engine::theory::clef::{Clef, note_letter};
use crate::engine::theory::scales::{LETTERS, Letter, note_glyphs};
use crate::ui::shell::PRIMARY;
use crate::ui::sprint::sheet::{self, CardState, Sheet};

pub struct Chords {
    pub setting: Lesson,
    letter: Option<Letter>,
    sign: i32,
    quality: Option<ChordQuality>,
    inversion: Option<u8>,
}

impl Chords {
    pub fn new(setting: Lesson) -> Self {
        Self { setting, letter: None, sign: 0, quality: None, inversion: None }
    }
}

fn w() -> T {
    use_t("music-chords")
}

const CHOICE: &str = "inline-flex min-h-11 min-w-11 items-center justify-center gap-1.5 rounded-app-sm border px-3 text-base font-medium text-app-text transition-colors";

fn quality_word(q: ChordQuality) -> &'static str {
    let t = w();
    match q {
        ChordQuality::Major => t.s("quality-major", "major"),
        ChordQuality::Minor => t.s("quality-minor", "minor"),
        ChordQuality::Diminished => t.s("quality-diminished", "diminished"),
        ChordQuality::Augmented => t.s("quality-augmented", "augmented"),
    }
}

fn inversion_word(i: u8) -> &'static str {
    let t = w();
    match i {
        0 => t.s("inversion-root", "Root position"),
        1 => t.s("inversion-first", "First inversion"),
        _ => t.s("inversion-second", "Second inversion"),
    }
}

/// The chord's name as the feedback says it.
fn chord_name(q: &Question, with_inversion: bool) -> String {
    let t = w();
    let (root, quality) = (note_glyphs(q.root), quality_word(q.quality));
    let name = t.with("chord-name", "{{root}} {{quality}}", &[("root", &root), ("quality", &quality)]).into_owned();
    if !with_inversion {
        return name;
    }
    let phrase = match q.inversion {
        0 => t.s("inversion-phrase-root", "root position"),
        1 => t.s("inversion-phrase-first", "first inversion"),
        _ => t.s("inversion-phrase-second", "second inversion"),
    };
    t.with("chord-name-inversion", "{{chord}}, {{inversion}}", &[("chord", &name), ("inversion", &phrase)]).into_owned()
}

/// The staff and its notes, lowest first, joined as the language joins a short list.
fn card_label(q: &Question) -> String {
    let t = w();
    let words: Vec<String> = q
        .notes
        .iter()
        .map(|n| {
            let letter = note_letter(n.written).to_string();
            match n.accidental.signum() {
                1 => t.with("note-sharp", "{{letter}} sharp", &[("letter", &letter)]).into_owned(),
                -1 => t.with("note-flat", "{{letter}} flat", &[("letter", &letter)]).into_owned(),
                _ => letter,
            }
        })
        .collect();
    let staff =
        if q.clef == Clef::Treble { t.s("staff-treble", "Treble staff") } else { t.s("staff-bass", "Bass staff") };
    let notes = words.join(", ");
    t.with("card-label", "{{staff}}: {{notes}}", &[("staff", &staff), ("notes", &notes)]).into_owned()
}

impl Questions for Chords {
    type Card = Question;
    type Answer = Answer;
    const FRAME: &'static str = "space-y-4";
    const BOX: &'static str = "";
    const MODE: bool = false;

    fn step(&mut self, s: &mut State<Question, Answer>, e: session::Event<Answer>, _: bool) -> Vec<session::Effect> {
        staff_chords::step(s, e, self.setting)
    }

    fn asked(&mut self, _: &mut State<Question, Answer>, _: &mut Ctx) {
        (self.letter, self.sign, self.quality, self.inversion) = (None, 0, None, None);
    }

    fn press(&mut self, m: Msg, s: &State<Question, Answer>, c: &mut Ctx) -> Option<Answer> {
        if !matches!(s, State::Asking { .. }) || c.paused {
            return None;
        }
        match m {
            Msg::Pick(0, i) => self.letter = LETTERS.get(usize::from(i)).copied(),
            Msg::Pick(1, i) => self.sign = i32::from(i) - 1,
            Msg::Pick(2, i) => self.quality = self.setting.qualities.get(usize::from(i)).copied(),
            Msg::Pick(3, i) => self.inversion = Some(i),
            Msg::Check => {
                if self.setting.inversions && self.inversion.is_none() {
                    return None;
                }
                return Some(Answer {
                    letter: self.letter?,
                    accidental: self.sign,
                    quality: self.quality?,
                    inversion: self.inversion.filter(|_| self.setting.inversions),
                });
            }
            _ => {}
        }
        None
    }

    fn words(&self, q: &Shown<Self>, _: &ViewCtx) -> Words {
        let t = w();
        let index = match q.state {
            State::Asking { index, .. } | State::Feedback { index, .. } => *index,
            _ => 0,
        };
        let count = t
            .with("chord-read-count", "Chord {{n}} of {{total}}", &[("n", &(index + 1)), ("total", &q.total)])
            .into_owned();
        let line = match (q.given(), q.card) {
            (Some(_), Some(card)) => {
                let name = chord_name(card, self.setting.inversions);
                if q.wrong().is_none() {
                    t.with("chord-read-right", "Right: {{name}}.", &[("name", &name)]).into_owned()
                } else {
                    t.with("chord-read-not-quite", "Not quite: that is {{name}}.", &[("name", &name)]).into_owned()
                }
            }
            _ if !q.in_session() => t
                .count(
                    "chord-read-score",
                    "You named {{correct}} of {{total}} chord.",
                    "You named {{correct}} of {{total}} chords.",
                    q.total as i64,
                )
                .replace("{{correct}}", &q.correct().to_string())
                .replace("{{total}}", &q.total.to_string()),
            _ if self.setting.inversions => t
                .s(
                    "chord-read-hint-inversion",
                    "Find the root, the note the other two stack on in thirds, then see which note is lowest.",
                )
                .to_owned(),
            _ => t
                .s(
                    "chord-read-hint",
                    "Find the root, the note the other two stack on in thirds, then pick the kind of chord.",
                )
                .to_owned(),
        };
        let said = if q.asking() {
            match q.card {
                Some(card) if q.announce => vec![count.clone(), card_label(card)],
                _ => Vec::new(),
            }
        } else {
            vec![line.clone()]
        };
        Words { count, line: vec![line], said }
    }

    fn question(&self, q: &Shown<Self>, _: &ViewCtx) -> Html {
        if !q.in_session() {
            return html! { div class="min-h-40" {} };
        }
        let Some(card) = q.card else { return html! {} };
        let state = match q.state {
            State::Asking { .. } => CardState::Ask,
            State::Feedback { right: true, .. } => CardState::Right,
            _ => CardState::Wrong,
        };
        let notes: Vec<Note> =
            card.notes.iter().map(|n| Note { written: n.written, accidental: n.accidental }).collect();
        sheet::view(&Sheet {
            clef: card.clef,
            notes: &notes,
            bar: false,
            now: None,
            state,
            label: &card_label(card),
            low: false,
            octave_clef: false,
            played: None,
        })
    }

    fn answers(&self, q: &Shown<Self>, _: &ViewCtx) -> Html {
        let t = w();
        let asking = q.asking();
        let given = q.given();
        let card = q.card;
        // Once answered, the learner's answer and the right one are what is marked.
        let letter = given.map_or(self.letter, |a| Some(a.letter));
        let sign = given.map_or(self.sign, |a| a.accidental);
        let quality = given.map_or(self.quality, |a| Some(a.quality));
        let inversion = given.map_or(self.inversion, |a| a.inversion);
        let ready =
            self.letter.is_some() && self.quality.is_some() && (!self.setting.inversions || self.inversion.is_some());
        let button = |row: u8, i: u8, pressed: bool, right: bool, words: Html| {
            let right = !asking && right;
            let tone = if asking {
                if pressed {
                    "border-app-accent bg-app-surface-hover"
                } else {
                    "border-app-border-bright hover:bg-app-surface-hover"
                }
            } else if right {
                "border-app-accent"
            } else if pressed {
                "border-app-danger"
            } else {
                "border-app-border text-app-text-muted"
            };
            html! {
                button type="button" data-key={ "c" (row) "-" (i) } aria-pressed=(if pressed { "true" } else { "false" })
                    aria-disabled=[(!asking).then_some("true")] data-do=(msg(Msg::Pick(row, i))) class={ (CHOICE) " " (tone) } {
                    (words)
                    @if !asking { (mark(right, pressed && !right, "music-chords")) }
                }
            }
        };
        html! {
            div class="space-y-3" {
                div role="group" aria-label=(t.s("choices-letter", "Root note")) class="flex flex-wrap justify-center gap-2" {
                    @for (i, l) in LETTERS.into_iter().enumerate() {
                        (button(0, i as u8, letter == Some(l), card.is_some_and(|c| c.root.letter == l), html! { span dir="ltr" { (l.word()) } }))
                    }
                }
                div role="group" aria-label=(t.s("choices-sign", "Sharp or flat")) class="flex flex-wrap justify-center gap-2" {
                    @for (i, (s, glyph, word)) in [(-1, "♭", t.s("sign-flat", "flat")), (0, "♮", t.s("sign-natural", "natural")), (1, "♯", t.s("sign-sharp", "sharp"))].into_iter().enumerate() {
                        (button(1, i as u8, sign == s, card.is_some_and(|c| c.root.accidental == s), html! {
                            span aria-hidden="true" { (glyph) }
                            span class="sr-only" { (word) }
                        }))
                    }
                }
                div role="group" aria-label=(t.s("choices-quality", "Kind of chord")) class="grid grid-cols-2 gap-2" {
                    @for (i, &kind) in self.setting.qualities.iter().enumerate() {
                        (button(2, i as u8, quality == Some(kind), card.is_some_and(|c| c.quality == kind), html! { (quality_word(kind)) }))
                    }
                }
                @if self.setting.inversions {
                    div role="group" aria-label=(t.s("choices-inversion", "Inversion")) class="grid grid-cols-1 gap-2 sm:grid-cols-3" {
                        @for v in 0..3u8 {
                            (button(3, v, inversion == Some(v), card.is_some_and(|c| c.inversion == v), html! { (inversion_word(v)) }))
                        }
                    }
                }
                @if asking {
                    div class="flex justify-center" {
                        button type="button" aria-disabled=[(!ready).then_some("true")] data-do=(msg(Msg::Check)) class=(PRIMARY) {
                            (t.s("check", "Check"))
                        }
                    }
                }
            }
        }
    }
}
