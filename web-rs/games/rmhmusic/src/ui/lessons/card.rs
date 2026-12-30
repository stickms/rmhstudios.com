//! `StaffCard.tsx`: one note on a hand-ruled staff, treble, bass or grand, with its key signature, and after a wrong
//! answer the note that was played beside it.

use kit::js::short;
use kit::{Html, T, html, use_t};

use crate::engine::content::decks::Card;
use crate::engine::content::spelling::{
    card_alteration, card_written, is_spelled_card, key_card_tonic, spelled_name, spelled_name_words,
};
use crate::engine::learn::grand_staff_layout::{
    GRAND_BAR, GRAND_BASS_DY, GRAND_BRACE_PATH, GRAND_H, GRAND_VIEW_X, GRAND_W, Side, StaffSpot, grand_staff_layout,
    staff_spot,
};
use crate::engine::learn::landmarks::{Direction, LandmarkHint, LandmarkId};
use crate::engine::learn::staff_card_layout::{
    CARD_ACC_X, CARD_H, CARD_LOW_H, CARD_LOW_MIN_STEP, CARD_MIN_STEP, CARD_NOTE_X, CARD_TOP, CARD_W, HEAD_RX, HEAD_RY,
    Stem, card_layout, clef_glyph, flat_path, key_signature_layout, ledger_line, ruled_line, sharp_path,
};
use crate::engine::notes::midi_to_name;
use crate::engine::theory::clef::{Clef, note_letter};
use crate::engine::theory::key_signatures::Accidental;
use crate::ui::shell::t;

/// How far left of the right note the played one sits.
const PLAYED_DX: f64 = 28.0;

pub const STAFF_BOX: &str = "mx-auto w-full max-w-72 sm:max-w-80";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Ask,
    Right,
    Wrong,
}

/// A wrong answer as the card draws it.
#[derive(Clone, Copy)]
pub struct Played {
    pub midi: i32,
    pub written: i32,
    pub accidental: i32,
}

/// The card's place for a note: ledger lines, height and stem.
pub struct Place {
    pub step: i32,
    pub note_y: f64,
    pub ledger_ys: Vec<f64>,
    pub stem: Stem,
}

fn place(card: &Card, midi: i32, low: bool, grand: bool) -> Place {
    if grand {
        let l = grand_staff_layout(card.clef, midi);
        Place { step: l.step, note_y: l.note_y, ledger_ys: l.ledger_ys, stem: l.stem }
    } else {
        let l = card_layout(card.clef, midi, if low { CARD_LOW_MIN_STEP } else { CARD_MIN_STEP });
        Place { step: l.step, note_y: l.note_y, ledger_ys: l.ledger_ys, stem: l.stem }
    }
}

/// The five ruled lines, the bar lines and the clef.
pub fn ruling(clef: Clef, octave_clef: bool) -> Html {
    let right = CARD_W - 4.0;
    let glyph = clef_glyph(clef);
    html! {
        g fill="none" stroke="currentColor" stroke-width="1" stroke-linecap="round" opacity="0.6" {
            @for i in 0..5 { path d=(ruled_line(i, 4.0, right)) {} }
            path d={ "M 4.2 " (short(CARD_TOP - 0.3)) " L 3.8 " (short(CARD_TOP + 40.3)) } {}
            path d={ "M " (short(right + 0.2)) " " (short(CARD_TOP + 0.2)) " L " (short(right - 0.2)) " " (short(CARD_TOP + 40.0)) } {}
        }
        g fill="currentColor" {
            path d=(glyph.path) {}
            @for d in &glyph.dots { circle cx=(short(d.cx)) cy=(short(d.cy)) r=(short(d.r)) {} }
            @if octave_clef && clef == Clef::Treble {
                text x="19.5" y="101" text-anchor="middle" direction="ltr" font-size="10" class="rmm-display" stroke="none" { "8" }
            }
        }
    }
}

pub fn grand_ruling() -> Html {
    html! {
        (ruling(Clef::Treble, false))
        g transform={ "translate(0 " (short(GRAND_BASS_DY)) ")" } { (ruling(Clef::Bass, false)) }
        g fill="none" stroke="currentColor" stroke-width="1" stroke-linecap="round" opacity="0.6" {
            path d={ "M " (short(GRAND_BAR.0)) " " (short(GRAND_BAR.1)) " L " (short(GRAND_BAR.0)) " " (short(GRAND_BAR.2)) } {}
        }
        path d=(GRAND_BRACE_PATH.as_str()) fill="currentColor" stroke="none" data-grand-brace="" {}
    }
}

fn accidental_path(sharp: bool, x: f64, y: f64) -> Html {
    let d = if sharp { sharp_path(x, y) } else { flat_path(x, y) };
    html! { path d=(d) stroke-width=(if sharp { "1.2" } else { "1.3" }) fill="none" {} }
}

