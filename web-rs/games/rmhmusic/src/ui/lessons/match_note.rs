//! `MatchNoteLesson.tsx`: ten notes on the staff, each played or sung with up to three tries, and may be heard first.
//! The microphone is not believed while the page itself is sounding (`echo-window.ts`).

use kit::{Html, html};

use super::card::{self, Look, STAFF_BOX, View};
use super::parts::{self, Sheet, msg};
use super::{Activity, Ctx, Msg, ViewCtx, device_line};
use crate::device::{Command, Event, InstrumentId, NoteEvent, Sequence, SoundStatus, Source, release_ms};
use crate::engine::content::decks::Card;
use crate::engine::input::echo_window::EchoGuard;
use crate::engine::learn::schemas::VoiceRange;
use crate::engine::machines::CompleteOutcome;
use crate::engine::machines::match_note::{Effect, Event as Act, HEAR_MS, Played, State, TRIES, Target, hint_schedule};
use crate::engine::notes::midi_to_name;
use crate::engine::scoring::pitch::{PitchVerdictKind, PlayedPitch, pitch_verdict};
use crate::engine::scoring::stars::stars_for;
use crate::engine::theory::clef::Clef;
use crate::engine::theory::fretboard::written_midi;
use crate::engine::voice::{StaffCardRange, staff_card_range, voice_staff};
use crate::ui::Msg as App;
use crate::ui::keyboard::Keys as Piano;
use crate::ui::learner::{Input, Instrument};
use crate::ui::shell::t;

/// The id of the hint that sounds.
const HINT_ID: u32 = 0x6001;

pub struct Match {
    state: State,
    instrument: Instrument,
    range: VoiceRange,
    sound: InstrumentId,
    return_to: String,
    guard: EchoGuard,
    /// The hint waits for sound to wake.
    waking: Option<Act>,
    blocked: bool,
    /// Moved on by Next or Retry: only then is a new target announced.
    announce: bool,
    /// The target on screen, or once the session is over the last one, and whether it was matched.
    last: Option<(Target, bool)>,
    auto_for: Option<usize>,
    wake: u32,
}

impl Match {
    pub fn new(
        cards: Vec<Target>,
        instrument: Instrument,
        range: VoiceRange,
        sound: InstrumentId,
        return_to: String,
    ) -> Self {
        Self {
            state: State::new(cards),
            instrument,
            range,
            sound,
            return_to,
            guard: EchoGuard::default(),
            waking: None,
            blocked: false,
            announce: false,
            last: None,
            auto_for: None,
            wake: 0,
        }
    }

    fn index(&self) -> Option<usize> {
        match self.state {
            State::Asking { index, .. } | State::Feedback { index, .. } => Some(index),
            _ => None,
        }
    }

    fn target(&self) -> Option<&Target> {
        match &self.state {
            State::Asking { cards, index, .. } | State::Feedback { cards, index, .. } => cards.get(*index),
            _ => self.last.as_ref().map(|l| &l.0),
        }
    }

    fn step(&mut self, event: Act, c: &mut Ctx) {
        for effect in self.state.step(event) {
            match effect {
                Effect::Play { midi, from } => {
                    let (notes, length) = hint_schedule(midi, from);
                    self.guard.hint(c.cx.now, length);
                    let sequence = Sequence {
                        id: HINT_ID,
                        notes: notes.iter().map(|n| n.0).collect(),
                        gaps_ms: notes.windows(2).map(|w| w[1].1 - w[0].1).collect(),
                        holds_ms: if notes.len() > 1 { vec![notes[1].1, HEAR_MS] } else { vec![HEAR_MS] },
                        instrument: Some(self.sound),
                        ..Sequence::default()
                    };
                    Command::Play(sequence).send(c.cx);
                }
                Effect::Complete { attempt, score, stars } => c.save(attempt, score, stars),
            }
        }
    }

    /// Hear it: sounds at once, or wakes sound first.
    fn hear(&mut self, ask: Act, c: &mut Ctx) {
        if c.paused {
            return;
        }
        self.blocked = false;
        match c.shared.devices.sound {
            SoundStatus::Ready => self.step(ask, c),
            SoundStatus::Asleep => {
                self.waking = Some(ask);
                Command::Wake.send(c.cx);
            }
            SoundStatus::Loading | SoundStatus::None => {}
        }
    }

    fn deliver(&mut self, note: NoteEvent, c: &mut Ctx) {
        if c.paused {
            return;
        }
        let cents = note.cents.filter(|_| note.source == Source::Mic);
        let answer = Played { on: note.on, midi: note.midi, cents, time: note.time };
        self.step(Act::Answer { answer }, c);
        if let State::Feedback { .. } = self.state {
            c.focus("[data-next]");
        }
    }

