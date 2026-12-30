//! `FlashcardLesson.tsx` and `flash-text.ts`: name the note on the card with a letter or by playing it. Practice runs
//! the same session over the remembered cards.

use kit::{Html, Key, html};

use super::card::{self, Look, STAFF_BOX, View};
use super::parts::{self, Sheet, msg};
use super::{Activity, Ctx, Msg, ViewCtx, ended};
use crate::device::{NoteEvent, Source};
use crate::engine::content::decks::Card;
use crate::engine::content::spelling::{
    alteration_glyph, card_alteration, card_letter, card_written, is_spelled_card, key_card_tonic, spelled_name,
};
use crate::engine::learn::landmarks::landmark_hint;
use crate::engine::learn::miss::{Miss, MissAnswer, MissDirection, MissOptions, describe_miss, spelled_note_name};
use crate::engine::learn::practice_mode::PracticeMode;
use crate::engine::learn::schemas::ReviewInput;
use crate::engine::learn::staff::is_sharp;
use crate::engine::machines::CompleteOutcome;
use crate::engine::machines::flashcards::{self, Answer, Event, State};
use crate::engine::notes::midi_to_name;
use crate::engine::srs::grade::{Attempt, STAFF_TIMES, grade_attempt};
use crate::engine::theory::clef::note_letter;
use crate::ui::keyboard::Keys as Piano;
use crate::ui::learner::Input;
use crate::ui::shell::t;

const LETTERS: [char; 7] = ['A', 'B', 'C', 'D', 'E', 'F', 'G'];
const SIGNS: [(i32, &str); 3] = [(-1, "♭"), (0, "♮"), (1, "♯")];
const SHARP_NAMES: [&str; 12] = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];

/// One card of a finished session.
#[derive(Clone)]
pub struct Answered {
    pub id: String,
    /// Right on the first answer.
    pub right: bool,
    /// Milliseconds to the first answer, when timed.
    pub ms: Option<f64>,
}

pub struct Flash {
    state: State,
    /// Every question's result by its index, written on Next.
    pub answered: Vec<Answered>,
    total: usize,
    octave_clef: bool,
    low: bool,
    needs_signs: bool,
    grand: bool,
    done_title: fn() -> &'static str,
    stars: bool,
    return_to: String,
    /// The sign chosen for the question on screen.
    sign: i32,
    shown_at: Option<f64>,
    first_ms: Option<f64>,
    /// Moved on by Next or Retry: only then is a new question announced.
    announce: bool,
    last: Option<(Card, bool)>,
}

impl Flash {
    pub fn new(
        cards: Vec<Card>,
        octave_clef: bool,
        low: bool,
        done_title: fn() -> &'static str,
        return_to: String,
    ) -> Self {
        Self {
            total: cards.len(),
            needs_signs: cards.iter().any(is_spelled_card),
            grand: cards.iter().any(|c| c.grand),
            state: State::new(cards),
            answered: Vec::new(),
            octave_clef,
            low,
            done_title,
            stars: true,
            return_to,
            sign: 0,
            shown_at: None,
            first_ms: None,
            announce: false,
            last: None,
        }
    }

    /// Practice earns no stars.
    pub fn without_stars(mut self) -> Self {
        self.stars = false;
        self
    }

    fn step(&mut self, event: Event, c: &mut Ctx) {
        let learning = c.mode() == PracticeMode::Learning;
        for effect in flashcards::step(&mut self.state, event, learning) {
            c.complete(effect);
        }
    }

    fn answer(&mut self, answer: Answer, c: &mut Ctx) {
        if c.paused {
            return;
        }
        let asking = matches!(self.state, State::Asking { .. });
        if let State::Asking { misses, .. } = &self.state
            && misses.unwrap_or(0) == 0
            && self.first_ms.is_none()
        {
            self.first_ms = self.shown_at.map(|at| (c.cx.now - at + 0.5).floor().max(0.0));
        }
        self.step(Event::Answer { answer }, c);
        if asking && matches!(self.state, State::Feedback { .. }) {
            c.focus("[data-next]");
        }
    }