fn head(x: f64, y: f64) -> Html {
    html! {
        ellipse cx=(short(x)) cy=(short(y)) rx=(short(HEAD_RX)) ry=(short(HEAD_RY))
            transform={ "rotate(-20 " (short(x)) " " (short(y)) ")" } stroke="none" {}
    }
}

/// `staff-spot-text.ts`: a note's place on a staff, said ("Bass staff, second line"), or with its name.
pub fn spot(clef: Clef, step: i32, grand: bool, note: Option<&str>) -> String {
    let t = use_t("bass-clef");
    let staff = if clef == Clef::Bass { t.s("staff-bass", "Bass staff") } else { t.s("staff-treble", "Treble staff") };
    let spot = spot_name(staff_spot(step));
    let note = note.unwrap_or("");
    let vars: [(&str, &dyn std::fmt::Display); 3] = [("note", &note), ("staff", &staff), ("spot", &spot)];
    match (grand, note.is_empty()) {
        (true, true) => t.with("place-grand", "Grand staff, {{staff}}, {{spot}}", &vars),
        (false, true) => t.with("place", "{{staff}}, {{spot}}", &vars),
        (true, false) => t.with("named-grand", "{{note}}, grand staff, {{staff}}, {{spot}}", &vars),
        (false, false) => t.with("named", "{{note}}, {{staff}}, {{spot}}", &vars),
    }
    .into_owned()
}

fn spot_name(spot: StaffSpot) -> &'static str {
    let t = use_t("bass-clef");
    match spot {
        StaffSpot::Line { n: 1 } => t.s("spot-line-1", "first line"),
        StaffSpot::Line { n: 2 } => t.s("spot-line-2", "second line"),
        StaffSpot::Line { n: 3 } => t.s("spot-line-3", "third line"),
        StaffSpot::Line { n: 4 } => t.s("spot-line-4", "fourth line"),
        StaffSpot::Line { .. } => t.s("spot-line-5", "fifth line"),
        StaffSpot::Space { n: 1 } => t.s("spot-space-1", "first space"),
        StaffSpot::Space { n: 2 } => t.s("spot-space-2", "second space"),
        StaffSpot::Space { n: 3 } => t.s("spot-space-3", "third space"),
        StaffSpot::Space { .. } => t.s("spot-space-4", "fourth space"),
        StaffSpot::LedgerLine { side: Side::Below, n: 1 } => {
            t.s("spot-ledger-below-1", "first ledger line below the staff")
        }
        StaffSpot::LedgerLine { side: Side::Below, .. } => {
            t.s("spot-ledger-below-2", "second ledger line below the staff")
        }
        StaffSpot::LedgerLine { n: 1, .. } => t.s("spot-ledger-above-1", "first ledger line above the staff"),
        StaffSpot::LedgerLine { .. } => t.s("spot-ledger-above-2", "second ledger line above the staff"),
        StaffSpot::LedgerSpace { side: Side::Below, n: 1 } => {
            t.s("spot-ledger-space-below-1", "space just below the staff")
        }
        StaffSpot::LedgerSpace { side: Side::Below, .. } => {
            t.s("spot-ledger-space-below-2", "space between the two ledger lines below the staff")
        }
        StaffSpot::LedgerSpace { n: 1, .. } => t.s("spot-ledger-space-above-1", "space just above the staff"),
        StaffSpot::LedgerSpace { .. } => {
            t.s("spot-ledger-space-above-2", "space between the two ledger lines above the staff")
        }
    }
}

pub struct View<'a> {
    pub card: &'a Card,
    pub look: Look,
    /// The deck reads with the treble clef's small 8.
    pub octave_clef: bool,
    /// The low card: three ledger lines under the treble staff.
    pub low: bool,
    pub grand: bool,
    pub played: Option<Played>,
    /// Written beside the note (the note finder's target), in place of the answer line.
    pub caption: Option<&'a str>,
    /// The image's name, instead of the flashcard's.
    pub label: Option<String>,
    /// Say where a bass staff note sits.
    pub announce_place: bool,
}

impl<'a> View<'a> {
    pub fn of(card: &'a Card, look: Look) -> Self {
        Self {
            card,
            look,
            octave_clef: false,
            low: false,
            grand: false,
            played: None,
            caption: None,
            label: None,
            announce_place: false,
        }
    }
}

