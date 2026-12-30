//! The tables, and the few sums about scores that go with them (`constants.ts`).

pub use super::tables::{Art, Cut, Difficulty, Kind, Rules, Tuning, Wash, Weave};
use super::tables::*;
use kit::data::{List, Map, Text};

pub static RULES: Rules = kit::table!("rules");
pub static ART: Art = kit::table!("art");

/// The playfield is drawn at 16 by 9 for everybody: a wider window sees no more of the room.
pub const ASPECT: f64 = 16.0 / 9.0;
/// Seconds a tick of the cloth lasts, on every screen.
pub const TICK: f64 = 1.0 / 60.0;
pub const DEFAULT_DURATION: i32 = 90;

pub fn tuning(difficulty: Difficulty) -> &'static Tuning {
    let all = RULES.difficulties.0;
    all.iter().find(|tuning| tuning.id == difficulty).unwrap_or(&all[0])
}

/// The wash of a colour's number. One that is not there is the first.
pub fn wash(color: usize) -> &'static Wash {
    RULES.washes.get(color).unwrap_or(&RULES.washes[0])
}

/// The middle of a bin, from left to right.
pub fn bin_center_x(index: usize) -> f64 {
    let bin = &RULES.bin;
    let count = bin.count as f64;
    let span = count * bin.outer_width + (count + 1.0) * bin.gap;
    let left = -span / 2.0;
    left + bin.gap + bin.outer_width / 2.0 + index as f64 * (bin.outer_width + bin.gap)
}

pub fn combo_multiplier(combo: i32) -> f64 {
    1.0 + f64::from(combo.min(RULES.score.max_combo_steps)) * RULES.score.combo_step
}

/// Points for a garment in a bin, by the streak before it.
pub fn score_for(correct: bool, combo: i32) -> i32 {
    if correct { kit::js::round(f64::from(RULES.score.correct) * combo_multiplier(combo)) } else { RULES.score.wrong }
}