    /// A dropped note that goes on sounding is played after all.
    fn arm(&mut self, c: &mut Ctx) {
        if let Some(wait) = self.guard.wait_ms(c.cx.now) {
            self.wake += 1;
            c.cx.later(wait + 1.0, App::Lessons(Msg::Tick(self.wake)));
        }
    }

    fn auto(&mut self, c: &mut Ctx) {
        let unheard = matches!(self.state, State::Asking { heard: Some(false), .. });
        if unheard && !c.paused && c.shared.devices.sound == SoundStatus::Ready && self.auto_for != self.index() {
            self.auto_for = self.index();
            self.hear(Act::Hear, c);
        }
    }

    fn try_line(&self, played: PlayedPitch, left: usize) -> String {
        let t = t();
        let Some(target) = self.target() else { return String::new() };
        let verdict = pitch_verdict(f64::from(target.midi), played);
        let note = midi_to_name(verdict.heard, false);
        let two = left > 1;
        use PitchVerdictKind as K;
        let (key, english) = match (verdict.kind, two) {
            (K::SpotOn, _) => return t.s("match-spot-on", "Spot on.").to_owned(),
            (K::ALittleFlat, true) => ("match-try-little-flat-two", "Close: a little flat. Two tries left."),
            (K::ALittleFlat, false) => ("match-try-little-flat-one", "Close: a little flat. One try left."),
            (K::ALittleSharp, true) => ("match-try-little-sharp-two", "Close: a little sharp. Two tries left."),
            (K::ALittleSharp, false) => ("match-try-little-sharp-one", "Close: a little sharp. One try left."),
            (K::Flat, true) => ("match-try-flat-two", "Quite flat: bring it up. Two tries left."),
            (K::Flat, false) => ("match-try-flat-one", "Quite flat: bring it up. One try left."),
            (K::Sharp, true) => ("match-try-sharp-two", "Quite sharp: bring it down. Two tries left."),
            (K::Sharp, false) => ("match-try-sharp-one", "Quite sharp: bring it down. One try left."),
            (K::Octave, true) => ("match-try-octave-two", "Wrong octave: that was {{note}}. Two tries left."),
            (K::Octave, false) => ("match-try-octave-one", "Wrong octave: that was {{note}}. One try left."),
            (K::Wrong, true) => ("match-try-wrong-two", "Not quite: that was {{note}}. Two tries left."),
            (K::Wrong, false) => ("match-try-wrong-one", "Not quite: that was {{note}}. One try left."),
        };
        t.with(key, english, &[("note", &note)]).into_owned()
    }

    fn sing_line(&self, interval: Option<&str>, note: &str) -> String {
        let t = t();
        let (key, english) = match interval {
            Some("second") => ("sing-interval-second", "Sing a second above {{note}}."),
            Some("third") => ("sing-interval-third", "Sing a third above {{note}}."),
            Some("fifth") => ("sing-interval-fifth", "Sing a fifth above {{note}}."),
            Some("octave") => ("sing-interval-octave", "Sing an octave above {{note}}."),
            _ => ("sing-interval-other", "Hear it, then sing the second note above {{note}}."),
        };
        t.with(key, english, &[("note", &note)]).into_owned()
    }

    fn staff(&self, name: &str, target: &Target, low: bool) -> Html {
        let t = t();
        let shown = target.from.unwrap_or(target.midi);
        let guitar = self.instrument == Instrument::Guitar;
        let singer = self.instrument == Instrument::Voice;
        let (clef, midi) = match self.instrument {
            Instrument::Voice => {
                let staff = voice_staff(shown, self.range);
                (staff.clef, staff.midi)
            }
            Instrument::Guitar => (Clef::Treble, written_midi(shown)),
            Instrument::Piano => (if shown < 60 { Clef::Bass } else { Clef::Treble }, shown),
        };
        let octave = guitar || (singer && self.range == VoiceRange::Tenor);
        let written = midi_to_name(f64::from(midi), false);
        let label = if octave {
            t.with(
                "find-staff-guitar",
                "{{note}}, written as {{written}} on the treble staff",
                &[("note", &name), ("written", &written)],
            )
        } else if clef == Clef::Bass {
            t.with("flash-card-named-bass", "{{note}} on the bass staff", &[("note", &name)])
        } else {
            t.with("flash-card-named-treble", "{{note}} on the treble staff", &[("note", &name)])
        }
        .into_owned();
        let drawn = Card::natural(format!("{}:{}", target.from.unwrap_or(0), target.midi), clef, midi);
        let look = match &self.state {
            State::Asking { .. } => Look::Ask,
            State::Feedback { right: true, .. } => Look::Right,
            State::Feedback { .. } => Look::Wrong,
            _ if self.last.as_ref().is_some_and(|l| l.1) => Look::Right,
            _ => Look::Wrong,
        };
        let mut view = View::of(&drawn, look);
        view.octave_clef = octave;
        view.low = low;
        view.caption = Some(name);
        view.label = Some(label);
        card::card(view)
    }
}