    fn next(&mut self, c: &mut Ctx) {
        let State::Feedback { cards, index, right, misses, .. } = &self.state else { return };
        let (card, index) = (cards[*index].clone(), *index);
        let right = *right && misses.unwrap_or(0) == 0;
        let result = Answered { id: card.id.clone(), right, ms: self.first_ms };
        self.answered.truncate(index);
        self.answered.push(result);
        self.last = Some((card, right));
        self.announce = true;
        self.step(Event::Next, c);
        if let State::Asking { misses, .. } = &self.state {
            // A new question starts its clock; a retry of the same one does not.
            if misses.unwrap_or(0) == 0 {
                self.shown_at = Some(c.cx.now);
                self.first_ms = None;
            }
            self.sign = 0;
            c.focus(".rmm-flash__letters button");
        }
    }

    fn pick_sign(&mut self, sign: i32) {
        if matches!(self.state, State::Asking { .. }) {
            self.sign = if self.sign == sign { 0 } else { sign };
        }
    }

    fn letter(&mut self, letter: char, c: &mut Ctx) {
        let accidental = self.needs_signs.then_some(self.sign);
        self.answer(Answer::Letter { letter, accidental }, c);
    }

    fn keys_play_notes(&self, c_input: Input, keys_active: bool) -> bool {
        c_input == Input::Keys || keys_active
    }

    fn ended(&self) -> Option<parts::Ended> {
        match self.state {
            State::Saving { .. } => Some(parts::Ended::Saving),
            State::Saved { .. } => Some(parts::Ended::Saved),
            State::Failed { .. } => Some(parts::Ended::Failed),
            State::SignedOut { .. } => Some(parts::Ended::SignedOut),
            _ => None,
        }
    }
}

impl Activity for Flash {
    fn start(&mut self, c: &mut Ctx) {
        self.shown_at = Some(c.cx.now);
    }

    fn update(&mut self, m: Msg, c: &mut Ctx) {
        match m {
            Msg::Letter(at) => self.letter(LETTERS[usize::from(at) % 7], c),
            Msg::Sign(sign) => self.pick_sign(sign),
            Msg::Next => self.next(c),
            Msg::Retry => {
                self.announce = true;
                self.step(Event::Retry, c);
            }
            _ => {}
        }
    }

    fn note(&mut self, note: NoteEvent, c: &mut Ctx) {
        if !note.on {
            return;
        }
        let answer = if matches!(note.source, Source::Keys | Source::Mic) {
            if self.needs_signs {
                Answer::PitchClass { pc: note.midi.rem_euclid(12) }
            } else if is_sharp(note.midi) {
                Answer::Midi { midi: note.midi }
            } else {
                Answer::Letter { letter: note_letter(note.midi), accidental: None }
            }
        } else {
            Answer::Midi { midi: note.midi }
        };
        self.answer(answer, c);
    }

    fn answered(&mut self, attempt: u32, outcome: CompleteOutcome, c: &mut Ctx) {
        self.step(Event::Answered { attempt, outcome }, c);
    }

    fn reviews(&self) -> Vec<ReviewInput> {
        self.answered
            .iter()
            .map(|a| ReviewInput {
                card_id: a.id.clone(),
                grade: grade_attempt(Attempt { right: a.right, ms: a.ms }, STAFF_TIMES),
            })
            .collect()
    }

    fn key(&self, key: &Key, input: Input, keys_active: bool) -> Option<Msg> {
        if key.repeat || key.key.chars().count() != 1 || self.keys_play_notes(input, keys_active) {
            return None;
        }
        match key.key.as_str() {
            "#" => self.needs_signs.then_some(Msg::Sign(1)),
            "-" => self.needs_signs.then_some(Msg::Sign(-1)),
            k => {
                let letter = k.chars().next()?.to_ascii_uppercase();
                LETTERS.iter().position(|&l| l == letter).map(|at| Msg::Letter(at as u8))
            }
        }
    }

