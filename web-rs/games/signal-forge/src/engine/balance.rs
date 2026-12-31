//! The numbers that are not in a table (`engine/balance.ts`, where the reasons for them are).

use kit::js;

use super::data::{Rarity, TEXTS};
use super::state::{Fight, Timing};

pub const MAX_HP: i32 = 72;
pub const ENERGY: i32 = 3;
pub const HAND_SIZE: i32 = 5;
pub const HAND_CAP: usize = 10;
pub const START_GOLD: i32 = 99;

pub fn timing_mult(timing: Timing) -> f64 {
    match timing {
        Timing::Perfect => 1.5,
        Timing::Good | Timing::Steady => 1.25,
        Timing::Late => 1.0,
    }
}
pub fn timing_heat(timing: Timing) -> i32 {
    if timing == Timing::Perfect { 2 } else { 1 }
}
/// How far from the beat a card may fall, in ms.
pub const PERFECT_MS: f64 = 85.0;
pub const GOOD_MS: f64 = 170.0;
/// Beats a minute.
pub fn bpm(act: u8) -> f64 {
    match act {
        1 => 80.0,
        2 => 90.0,
        _ => 100.0,
    }
}
pub fn phrase_len(act: u8) -> usize {
    if act >= 3 { 4 } else { 3 }
}
pub const HEAT_CAP: i32 = 10;
pub const BURST_BASE: i32 = 5;
pub const BURST_PER_HEAT: i32 = 2;
pub const VENT_PER_HEAT: i32 = 3;

pub const VULN: f64 = 1.5;
pub const WEAK: f64 = 0.75;
pub const FRAIL: f64 = 0.75;

pub fn gold(fight: Fight) -> (i32, i32) {
    match fight {
        Fight::Combat => (14, 20),
        Fight::Elite => (30, 40),
        Fight::Boss => (95, 95),
    }
}
/// How likely a won card is common, uncommon or rare.
pub fn reward_odds(fight: Fight) -> [f64; 3] {
    match fight {
        Fight::Combat => [62.0, 32.0, 6.0],
        Fight::Elite => [40.0, 45.0, 15.0],
        Fight::Boss => [0.0, 0.0, 100.0],
    }
}
pub fn card_price(rarity: Rarity) -> f64 {
    match rarity {
        Rarity::Common => 48.0,
        Rarity::Uncommon => 72.0,
        _ => 128.0,
    }
}
pub fn relic_price(rarity: Rarity) -> f64 {
    match rarity {
        Rarity::Common => 140.0,
        Rarity::Uncommon => 175.0,
        _ => 220.0,
    }
}
pub const REMOVE_BASE: i32 = 75;
pub const REMOVE_STEP: i32 = 25;
pub const BOSS_HEAL: f64 = 0.6;

pub const ROWS: usize = 7;
pub const LANES: usize = 3;
/// Combat, elite, event, shop, rest, treasure, by how far up the act.
pub const EARLY: [f64; 6] = [62.0, 0.0, 28.0, 10.0, 0.0, 0.0];
pub const MID: [f64; 6] = [42.0, 18.0, 22.0, 10.0, 8.0, 0.0];
pub const LATE: [f64; 6] = [38.0, 22.0, 20.0, 8.0, 12.0, 0.0];

pub fn max_ascension() -> i32 {
    TEXTS.ascension.len() as i32
}

pub struct Mods {
    pub normal_hp: f64,
    pub elite_dmg: f64,
    pub start_glitch: bool,
    pub rest_heal: f64,
    pub boss_hp: f64,
    pub start_hp: f64,
    pub price: f64,
    pub static_threshold: i32,
    pub reward_choices: i32,
    pub all_dmg: f64,
}

/// What an Ascension changes: each level keeps those below it.
pub fn mods(level: i32) -> Mods {
    let from = |at: i32, then: f64, before: f64| if level >= at { then } else { before };
    Mods {
        normal_hp: from(1, 1.1, 1.0),
        elite_dmg: from(2, 1.2, 1.0),
        start_glitch: level >= 3,
        rest_heal: from(4, 0.2, 0.3),
        boss_hp: from(5, 1.15, 1.0),
        start_hp: from(6, 0.9, 1.0),
        price: from(7, 1.15, 1.0),
        static_threshold: if level >= 8 { 3 } else { 4 },
        reward_choices: if level >= 9 { 2 } else { 3 },
        all_dmg: from(10, 1.1, 1.0),
    }
}

pub fn fight_score(fight: Fight) -> i32 {
    match fight {
        Fight::Combat => 100,
        Fight::Elite => 350,
        Fight::Boss => 1200,
    }
}
pub const VICTORY: i32 = 5000;
pub const PER_PERFECT: i32 = 4;
pub const PER_BURST: i32 = 20;
pub const PERFECT_CAP: i32 = 600;
pub const BURST_CAP: i32 = 150;
pub const ASCENSION_STEP: f64 = 0.15;
pub const NODES_PER_ACT: i32 = 8;

/// A tempered number of damage, block or healing: a third more, and 2 at least.
pub fn tempered(n: i32) -> i32 {
    n + js::ceil(f64::from(n) / 3.0).max(2)
}
