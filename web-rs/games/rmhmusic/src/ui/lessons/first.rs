//! `FirstNoteLesson.tsx`: play any note, on the staff it appears on; the first one is the lesson.

use kit::js::short;
use kit::{Html, html};

use super::card::ruling;
use super::parts;
use super::{Activity, Ctx, Msg, ViewCtx};
use crate::device::{Command, NoteEvent, Source};
use crate::engine::learn::live_staff_layout::{NOTE_X, TOP, VIEW_H, VIEW_W, live_staff_layout};
use crate::engine::learn::staff_card_layout::{CARD_TOP, CARD_W};
use crate::engine::machines::CompleteOutcome;
use crate::engine::machines::first_note::{Effect, Event, State};
use crate::engine::notes::midi_to_name;
use crate::engine::theory::clef::Clef;
use crate::ui::keyboard::Keys as Piano;
use crate::ui::learner::Input;
use crate::ui::shell::t;

pub struct First {
    state: State,
    /// A singer's staff, and whether it reads with the small 8.
    pub clef: Clef,
    pub octave: bool,
    pub return_to: String,
}

impl First {
    pub fn new(clef: Clef, octave: bool, return_to: String) -> Self {
        Self { state: State::default(), clef, octave, return_to }
    }

    fn step(&mut self, event: Event, c: &mut Ctx) {
        for effect in self.state.step(event) {
            match effect {
                Effect::ReleaseMic => Command::Stop(Source::Mic).send(c.cx),
                Effect::Complete { attempt } => c.save(attempt, 100.0, 3),
            }
        }
    }

    fn staff(&self, midi: Option<i32>, announce: bool) -> Html {
        let t = t();
        let name = midi.map(|m| midi_to_name(f64::from(m), false));
        // A tenor's notes are written an octave above where they sound.
        let fit = midi.map(|m| live_staff_layout(if self.octave { m + 12 } else { m }, self.clef));
        let label = match &name {
            Some(name) => t.with("staff-last-note", "Last note: {{note}}", &[("note", name)]).into_owned(),
            None => t.s("staff-empty", "Staff: no note played yet").to_owned(),
        };
        let view_box = format!("0 0 {} {}", short(VIEW_W), short(VIEW_H));
        let shift = format!("translate(0 {})", short(TOP - CARD_TOP));
        html! {
            figure class="mx-auto w-full max-w-64 pt-2" {
                svg viewBox=(view_box) role="img" aria-labelledby="rmm-live-title" class="block h-auto w-full text-app-text" {
                    title id="rmm-live-title" { (label) }
                    // The cards' staff and clef, moved down to this staff's place.
                    g transform=(shift) data-width=(short(CARD_W)) { (ruling(self.clef, self.octave)) }
                    @if let Some(fit) = &fit {
                        g class="text-app-accent" stroke="currentColor" fill="currentColor" {
                            @for y in &fit.ledger_ys {
                                line x1=(short(NOTE_X - 12.0)) x2=(short(NOTE_X + 12.0)) y1=(short(*y)) y2=(short(*y)) stroke-width="1.4" {}
                            }
                            ellipse cx=(short(NOTE_X)) cy=(short(fit.note_y)) rx="6.6" ry="4.6"
                                transform={ "rotate(-20 " (short(NOTE_X)) " " (short(fit.note_y)) ")" } stroke="none" {}
                            @if fit.sharp {
                                g stroke-width="1.4" transform={ "translate(" (short(NOTE_X - 17.0)) " " (short(fit.note_y)) ")" } {
                                    line x1="-2" x2="-2" y1="-9" y2="10" {}
                                    line x1="2.5" x2="2.5" y1="-10" y2="9" {}
                                    line x1="-5.5" x2="6" y1="-1.5" y2="-4.5" stroke-width="2.4" {}
                                    line x1="-5.5" x2="6" y1="4.5" y2="1.5" stroke-width="2.4" {}
                                }
                            }
                            @if let Some(sign) = &fit.label {
                                text x=(short(sign.x)) y=(short(sign.y)) stroke="none" font-size="11" class="rmm-display" { (sign.text) }
                            }
                        }
                    }
                }
                figcaption aria-hidden="true" class="min-h-9 text-center font-(family-name:--app-font-mono) text-2xl font-bold text-app-accent" {
                    @if let Some(name) = &name { (name) }
                }
                @if announce { p class="sr-only" aria-live="polite" { @if name.is_some() { (label) } } }
            }
        }
    }
}

impl Activity for First {
    fn update(&mut self, m: Msg, c: &mut Ctx) {
        if matches!(m, Msg::Retry) {
            self.step(Event::Retry, c);
        }
    }

    fn note(&mut self, note: NoteEvent, c: &mut Ctx) {
        if note.on && !c.paused {
            self.step(Event::Note { midi: note.midi }, c);
        }
    }

    fn answered(&mut self, attempt: u32, outcome: CompleteOutcome, c: &mut Ctx) {
        self.step(Event::Answered { attempt, outcome }, c);
    }

    fn view(&self, c: &ViewCtx) -> Html {
        let t = t();
        let (played, ended, key) = match self.state {
            State::Listening => (None, None, "listening"),
            State::Saving { midi, .. } => (Some(midi), Some(parts::Ended::Saving), "saving"),
            State::Saved { midi } => (Some(midi), Some(parts::Ended::Saved), "saved"),
            State::Failed { midi, .. } => (Some(midi), Some(parts::Ended::Failed), "failed"),
            State::SignedOut { midi } => (Some(midi), Some(parts::Ended::SignedOut), "signed-out"),
        };
        let title = match self.state {
            State::Listening => t.s("first-note-instruction", "Play any note"),
            State::Saved { .. } | State::Saving { .. } => t.s("lesson-complete", "Lesson complete"),
            _ => t.s("lesson-not-saved", "Not saved yet"),
        };
        let line = match played {
            Some(midi) => {
                let note = midi_to_name(f64::from(midi), false);
                t.with("first-note-played", "You played {{note}}.", &[("note", &note)]).into_owned()
            }
            None => match c.input {
                Input::Keys => {
                    t.s("first-note-hint-keys", "Press A, S, D, F, G, H, J or K on your computer keyboard. A is C4.")
                }
                Input::Midi => t.s("first-note-hint-midi", "Press any key on your MIDI controller."),
                Input::Mic => {
                    t.s("first-note-hint-mic", "Play one note on your instrument, or sing one, near the microphone.")
                }
                Input::Screen => t.s("first-note-hint-screen", "Tap any key on the piano below."),
            }
            .to_owned(),
        };
        html! {
            div class="space-y-4" data-key="first" {
                section class="rmm-sheet space-y-2 p-5 text-center sm:p-6" {
                    h2 class="rmm-display min-h-8 text-2xl leading-8 text-app-text" { span data-key=(key) { (title) } }
                    p class="min-h-15 text-sm leading-5 text-app-text-muted" { span data-key=(key) { (line) } }
                    (self.staff(played, ended.is_none()))
                }
                div class="rmm-input-region" {
                    @if let Some(kind) = ended {
                        (parts::result(kind, Some(3), &self.return_to, ""))
                    } @else if matches!(c.input, Input::Mic | Input::Midi) {
                        (crate::ui::input::device_region(c.shared, c.input))
                    } @else {
                        (Piano::view(&c.shared.keys, c.shared, "-mx-2 max-[332px]:-mx-3.5 sm:mx-0"))
                    }
                }
            }
        }
    }
}
