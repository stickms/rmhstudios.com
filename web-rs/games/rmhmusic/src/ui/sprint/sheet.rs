//! `StaffCard.tsx`'s `SprintSheet`: the card's box, staff and clef with a prompt's notes on it,
//! one note, a chord on one stem, or a bar with a pencilled "now" mark. The layout is the engine's.

use kit::js::short;
use kit::{Html, html};

use crate::engine::learn::staff_card_layout::{
    Arrangement, CARD_H, CARD_LOW_H, CARD_LOW_MIN_STEP, CARD_MIN_STEP, CARD_W, HEAD_RX, HEAD_RY, SheetLayout,
    SheetNote, flat_path, now_mark_path, sharp_path, sheet_layout, sheet_ledger_line,
};
use crate::engine::sprint::generate::Note;
use crate::engine::theory::clef::{Clef, note_letter};
use crate::engine::theory::key_signatures::Accidental;
use crate::ui::lessons::card::ruling;

/// A written note's name as the sheet spells it: its letter and the accidental printed before it.
pub fn sheet_note_name(n: &Note) -> String {
    let mut out = note_letter(n.written).to_string();
    out.push_str(match n.accidental.signum() {
        1 => "♯",
        -1 => "♭",
        _ => "",
    });
    out
}

#[derive(Clone, Copy, PartialEq)]
pub enum CardState {
    Ask,
    Right,
    Wrong,
}

pub struct Sheet<'a> {
    pub clef: Clef,
    pub notes: &'a [Note],
    pub bar: bool,
    /// A bar: the note to play next.
    pub now: Option<usize>,
    pub state: CardState,
    /// The image's name: while asking it must not give the answer away.
    pub label: &'a str,
    /// The note finder's taller card (guitar, a low voice).
    pub low: bool,
    pub octave_clef: bool,
    /// A wrong answer's notes, drawn `dx` left of the written ones.
    pub played: Option<(&'a [Note], f64)>,
}

fn marks(notes: &[Note]) -> Vec<SheetNote> {
    notes.iter().map(|n| SheetNote { written: n.written, accidental: n.accidental }).collect()
}

fn f(x: f64) -> String {
    short(x)
}

fn heads(layout: &SheetLayout) -> Html {
    html! {
        @for head in &layout.heads {
            ellipse cx=(f(head.x)) cy=(f(head.y)) rx=(f(HEAD_RX)) ry=(f(HEAD_RY))
                transform={ "rotate(-20 " (f(head.x)) " " (f(head.y)) ")" } stroke="none" {}
        }
    }
}

fn ledgers(layout: &SheetLayout) -> Html {
    html! {
        @for (i, line) in layout.ledgers.iter().enumerate() {
            path d=(sheet_ledger_line(*line, i)) stroke-width="1.4" fill="none" {}
        }
    }
}

fn accidentals(layout: &SheetLayout) -> Html {
    html! {
        @for a in &layout.accidentals {
            @if a.kind == Accidental::Sharp {
                path d=(sharp_path(a.x, a.y)) stroke-width="1.2" fill="none" {}
            } @else {
                path d=(flat_path(a.x, a.y)) stroke-width="1.3" fill="none" {}
            }
        }
    }
}

pub fn view(sheet: &Sheet) -> Html {
    let min_step = if sheet.low { CARD_LOW_MIN_STEP } else { CARD_MIN_STEP };
    let arrangement = if sheet.bar { Arrangement::Bar } else { Arrangement::Chord };
    let layout = sheet_layout(sheet.clef, &marks(sheet.notes), arrangement, sheet.now, min_step);
    let answered = sheet.state != CardState::Ask;
    let miss = sheet
        .played
        .filter(|(notes, _)| sheet.state == CardState::Wrong && !notes.is_empty())
        .map(|(notes, dx)| (sheet_layout(sheet.clef, &marks(notes), Arrangement::Chord, None, min_step), dx));
    let ink = if sheet.state == CardState::Right || miss.is_some() {
        "text-app-accent"
    } else if sheet.state == CardState::Wrong {
        "text-app-danger"
    } else {
        "text-app-text"
    };
    let height = if sheet.low { CARD_LOW_H } else { CARD_H };
    let names: Vec<String> = sheet.notes.iter().map(sheet_note_name).collect();
    html! {
        figure class="mx-auto w-full max-w-72 sm:max-w-80" data-key="sheet" {
            svg viewBox={ "0 0 " (f(CARD_W)) " " (f(height)) } role="img" aria-labelledby="rmm-sprint-title" class="block h-auto w-full text-app-text" {
                title id="rmm-sprint-title" { (sheet.label) }
                (ruling(sheet.clef, sheet.octave_clef))
                g class=(ink) stroke="currentColor" fill="currentColor" stroke-linecap="round" {
                    (ledgers(&layout))
                    @for stem in &layout.stems {
                        line x1=(f(stem.x)) x2=(f(stem.x)) y1=(f(stem.y1)) y2=(f(stem.y2)) stroke-width="1.3" {}
                    }
                    (heads(&layout))
                    (accidentals(&layout))
                }
                // What the learner played, in red pencil: no stem, so two columns never read as one chord.
                @if let Some((miss, dx)) = &miss {
                    g class="text-app-danger" transform={ "translate(" (f(*dx)) " 0)" } stroke="currentColor" fill="currentColor"
                        stroke-linecap="round" data-played-notes="" {
                        (ledgers(miss))
                        (heads(miss))
                        (accidentals(miss))
                    }
                }
                g fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.4" {
                    @if let Some((x, y)) = layout.now && !answered { path d=(now_mark_path(x, y)) {} }
                    @if sheet.state == CardState::Right {
                        path class="text-app-accent" d="M 180 12 L 184.5 17 L 193 5.5" {}
                    } @else if sheet.state == CardState::Wrong {
                        path class="text-app-danger" d="M 181 6 L 192 17 M 192.5 6.5 L 180.5 16.5" {}
                    }
                }
            }
            figcaption aria-hidden="true" dir="ltr" class={ "rmm-display h-9 text-center text-[1.75rem] leading-9 " (ink) } {
                @if answered { (names.join(" ")) }
            }
        }
    }
}
