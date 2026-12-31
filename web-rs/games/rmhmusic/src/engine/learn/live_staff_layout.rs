//! `learn/live-staff-layout.ts`: where everything on the live staff goes.

use super::staff::{STAFF_MAX_STEP, STAFF_MIN_STEP, fit_to_staff};
use crate::engine::theory::clef::{Clef, clef_step, ledger_steps};

pub const VIEW_W: f64 = 200.0;
pub const VIEW_H: f64 = 132.0;
pub const GAP: f64 = 10.0;
pub const TOP: f64 = 42.0;
pub const NOTE_X: f64 = 128.0;
pub const LABEL_FONT: f64 = 11.0;
const CHAR_W: f64 = 0.62;

pub fn y_of(step: i32) -> f64 {
    TOP + 4.0 * GAP - f64::from(step) * GAP / 2.0
}

/// The ottava sign for a note drawn `ottava` octaves away from where it sounds.
pub fn ottava_text(ottava: i32) -> String {
    let n = ottava.abs();
    let interval = if n == 1 { 8 } else { 7 * n + 1 };
    let mark = match (ottava < 0, n == 1) {
        (true, true) => "vb",
        (true, false) => "mb",
        (false, true) => "va",
        (false, false) => "ma",
    };
    format!("{interval}{mark}")
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelBox {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OttavaLabel {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub bounds: LabelBox,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LiveStaffLayout {
    pub step: i32,
    pub note_y: f64,
    pub ledger_ys: Vec<f64>,
    pub sharp: bool,
    pub ottava: i32,
    pub label: Option<OttavaLabel>,
}

/// Step, ledger lines, sharp and ottava of the note on the staff of `clef`.
fn fit_to_clef(midi: i32, clef: Clef) -> (i32, Vec<i32>, bool, i32) {
    if clef == Clef::Treble {
        let (position, ottava) = fit_to_staff(midi);
        return (position.step, position.ledger_lines, position.sharp, ottava);
    }
    let mut m = midi;
    let mut ottava = 0;
    while clef_step(clef, m) < STAFF_MIN_STEP {
        m += 12;
        ottava -= 1;
    }
    while clef_step(clef, m) > STAFF_MAX_STEP {
        m -= 12;
        ottava += 1;
    }
    let step = clef_step(clef, m);
    (step, ledger_steps(step), super::staff::is_sharp(m), ottava)
}

pub fn live_staff_layout(midi: i32, clef: Clef) -> LiveStaffLayout {
    let (step, ledgers, sharp, ottava) = fit_to_clef(midi, clef);
    let note_y = y_of(step);
    let label = (ottava != 0).then(|| {
        let text = ottava_text(ottava);
        let x = NOTE_X + 16.0;
        let y = note_y + LABEL_FONT * 0.35;
        let bounds = LabelBox {
            x0: x,
            y0: y - LABEL_FONT * 0.8,
            x1: x + text.len() as f64 * LABEL_FONT * CHAR_W,
            y1: y + LABEL_FONT * 0.25,
        };
        OttavaLabel { text, x, y, bounds }
    });
    LiveStaffLayout { step, note_y, ledger_ys: ledgers.into_iter().map(y_of).collect(), sharp, ottava, label }
}
