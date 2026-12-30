//! `FretboardView.tsx`: frets 0 to 5 as a grid of buttons, low frets left, the low string at the bottom. The arrow
//! keys move a roving focus.

use kit::{Html, html};

use super::parts::msg;
use super::{Ctx, Msg};
use crate::device::{Command, InstrumentId, Sequence};
use crate::engine::notes::midi_to_name;
use crate::engine::theory::fretboard::{
    FIRST_FRETS, FretPosition, STANDARD_TUNING, STRING_COUNT, fret_midi, string_number,
};
use crate::ui::shell::t;

const TAP_NOTE_MS: f64 = 700.0;
const TAP_ID: u32 = 0x6100;
const GAUGE: [&str; 6] = ["3px", "2.5px", "2px", "1.5px", "1.25px", "1px"];

pub struct Board {
    focus: (i32, i32),
}

impl Default for Board {
    fn default() -> Self {
        Self { focus: (STRING_COUNT - 1, 0) }
    }
}

impl Board {
    /// A tap on a place: it is remembered, and while asking it sounds. Returns the pitch.
    pub fn tap(&mut self, string: u8, fret: u8, sound: InstrumentId, c: &mut Ctx) -> Option<i32> {
        self.focus = (i32::from(string), i32::from(fret));
        let midi = fret_midi(self.focus.0, self.focus.1)?;
        let sequence = Sequence {
            id: TAP_ID,
            notes: vec![midi],
            holds_ms: vec![TAP_NOTE_MS],
            velocity: Some(0.8),
            instrument: Some(sound),
            ..Sequence::default()
        };
        Command::Play(sequence).send(c.cx);
        Some(midi)
    }

    /// The arrow keys, Home and End.
    pub fn arrow(&mut self, way: u8, c: &mut Ctx) {
        let (string, fret) = self.focus;
        self.focus = match way {
            0 => ((string + 1).min(STRING_COUNT - 1), fret),
            1 => ((string - 1).max(0), fret),
            2 => (string, (fret + 1).min(FIRST_FRETS)),
            3 => (string, (fret - 1).max(0)),
            4 => (string, 0),
            _ => (string, FIRST_FRETS),
        };
        c.focus("[data-roving]");
    }

    pub fn key(key: &str) -> Option<Msg> {
        let way = ["ArrowUp", "ArrowDown", "ArrowRight", "ArrowLeft", "Home", "End"].iter().position(|k| *k == key)?;
        Some(Msg::Arrow(way as u8))
    }

    pub fn view(&self, asking: bool, right: &[FretPosition], wrong: Option<(i32, i32)>) -> Html {
        let t = t();
        let open = |string: i32| {
            let name = midi_to_name(f64::from(STANDARD_TUNING[string as usize]), false);
            name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-').to_owned()
        };
        html! {
            div dir="ltr" class="rmm-fret rmm-sheet h-full" data-jelly-zone="playfield" data-key="fret" {
                div role="group" aria-label=(t.s("find-fretboard", "Fretboard, frets 0 to 5")) aria-describedby="rmm-fret-help" class="rmm-fret__grid" {
                    span id="rmm-fret-help" class="sr-only" {
                        (t.s("find-fretboard-help", "Arrow keys move between strings and frets. Enter or Space answers with that place."))
                    }
                    @for fret in [3, 5] {
                        span aria-hidden="true" class="rmm-fret__inlay" style={ "grid-column:" (fret + 2) } {
                            svg viewBox="0 0 10 10" class="h-2.5 w-2.5" { circle cx="5" cy="5" r="4.2" fill="currentColor" {} }
                        }
                    }
                    @for (row, string) in (0..STRING_COUNT).rev().enumerate() {
                        div data-key={ "s" (string) } class="contents" {
                            span aria-hidden="true" class="rmm-fret__name rmm-display" style={ "grid-row:" (row + 1) ";grid-column:1" } { (open(string)) }
                            @for fret in 0..=FIRST_FRETS {
                                @let is_right = right.iter().any(|p| p.string == string && p.fret == fret);
                                @let is_wrong = wrong == Some((string, fret));
                                @let n = string_number(string);
                                @let name = open(string);
                                @let label = if fret == 0 {
                                    t.with("find-cell-open", "String {{n}}, {{name}}, open", &[("n", &n), ("name", &name)])
                                } else {
                                    t.with("find-cell-fret", "String {{n}}, {{name}}, fret {{fret}}", &[("n", &n), ("name", &name), ("fret", &fret)])
                                };
                                @let here = self.focus == (string, fret);
                                button type="button" data-string=(string) data-fret=(fret) tabindex=(if here { "0" } else { "-1" })
                                    data-roving=[here.then_some("")] aria-label=(label) aria-disabled=[(!asking).then_some("true")]
                                    data-do=(msg(Msg::Pick(string as u8, fret as u8))) class="rmm-fret__cell"
                                    style={ "grid-row:" (row + 1) ";grid-column:" (fret + 2) ";--rmm-gauge:" (GAUGE[string as usize]) } {
                                    @if is_right || is_wrong {
                                        svg viewBox="0 0 28 20" aria-hidden="true" class={ "relative h-4 w-5 " (if is_right { "text-app-accent" } else { "text-app-danger" }) } {
                                            ellipse cx="14" cy="10" rx="9.5" ry="6.5" transform="rotate(-20 14 10)"
                                                fill=(if is_right { "currentColor" } else { "none" }) stroke="currentColor" stroke-width="1.6" {}
                                        }
                                    }
                                }
                            }
                        }
                    }
                    @for fret in 1..=FIRST_FRETS {
                        span aria-hidden="true" class="rmm-fret__number" style={ "grid-row:" (STRING_COUNT + 1) ";grid-column:" (fret + 2) } { (fret) }
                    }
                }
            }
        }
    }
}