impl Activity for Match {
    fn start(&mut self, c: &mut Ctx) {
        self.auto(c);
    }

    fn update(&mut self, m: Msg, c: &mut Ctx) {
        match m {
            Msg::Hear => self.hear(Act::Hear, c),
            Msg::HearAnswer => self.hear(Act::HearAnswer, c),
            Msg::Next => {
                if let State::Feedback { cards, index, right, .. } = &self.state {
                    self.last = Some((cards[*index].clone(), *right));
                    self.announce = true;
                    Command::Cancel(HINT_ID).send(c.cx);
                    self.guard.hint_stopped(c.cx.now);
                    self.guard.forget_pending();
                    self.step(Act::Next, c);
                    c.focus(".rmm-keys__bed button:not([tabindex=\"-1\"])");
                    self.auto(c);
                }
            }
            Msg::Retry => {
                self.announce = true;
                self.step(Act::Retry, c);
            }
            Msg::Tick(wake) if wake == self.wake => {
                if let Some(note) = self.guard.take_replay(c.cx.now) {
                    self.deliver(note, c);
                } else {
                    self.arm(c);
                }
            }
            _ => {}
        }
    }

    fn note(&mut self, note: NoteEvent, c: &mut Ctx) {
        let admitted = self.guard.admit(&note, release_ms(Some(self.sound)));
        self.arm(c);
        if admitted && note.on {
            self.deliver(note, c);
        }
    }

    fn device(&mut self, event: &Event, c: &mut Ctx) {
        if let Event::Sound { status, .. } = *event {
            if status == SoundStatus::Ready
                && let Some(ask) = self.waking.take()
            {
                self.step(ask, c);
            } else if status == SoundStatus::Asleep && self.waking.take().is_some() {
                self.blocked = true;
            }
            self.auto(c);
        }
    }

    fn answered(&mut self, attempt: u32, outcome: CompleteOutcome, c: &mut Ctx) {
        self.step(Act::Answered { attempt, outcome }, c);
    }