fn label_of(v: &View, miss: Option<&str>, step: i32, grand: bool) -> String {
    let t = t();
    let card = v.card;
    let spelled = is_spelled_card(card);
    let answered = v.look != Look::Ask;
    let name = if spelled {
        let words = spelled_name_words(card, t.s("flash-word-sharp", "sharp"), t.s("flash-word-flat", "flat"));
        format!("{words} {}", card_written(card).div_euclid(12) - 1)
    } else {
        midi_to_name(f64::from(card.midi), false)
    };
    let key = card.key.map(key_card_tonic);
    let bass = card.clef == Clef::Bass;
    let positional = grand || (v.announce_place && bass && !spelled && key.is_none());
    if v.label.is_none() && miss.is_none() && positional {
        return spot(card.clef, step, grand, answered.then_some(name.as_str()));
    }
    if let Some(label) = &v.label {
        return label.clone();
    }
    let note: &dyn std::fmt::Display = &name;
    if let Some(played) = miss {
        let (key, english) = if bass {
            ("flash-card-miss-bass", "{{note}} on the bass staff; you played {{played}}")
        } else {
            ("flash-card-miss-treble", "{{note}} on the treble staff; you played {{played}}")
        };
        return t.with(key, english, &[("note", note), ("played", &played)]).into_owned();
    }
    if answered {
        return match (&key, bass) {
            (Some(k), true) => t.with(
                "flash-card-named-key-bass",
                "{{note}} on the bass staff, in {{key}} major",
                &[("note", note), ("key", k)],
            ),
            (Some(k), false) => t.with(
                "flash-card-named-key-treble",
                "{{note}} on the treble staff, in {{key}} major",
                &[("note", note), ("key", k)],
            ),
            (None, true) => t.with("flash-card-named-bass", "{{note}} on the bass staff", &[("note", note)]),
            (None, false) => t.with("flash-card-named-treble", "{{note}} on the treble staff", &[("note", note)]),
        }
        .into_owned();
    }
    match (&key, card.accidental.is_some(), bass) {
        (Some(k), _, true) => {
            t.with("flash-card-ask-key-bass", "A note on the bass staff, in {{key}} major", &[("key", k)]).into_owned()
        }
        (Some(k), _, false) => t
            .with("flash-card-ask-key-treble", "A note on the treble staff, in {{key}} major", &[("key", k)])
            .into_owned(),
        (None, true, true) => t.s("flash-card-ask-accidental-bass", "A sharp or flat note on the bass staff").into(),
        (None, true, false) => {
            t.s("flash-card-ask-accidental-treble", "A sharp or flat note on the treble staff").into()
        }
        (None, false, true) => t.s("flash-card-ask-bass", "A note on the bass staff").into(),
        (None, false, false) => t.s("flash-card-ask-treble", "A note on the treble staff").into(),
    }
}

pub fn card(v: View) -> Html {
    let t = t();
    let card = v.card;
    let low = v.low;
    let grand = v.grand || card.grand;
    let height = if grand {
        GRAND_H
    } else if low {
        CARD_LOW_H
    } else {
        CARD_H
    };
    let at = place(card, card_written(card), low, grand);
    let sign = card_alteration(card);
    let miss = v.played.filter(|_| v.look == Look::Wrong).map(|p| {
        let letter = note_letter(p.written);
        let octave = p.written.div_euclid(12) - 1;
        let name = if p.accidental == 0 {
            format!("{letter}{octave}")
        } else {
            let word = if p.accidental > 0 { t.s("flash-word-sharp", "sharp") } else { t.s("flash-word-flat", "flat") };
            format!("{letter} {word} {octave}")
        };
        (place(card, p.written, low, grand), p.accidental, name)
    });
    let label = label_of(&v, miss.as_ref().map(|m| m.2.as_str()), at.step, grand);
    let ink = if v.look == Look::Right || miss.is_some() {
        "text-app-accent"
    } else if v.look == Look::Wrong {
        "text-app-danger"
    } else {
        "text-app-text"
    };
    let view_box = if grand {
        format!("{} 0 {} {}", short(GRAND_VIEW_X), short(GRAND_W), short(height))
    } else {
        format!("0 0 {} {}", short(CARD_W), short(height))
    };
    let caption_class = format!("rmm-display h-9 text-center text-[1.75rem] leading-9 {ink}");
    html! {
        figure class=(STAFF_BOX) data-key="card" {
            svg viewBox=(view_box) role="img" aria-labelledby="rmm-card-title" class="block h-auto w-full text-app-text" {
                title id="rmm-card-title" { (label) }
                @if grand { (grand_ruling()) } @else { (ruling(card.clef, v.octave_clef)) }
                @if let Some(key) = card.key {
                    g stroke="currentColor" fill="none" stroke-linecap="round" data-key-signature=(key.word()) {
                        @for k in key_signature_layout(card.clef, key) {
                            (accidental_path(k.kind == Accidental::Sharp, k.x, k.y))
                        }
                    }
                }
                g class=(ink) stroke="currentColor" fill="currentColor" stroke-linecap="round" {
                    @for (i, y) in at.ledger_ys.iter().enumerate() {
                        path d=(ledger_line(*y, i, CARD_NOTE_X)) stroke-width="1.4" fill="none" {}
                    }
                    @if card.accidental.is_some() && sign != 0 {
                        (accidental_path(sign > 0, CARD_ACC_X, at.note_y))
                    }
                    line x1=(short(at.stem.x)) x2=(short(at.stem.x)) y1=(short(at.stem.y1)) y2=(short(at.stem.y2)) stroke-width="1.3" {}
                    (head(CARD_NOTE_X, at.note_y))
                    @if let Some(caption) = v.caption {
                        text data-key=(card.id) x=(short(CARD_NOTE_X + 20.0)) y=(short(at.note_y + 6.0)) direction="ltr"
                            font-size="19" stroke="var(--app-surface)" stroke-width="4" stroke-linejoin="round"
                            paint-order="stroke" class="rmm-display" data-card-name="" { (caption) }
                    }
                }
                @if let Some((other, accidental, _)) = &miss {
                    g class="text-app-danger" stroke="currentColor" fill="currentColor" stroke-linecap="round" data-played-note="" {
                        @for (i, y) in other.ledger_ys.iter().enumerate() {
                            path d=(ledger_line(*y, i, CARD_NOTE_X - PLAYED_DX)) stroke-width="1.4" fill="none" {}
                        }
                        @if *accidental != 0 {
                            (accidental_path(*accidental > 0, CARD_ACC_X - PLAYED_DX, other.note_y))
                        }
                        (head(CARD_NOTE_X - PLAYED_DX, other.note_y))
                    }
                }
            }
            @if v.caption.is_none() {
                figcaption aria-hidden="true" class=(caption_class) {
                    @if v.look != Look::Ask {
                        span data-key=(card.id) {
                            @if is_spelled_card(card) { (spelled_name(card)) } @else { (note_letter(card.midi)) }
                        }
                    }
                }
            }
        }
    }
}