    fn view(&self, c: &ViewCtx) -> Html {
        let t = t();
        let in_session = matches!(self.state, State::Asking { .. } | State::Feedback { .. });
        let card: Option<&Card> = if in_session { self.state.card() } else { self.last.as_ref().map(|l| &l.0) };
        let look = match &self.state {
            State::Asking { .. } => Look::Ask,
            State::Feedback { right: true, .. } => Look::Right,
            State::Feedback { .. } => Look::Wrong,
            _ if self.last.as_ref().is_some_and(|l| l.1) => Look::Right,
            _ => Look::Wrong,
        };
        let title = match &self.state {
            State::Asking { index, .. } | State::Feedback { index, .. } => t
                .with("flash-card-count", "Card {{n}} of {{total}}", &[("n", &(index + 1)), ("total", &self.total)])
                .into_owned(),
            State::Saved { .. } | State::Saving { .. } => (self.done_title)().to_owned(),
            _ => t.s("lesson-not-saved", "Not saved yet").to_owned(),
        };
        let input = c.input;
        let hint = if self.needs_signs {
            t.s("flash-hint-signs", "Choose ♭, ♮ or ♯, then tap its letter, or play it.")
        } else {
            match input {
                Input::Keys => t.s("flash-hint-keys", "Tap its letter, or play it on your computer keys."),
                Input::Midi => t.s("flash-hint-midi", "Tap its letter, or play it on your MIDI controller."),
                Input::Mic => t.s("flash-hint-mic", "Tap its letter, or play or sing it."),
                Input::Screen => t.s("flash-hint-screen", "Tap its letter, or play it on the piano below."),
            }
        };
        let mut miss: Option<Miss> = None;
        let mut wrong = Vec::new();
        let (line, line_key) = match &self.state {
            State::Asking { .. } => (vec![hint.to_owned()], "hint".to_owned()),
            State::Feedback { cards, index, right, answer, misses, .. } => {
                if !right {
                    let card = &cards[*index];
                    miss = describe(card, answer);
                    wrong = wrong_sentences(card, miss.as_ref(), answer);
                }
                (wrong.clone(), format!("fb-{index}-{}", misses.unwrap_or(0)))
            }
            State::Saving { correct, .. }
            | State::Saved { correct, .. }
            | State::Failed { correct, .. }
            | State::SignedOut { correct, .. } => {
                let correct = i64::from(*correct);
                let total = self.total as i64;
                let score = t
                    .count(
                        "flash-score",
                        "You named {{correct}} of {{total}} note.",
                        "You named {{correct}} of {{total}} notes.",
                        total,
                    )
                    .replace("{{correct}}", &correct.to_string())
                    .replace("{{total}}", &total.to_string());
                (vec![score], "score".to_owned())
            }
        };
        let said = match &self.state {
            State::Feedback { right: true, answer, .. } => {
                vec![t.with("flash-right-sr", "Right: {{note}}.", &[("note", &answer_name(answer))]).into_owned()]
            }
            State::Feedback { .. } => wrong,
            State::Asking { .. } => self.announce.then(|| title.clone()).into_iter().collect(),
            _ => line.clone(),
        };
        let question = match card {
            Some(card) => {
                let mut view = View::of(card, look);
                view.announce_place = true;
                view.octave_clef = self.octave_clef;
                view.low = self.low;
                view.played =
                    miss.as_ref().map(|m| card::Played { midi: m.midi, written: m.written, accidental: m.accidental });
                card::card(view)
            }
            None => empty_card(self.grand, self.low),
        };
        let feedback = matches!(self.state, State::Feedback { .. });
        let retry = matches!(self.state, State::Feedback { right: false, .. }) && c.mode == PracticeMode::Learning;
        let answers_class =
            if self.needs_signs { "rmm-flash__answers rmm-flash__answers--signs" } else { "rmm-flash__answers" };
        html! {
            div class="rmm-flash space-y-4" data-key="flash" {
                (parts::mode_toggle(c.mode))
                (parts::sheet(Sheet {
                    title: &title,
                    title_key: match &self.state {
                        State::Asking { index, .. } | State::Feedback { index, .. } => format!("card-{index}"),
                        _ => "over".to_owned(),
                    },
                    question,
                    line: &line,
                    line_key,
                    said: &said,
                    feedback,
                    retry,
                }))
                div class=(answers_class) {
                    @if let Some(kind) = self.ended() {
                        @let stars = self.stars.then(|| ended::stars(match self.state {
                            State::Saved { stars, .. } => Some(stars),
                            _ => None,
                        }, self.correct(), self.total as u32));
                        (parts::result(kind, stars, &self.return_to, "flex-1"))
                    } @else {
                        (self.answers(c))
                    }
                }
            }
        }
    }
}