    fn view(&self, c: &ViewCtx) -> Html {
        let t = t();
        let singer = self.instrument == Instrument::Voice;
        let low = singer && staff_card_range(self.range) == StaffCardRange::Low;
        let in_session = self.index().is_some();
        let target = self.target();
        let shown = target.map(|x| x.from.unwrap_or(x.midi));
        let name = shown.map_or_else(String::new, |m| midi_to_name(f64::from(m), false));
        let interval = target.and_then(|x| x.from.map(|_| x.interval.as_deref()));
        let title = match &self.state {
            State::Asking { cards, index, .. } | State::Feedback { cards, index, .. } => t
                .with("match-count", "Note {{n}} of {{total}}", &[("n", &(index + 1)), ("total", &cards.len())])
                .into_owned(),
            State::Saved { .. } | State::Saving { .. } => t.s("lesson-complete", "Lesson complete").to_owned(),
            _ => t.s("lesson-not-saved", "Not saved yet").to_owned(),
        };
        let mut heard = None;
        let (mut line, line_key) = match &self.state {
            State::Asking { tries, heard: first, index, .. } => match tries.last() {
                None => {
                    let line = if *first == Some(false) {
                        t.s("sing-interval-hear-first", "Tap Hear it for the first note, then sing.").to_owned()
                    } else if let Some(interval) = interval {
                        self.sing_line(interval, &name)
                    } else if singer {
                        t.s("match-hint-sing", "Sing the note you see.").to_owned()
                    } else if c.input == Input::Screen {
                        t.s("match-hint-screen", "Play the note you see on the keys below.").to_owned()
                    } else {
                        t.s("match-hint", "Play the note you see.").to_owned()
                    };
                    (line, "hint".to_owned())
                }
                Some(last) => {
                    let played = PlayedPitch { midi: f64::from(last.midi), cents: last.cents };
                    (self.try_line(played, TRIES - tries.len()), format!("try-{index}-{}", tries.len()))
                }
            },
            State::Feedback { index, right, best, answer, .. } => {
                if let Some(target) = target {
                    let played = PlayedPitch { midi: f64::from(answer.midi), cents: answer.cents };
                    heard = Some(pitch_verdict(f64::from(target.midi), played).heard as i32);
                }
                let line = if *right {
                    t.s("match-spot-on", "Spot on.")
                } else if *best > 0.0 {
                    t.s("match-out-close", "Out of tries, but your best was close.")
                } else {
                    t.s("match-out", "Out of tries: hear it, then go on.")
                };
                (line.to_owned(), format!("fb-{index}"))
            }
            State::Saving { correct, total, .. }
            | State::Saved { correct, total, .. }
            | State::Failed { correct, total, .. }
            | State::SignedOut { correct, total, .. } => (
                t.count(
                    "match-score",
                    "You matched {{correct}} of {{total}} note.",
                    "You matched {{correct}} of {{total}} notes.",
                    i64::from(*total),
                )
                .replace("{{correct}}", &correct.to_string())
                .replace("{{total}}", &total.to_string()),
                "score".to_owned(),
            ),
        };
        let sound_line = if self.blocked {
            Some(t.s("match-sound-blocked", "Sound didn't start. Tap Hear it again."))
        } else if c.shared.devices.sound == SoundStatus::None {
            Some(t.s("match-sound-none", "This browser can't play sound."))
        } else if c.shared.devices.sound == SoundStatus::Loading && matches!(self.state, State::Asking { .. }) {
            Some(t.s("ear-sound-loading", "Loading sound…"))
        } else {
            None
        };
        if let Some(words) = sound_line {
            line = words.to_owned();
        }
        let said = match &self.state {
            State::Asking { tries, .. } if tries.is_empty() && sound_line.is_none() => {
                if !self.announce {
                    Vec::new()
                } else if let Some(interval) = interval {
                    vec![title.clone(), self.sing_line(interval, &name)]
                } else {
                    vec![title.clone(), name.clone()]
                }
            }
            _ => vec![line.clone()],
        };
        let question = match target {
            Some(target) => self.staff(&name, target, low),
            None => html! { div aria-hidden="true" class=(STAFF_BOX) { div class="aspect-[200/102] w-full" {} } },
        };
        let missed = interval.is_some()
            && match &self.state {
                State::Asking { tries, .. } => !tries.is_empty(),
                State::Feedback { right, .. } => !*right,
                _ => false,
            };
        let link = "inline-flex min-h-11 items-center gap-2 rounded-app-sm text-sm font-medium text-app-accent underline decoration-1 underline-offset-4 transition-colors hover:text-app-accent-hover";
        let question = html! {
            (question)
            div class={ "flex h-11 items-center justify-center gap-6" (if in_session { "" } else { " invisible" }) } inert[!in_session] {
                button type="button" data-do=(msg(Msg::Hear)) class=(link) { (t.s("match-hear", "Hear it")) }
                @if missed {
                    button type="button" data-do=(msg(Msg::HearAnswer)) class=(link) { (t.s("sing-interval-hear-answer", "Hear the answer")) }
                }
            }
        };
        let feedback = matches!(self.state, State::Feedback { .. });
        let line = [line];
        let ended = match self.state {
            State::Saving { score, .. } => Some((parts::Ended::Saving, stars_for(score))),
            State::Saved { stars, .. } => Some((parts::Ended::Saved, stars)),
            State::Failed { score, .. } => Some((parts::Ended::Failed, stars_for(score))),
            State::SignedOut { score, .. } => Some((parts::Ended::SignedOut, stars_for(score))),
            _ => None,
        };
        let right_key = target.filter(|_| feedback).map(|x| x.midi);
        let wrong_key = match self.state {
            State::Feedback { right: false, .. } => heard,
            _ => None,
        };
        html! {
            div class="rmm-match space-y-4" data-key="match" {
                (parts::sheet(Sheet {
                    title: &title,
                    title_key: self.index().map_or_else(|| "over".to_owned(), |i| format!("card-{i}")),
                    question,
                    line: &line,
                    line_key,
                    said: &said,
                    feedback,
                    retry: false,
                }))
                div class="rmm-match__answers" {
                    @if let Some((kind, stars)) = ended {
                        (parts::result(kind, Some(stars), &self.return_to, "flex-1"))
                    } @else {
                        div class="rmm-input-region" { (Piano::view_marked(&c.shared.keys, c.shared, "", right_key, wrong_key, false)) }
                        (device_line(c))
                    }
                }
            }
        }
    }
}