/// Words about where a note is from the nearest landmark.
pub fn landmark_name(t: T, id: LandmarkId) -> &'static str {
    match id {
        LandmarkId::TrebleMiddleC => {
            t.s("flash-landmark-treble-middle-c", "middle C, on the ledger line below the staff")
        }
        LandmarkId::TrebleG => t.s("flash-landmark-treble-g", "the G on the second line"),
        LandmarkId::TrebleC => t.s("flash-landmark-treble-c", "the C in the third space"),
        LandmarkId::TrebleF => t.s("flash-landmark-treble-f", "the F on the top line"),
        LandmarkId::BassG => t.s("flash-landmark-bass-g", "the G on the bottom line"),
        LandmarkId::BassC => t.s("flash-landmark-bass-c", "the C in the second space"),
        LandmarkId::BassF => t.s("flash-landmark-bass-f", "the F on the fourth line"),
        LandmarkId::BassMiddleC => t.s("flash-landmark-bass-middle-c", "middle C, on the ledger line above the staff"),
    }
}

pub fn landmark_sentence(t: T, hint: LandmarkHint, note: &str) -> String {
    let landmark = landmark_name(t, hint.landmark.id);
    let vars: [(&str, &dyn std::fmt::Display); 2] = [("note", &note), ("landmark", &landmark)];
    let above = hint.direction == Direction::Above;
    if hint.direction == Direction::On {
        return t.with("flash-landmark-on", "{{note}} is {{landmark}}.", &vars).into_owned();
    }
    if hint.steps == 1 {
        return if above {
            t.with("flash-landmark-above-one", "{{note}} is one step above {{landmark}}.", &vars).into_owned()
        } else {
            t.with("flash-landmark-below-one", "{{note}} is one step below {{landmark}}.", &vars).into_owned()
        };
    }
    // `{{n}}` and `{{count}}` are the same number.
    let n = i64::from(hint.steps);
    let text = if above {
        t.count(
            "flash-landmark-above",
            "{{note}} is {{n}} step above {{landmark}}.",
            "{{note}} is {{n}} steps above {{landmark}}.",
            n,
        )
    } else {
        t.count(
            "flash-landmark-below",
            "{{note}} is {{n}} step below {{landmark}}.",
            "{{note}} is {{n}} steps below {{landmark}}.",
            n,
        )
    };
    text.replace("{{note}}", note).replace("{{landmark}}", landmark).replace("{{n}}", &n.to_string())
}

/// A pencilled stroke.
pub fn raw_path(d: &str, width: &str) -> Html {
    html! { path d=(d) fill="none" stroke="currentColor" stroke-width=(width) stroke-linecap="round" stroke-linejoin="round" {} }
}