impl Flash {
    fn correct(&self) -> u32 {
        match self.state {
            State::Asking { correct, .. }
            | State::Feedback { correct, .. }
            | State::Saving { correct, .. }
            | State::Saved { correct, .. }
            | State::Failed { correct, .. }
            | State::SignedOut { correct, .. } => correct,
        }
    }

    fn answers(&self, c: &ViewCtx) -> Html {
        let t = t();
        let asking = matches!(self.state, State::Asking { .. });
        let (mut correct_letter, mut given_letter, mut correct_sign, mut given_sign) = (None, None, None, None);
        if let State::Feedback { cards, index, answer, .. } = &self.state {
            correct_letter = Some(card_letter(&cards[*index]));
            correct_sign = Some(card_alteration(&cards[*index]));
            if let Answer::Letter { letter, accidental } = answer {
                given_letter = Some(*letter);
                given_sign = Some(accidental.unwrap_or(0));
            }
        }
        let keys_play = self.keys_play_notes(c.input, c.shared.devices.active(Source::Keys));
        let base = "rmm-display flex h-full min-h-9 min-w-0 items-center justify-center rounded-app-sm border text-[1.375rem] leading-none transition-colors";
        html! {
            div role="group" aria-label=(t.s("flash-letters", "Note names")) class="rmm-flash__letters" {
                @for (at, letter) in LETTERS.into_iter().enumerate() {
                    @let tone = parts::choice_tone(asking, Some(letter) == correct_letter, Some(letter) == given_letter);
                    @let name = letter.to_string();
                    button type="button" data-key={ "l" (name) } aria-label=(name) aria-keyshortcuts=[(!keys_play).then_some(&name)]
                        aria-disabled=[(!asking).then_some("true")] data-do=(msg(Msg::Letter(at as u8)))
                        class={ (base) " " (tone) } { (name) }
                }
            }
            @if self.needs_signs {
                div role="group" aria-label=(t.s("flash-signs", "Sharp, flat or natural")) class="rmm-flash__signs" {
                    @for (value, glyph) in SIGNS {
                        @let picked = if asking { self.sign == value } else { given_sign == Some(value) };
                        @let tone = if asking {
                            if picked { "border-app-accent text-app-accent" } else { "border-app-border-bright text-app-text" }
                        } else {
                            parts::choice_tone(false, correct_sign == Some(value), picked)
                        };
                        @let name = match value {
                            1 => t.s("flash-sign-sharp", "Sharp"),
                            -1 => t.s("flash-sign-flat", "Flat"),
                            _ => t.s("flash-sign-natural", "Natural"),
                        };
                        button type="button" aria-label=(name) aria-pressed=(if picked { "true" } else { "false" })
                            aria-keyshortcuts=[match value { 1 => Some("#"), -1 => Some("-"), _ => None }]
                            aria-disabled=[(!asking).then_some("true")] data-do=(msg(Msg::Sign(value)))
                            class={ (base) " " (tone) } { (glyph) }
                    }
                }
            }
            div class="rmm-input-region" { (region(c, &Piano::view)) }
        }
    }
}

/// The box under the letters: the device, the computer keys' line, or the piano.
fn region(c: &ViewCtx, piano: &dyn Fn(&Piano, &crate::ui::Shared, &str) -> Html) -> Html {
    match c.input {
        Input::Mic | Input::Midi => crate::ui::input::device_region(c.shared, c.input),
        Input::Keys => html! {
            div class="rmm-sheet flex h-full items-center justify-center p-4 text-center" {
                p class="text-sm leading-6 text-app-text-muted" {
                    (t().s("flash-keys-region", "Your computer keys are a piano: A, S, D, F, G, H, J and K play C, D, E, F, G, A, B and C."))
                }
            }
        },
        Input::Screen => piano(&c.shared.keys, c.shared, "-mx-2 max-[332px]:-mx-3.5 sm:mx-0"),
    }
}

/// The card's box before there is a card.
pub fn empty_card(grand: bool, low: bool) -> Html {
    let class = if grand {
        "w-full aspect-[212/180]"
    } else if low {
        "w-full aspect-[200/117]"
    } else {
        "w-full aspect-[200/102]"
    };
    html! {
        div aria-hidden="true" class=(STAFF_BOX) {
            div class=(class) {}
            div class="h-9" {}
        }
    }
}

