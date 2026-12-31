//! `game/combat/`: punches, combos, the counter-strike and how far through an action a fighter is.

use std::sync::LazyLock;

use super::fighter::{Fighter, State, Thrown};
use super::{Class, ComboDef, Punch, PunchDef, TABLES, punch_def};

pub const COMBO_WINDOW_MS: f64 = 800.0;
pub const COUNTER_STRIKE_DISPLAY: &str = "COUNTER!";
/// Frames of a hit's reaction and of a knockout's fall.
pub const HIT_FRAMES: i32 = 12;
pub const KO_FRAMES: i32 = 35;

const STALE_MOVE_DECAY: [f64; 4] = [1.0, 0.85, 0.72, 0.6];

/// Longest first, and those of one length as they are listed.
static SORTED: LazyLock<Vec<&'static ComboDef>> = LazyLock::new(|| {
    let mut combos: Vec<&ComboDef> = TABLES.combos.0.iter().collect();
    kit::js::sort_few(&mut combos, |combo| std::cmp::Reverse(combo.sequence.len()));
    combos
});

pub fn calculate_damage(punch: &PunchDef, power: f64, defense: f64, combo: f64, blocking: bool) -> f64 {
    let raw = punch.base_damage * power * combo;
    let block = if blocking { 0.25 } else { 1.0 };
    let reduction = 1.0 / defense;
    (raw * block * reduction).floor().max(1.0)
}

pub fn stale_multiplier(history: &[Thrown], punch: Punch) -> f64 {
    let count = history.iter().rev().take_while(|thrown| thrown.kind == punch).count();
    STALE_MOVE_DECAY[count.min(STALE_MOVE_DECAY.len() - 1)]
}

/// The one frame a punch connects on.
pub fn hit_frame(punch: Punch) -> i32 {
    (f64::from(punch_def(punch).commit) * 0.25).floor() as i32
}

/// The combo the recent punches end in.
pub fn detect_combo(history: &[Thrown], now: f64, class: Class) -> Option<&'static ComboDef> {
    let window = COMBO_WINDOW_MS * history.len() as f64;
    let recent: Vec<Thrown> = history.iter().filter(|thrown| now - thrown.time <= window).copied().collect();
    if recent.len() < 2 {
        return None;
    }
    SORTED.iter().copied().find(|combo| {
        if combo.class_restriction.is_some_and(|only| only != class) || recent.len() < combo.sequence.len() {
            return false;
        }
        let last = &recent[recent.len() - combo.sequence.len()..];
        last.windows(2).all(|two| two[1].time - two[0].time <= COMBO_WINDOW_MS)
            && last.iter().zip(combo.sequence.iter()).all(|(thrown, wanted)| thrown.kind == *wanted)
    })
}

pub fn combo_hit_scale(hit_index: usize) -> f64 {
    1.0 + hit_index as f64 * 0.12
}

pub fn hit_index_in_combo(history: &[Thrown], now: f64) -> usize {
    let count = history.iter().rev().take_while(|thrown| now - thrown.time <= COMBO_WINDOW_MS).count();
    count.saturating_sub(1)
}

/// What a target that has been spamming pays, and whether it does.
pub fn counter_strike(target: &Fighter, now: f64) -> (f64, bool) {
    let recent = target.combo_history.iter().filter(|thrown| now - thrown.time <= 3000.0).count();
    if recent <= 5 {
        return (1.0, false);
    }
    ((1.0 + (recent - 5) as f64 * 0.15).min(1.6), true)
}

/// How far through a punch, a hit or a fall a fighter is, in [0, 1]. Looping states are 0.
pub fn action_progress(state: State, punch: Option<Punch>, punch_frame: i32, state_frame: i32) -> f64 {
    let part = |frame: i32, of: i32| (f64::from(frame) / f64::from(of)).clamp(0.0, 1.0);
    match state {
        State::Punching => punch.map_or(0.0, |punch| part(punch_frame, punch_def(punch).commit)),
        State::Hit => part(state_frame, HIT_FRAMES),
        State::KnockedOut => part(state_frame, KO_FRAMES),
        _ => 0.0,
    }
}
