//! `learn/staff.ts`: where a note sits on a treble staff, in diatonic steps above the bottom line (E4 = 0).

const LETTER: [i32; 12] = [0, 0, 1, 1, 2, 3, 3, 4, 4, 5, 5, 6];
const BOTTOM_LINE: i32 = 4 * 7 + 2;
pub const TOP_LINE_STEP: i32 = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaffPosition {
    pub step: i32,
    /// A black key is spelled as a sharp.
    pub sharp: bool,
    pub ledger_lines: Vec<i32>,
}

pub fn staff_position(midi: i32) -> StaffPosition {
    let step = staff_step(midi);
    let mut ledger_lines = Vec::new();
    let mut s = -2;
    while s >= step {
        ledger_lines.push(s);
        s -= 2;
    }
    let mut s = TOP_LINE_STEP + 2;
    while s <= step {
        ledger_lines.push(s);
        s += 2;
    }
    StaffPosition { step, sharp: is_sharp(midi), ledger_lines }
}

pub fn staff_step(midi: i32) -> i32 {
    (midi.div_euclid(12) - 1) * 7 + LETTER[midi.rem_euclid(12) as usize] - BOTTOM_LINE
}

pub fn is_sharp(midi: i32) -> bool {
    matches!(midi.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}

pub const STAFF_MIN_STEP: i32 = -8;
pub const STAFF_MAX_STEP: i32 = 14;

/// A note brought onto the drawable staff by whole octaves, and how many ("ottava").
pub fn fit_to_staff(midi: i32) -> (StaffPosition, i32) {
    let mut m = midi;
    let mut ottava = 0;
    while staff_step(m) < STAFF_MIN_STEP {
        m += 12;
        ottava -= 1;
    }
    while staff_step(m) > STAFF_MAX_STEP {
        m -= 12;
        ottava += 1;
    }
    (staff_position(m), ottava)
}