// ── The words for an answer (`flash-text.ts`) ────────────────────────────────

fn answer_name(answer: &Answer) -> String {
    match *answer {
        Answer::Letter { letter, accidental } => format!("{letter}{}", alteration_glyph(accidental.unwrap_or(0))),
        Answer::PitchClass { pc } => SHARP_NAMES[pc.rem_euclid(12) as usize].to_owned(),
        Answer::Midi { midi } => midi_to_name(f64::from(midi), false).replace('#', "♯"),
    }
}

fn describe(card: &Card, answer: &Answer) -> Option<Miss> {
    let said = match *answer {
        Answer::Letter { letter, accidental } => MissAnswer::Letter { letter, accidental: accidental.unwrap_or(0) },
        Answer::Midi { midi } => MissAnswer::Midi { midi },
        Answer::PitchClass { pc } => MissAnswer::PitchClass { pc },
    };
    // A black key played for a card spelled with flats is drawn as a flat.
    let spell = if card_alteration(card) < 0 { -1 } else { 1 };
    describe_miss(card.midi, said, MissOptions { written: Some(card_written(card)), spell: Some(spell) })
}

/// What was played against the right note, how far off it sits, and where the right note is from a landmark.
pub fn wrong_sentences(card: &Card, miss: Option<&Miss>, answer: &Answer) -> Vec<String> {
    let t = t();
    let note = spelled_note_name(card_written(card), card_alteration(card));
    let key_sentence = card.key.map(|key| {
        let letter = card_letter(card);
        let tonic = key_card_tonic(key);
        let vars: [(&str, &dyn std::fmt::Display); 2] = [("letter", &letter), ("key", &tonic)];
        match card_alteration(card) {
            a if a > 0 => t.with("flash-key-sharp", "{{letter}} is sharp in {{key}} major.", &vars),
            a if a < 0 => t.with("flash-key-flat", "{{letter}} is flat in {{key}} major.", &vars),
            _ => t.with("flash-key-natural", "{{letter}} is natural in {{key}} major.", &vars),
        }
        .into_owned()
    });
    let mut out = Vec::new();
    match miss {
        Some(miss) => {
            let said = if miss.letter_only { answer_name(answer) } else { miss.name.clone() };
            let vars: [(&str, &dyn std::fmt::Display); 2] = [("played", &said), ("note", &note)];
            out.push(if matches!(answer, Answer::Midi { .. }) {
                t.with("flash-miss-played", "You played {{played}}, not {{note}}.", &vars).into_owned()
            } else {
                t.with("flash-miss-named", "You named {{played}}, not {{note}}.", &vars).into_owned()
            });
            out.push(key_sentence.unwrap_or_else(|| distance(miss)));
        }
        None => {
            let said = if matches!(answer, Answer::Midi { .. }) { note.clone() } else { spelled_name(card) };
            out.push(t.with("flash-that-was", "That was {{note}}.", &[("note", &said)]).into_owned());
            out.extend(key_sentence);
        }
    }
    let hint = landmark_hint(card.clef, card_written(card));
    out.push(card::landmark_sentence(t, hint, &note));
    out.retain(|s| !s.is_empty());
    out
}

fn distance(miss: &Miss) -> String {
    let t = t();
    let above = miss.direction == MissDirection::Above;
    if miss.direction == MissDirection::Level {
        return t.s("flash-miss-level", "Right line or space, wrong accidental.").to_owned();
    }
    let word = if miss.steps == 7 && miss.same_letter {
        if above {
            t.s("flash-miss-octave-above", "An octave above the right note.")
        } else {
            t.s("flash-miss-octave-below", "An octave below the right note.")
        }
    } else if miss.steps == 1 {
        if above {
            t.s("flash-miss-above-one", "One step above the right note.")
        } else {
            t.s("flash-miss-below-one", "One step below the right note.")
        }
    } else {
        let n = i64::from(miss.steps);
        let text = if above {
            t.count("flash-miss-above", "{{n}} step above the right note.", "{{n}} steps above the right note.", n)
        } else {
            t.count("flash-miss-below", "{{n}} step below the right note.", "{{n}} steps below the right note.", n)
        };
        return text.replace("{{n}}", &n.to_string());
    };
    word.to_owned()
}
