//! Each boss's own ways (`engine/bossPatterns.ts`), and how the waves make things harder (`difficultyConfig.ts`).

use super::data::BOSSES;
use super::tables::Special;

/// What a boss of a tier is. There are eight; the fallback of `getBossPatternForTier` is never reached below wave 45.
#[derive(Clone, Copy)]
pub struct Pattern {
    pub title: &'static str,
    pub special: Special,
    pub popup_color: &'static str,
    pub hp_mult: f64,
    pub arrival_text: &'static str,
}

pub fn pattern(tier: i32) -> Pattern {
    match BOSSES.iter().find(|p| p.tier == tier) {
        Some(p) => Pattern {
            title: p.title.0,
            special: p.special,
            popup_color: p.popup_color.0,
            hp_mult: p.hp_mult,
            arrival_text: p.arrival_text.0,
        },
        None => Pattern {
            title: "虚空构体",
            special: Special::MultiPhase,
            popup_color: "#ff3355",
            hp_mult: 1.0 + f64::from(tier) * 0.1,
            arrival_text: "堕落天使 APPROACHES",
        },
    }
}

pub fn enemy_hp(base: f64, wave: i32) -> f64 {
    if wave <= 1 { base } else { base + (f64::from(wave - 1) * 0.15).floor() }
}

pub fn proj_speed(base: f64, wave: i32) -> f64 {
    if wave <= 1 { base } else { base + (f64::from(wave - 1) * 4.0).min(90.0) }
}

pub fn boss_hp(base: f64, tier: i32) -> f64 {
    base + f64::from(tier) * 5.0
}

pub fn attack_interval(base: f64, tier: i32) -> f64 {
    0.6_f64.max(base - f64::from(tier) * 0.05)
}

pub fn enemy_damage(base: f64, wave: i32) -> f64 {
    if wave <= 6 { base } else { base + 2.0_f64.min(f64::from((wave - 6) / 6)) }
}
