//! `learn/grand-staff-layout.ts`: where everything on a grand-staff card goes.

use std::sync::LazyLock;

use super::staff_card_layout::{CARD_GAP, CARD_NOTE_X, CARD_TOP, CARD_W, HEAD_RX, Stem, ribbon};
use crate::engine::theory::clef::{Clef, clef_step, ledger_steps};

pub const GRAND_GAP_SPACES: f64 = 4.0;
pub const GRAND_BASS_TOP: f64 = CARD_TOP + 4.0 * CARD_GAP + GRAND_GAP_SPACES * CARD_GAP;
pub const GRAND_BASS_DY: f64 = GRAND_BASS_TOP - CARD_TOP;
pub const GRAND_BASS_BOTTOM: f64 = GRAND_BASS_TOP + 4.0 * CARD_GAP;
pub const GRAND_MIN_STEP: i32 = -4;
pub const GRAND_MAX_STEP: i32 = 12;
pub const GRAND_H: f64 = GRAND_BASS_BOTTOM + 2.0 * CARD_GAP + 8.0;
pub const GRAND_VIEW_X: f64 = -12.0;
pub const GRAND_W: f64 = CARD_W - GRAND_VIEW_X;
pub const GRAND_BAR_X: f64 = 4.0;
const STEM: f64 = 3.5 * CARD_GAP;

pub fn staff_top_y(staff: Clef) -> f64 {
    if staff == Clef::Treble { CARD_TOP } else { GRAND_BASS_TOP }
}

pub fn grand_y(staff: Clef, step: i32) -> f64 {
    staff_top_y(staff) + 4.0 * CARD_GAP - f64::from(step) * CARD_GAP / 2.0
}

#[derive(Clone, Debug, PartialEq)]
pub struct GrandStaffLayout {
    pub staff: Clef,
    pub step: i32,
    pub note_y: f64,
    pub ledger_ys: Vec<f64>,
    pub stem: Stem,
}

pub fn grand_staff_layout(staff: Clef, midi: i32) -> GrandStaffLayout {
    let step = clef_step(staff, midi).clamp(GRAND_MIN_STEP, GRAND_MAX_STEP);
    let note_y = grand_y(staff, step);
    let stem = if step < 4 {
        Stem { x: CARD_NOTE_X + HEAD_RX - 0.6, y1: note_y - 1.0, y2: note_y - STEM }
    } else {
        Stem { x: CARD_NOTE_X - HEAD_RX + 0.6, y1: note_y + 1.0, y2: note_y + STEM }
    };
    let ledger_ys = ledger_steps(step).into_iter().map(|s| grand_y(staff, s)).collect();
    GrandStaffLayout { staff, step, note_y, ledger_ys, stem }
}

/// The staff a pianist reads `midi` on.
pub fn piano_staff_of(midi: i32) -> Clef {
    if midi < 60 { Clef::Bass } else { Clef::Treble }
}

kit::names!(Side { Below = "below", Above = "above" });

/// Where a note sits on its staff, in words' terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaffSpot {
    Line { n: i32 },
    Space { n: i32 },
    LedgerLine { side: Side, n: i32 },
    LedgerSpace { side: Side, n: i32 },
}

pub fn staff_spot(step: i32) -> StaffSpot {
    let s = step.clamp(GRAND_MIN_STEP, GRAND_MAX_STEP);
    if (0..=8).contains(&s) {
        return if s % 2 == 0 { StaffSpot::Line { n: s / 2 + 1 } } else { StaffSpot::Space { n: (s + 1) / 2 } };
    }
    let side = if s < 0 { Side::Below } else { Side::Above };
    let out = if s < 0 { -s } else { s - 8 };
    if out % 2 == 0 {
        StaffSpot::LedgerLine { side, n: out / 2 }
    } else {
        StaffSpot::LedgerSpace { side, n: (out + 1) / 2 }
    }
}

const BRACE_POINTS: [[f64; 3]; 13] = [
    [0.1, 0.0, 0.05],
    [-0.4, 0.55, 0.14],
    [-0.78, 1.5, 0.26],
    [-0.84, 2.9, 0.3],
    [-0.7, 4.6, 0.26],
    [-0.9, 5.5, 0.2],
    [-1.2, 6.0, 0.08],
    [-0.9, 6.5, 0.2],
    [-0.7, 7.4, 0.26],
    [-0.84, 9.1, 0.3],
    [-0.78, 10.5, 0.26],
    [-0.4, 11.45, 0.14],
    [0.1, 12.0, 0.05],
];

/// The brace as one filled outline.
pub static GRAND_BRACE_PATH: LazyLock<String> =
    LazyLock::new(|| ribbon(&BRACE_POINTS, 16, GRAND_BAR_X - 3.0, CARD_TOP, CARD_GAP));

/// The bar line that joins the staves: x, y1, y2.
pub const GRAND_BAR: (f64, f64, f64) = (GRAND_BAR_X, CARD_TOP, GRAND_BASS_BOTTOM);
