//! TF2's holidays by the date (`econ_holidays.cpp`), for which the main menu dresses up: its background has blocks for
//! them (`if_halloween_3`), and `scripts/characterbackgrounds.txt` says who may stand on it. The caller has the date
//! and the dice.

use tf2_hud::js::number;
use tf2_hud::kv::{Doc, Node};
use tf2_hud::layout::Screen;

const DAY: f64 = 86_400_000.0;
/// 24 November 2026. The moon is full every 29.53 days from then, and the day before and after count.
const FULL_MOON: f64 = 1_795_478_400_000.0;
const MOON_DAYS: f64 = 29.53;
/// From 16 June to 16 September 2026.
const SUMMER: std::ops::RangeInclusive<f64> = 1_781_568_000_000.0..=1_789_516_800_000.0;

/// Month times 100 and day, of milliseconds since 1970 in UTC.
fn month_day(ms: f64) -> u32 {
    // Counted from 1 March of the year 0, so that a leap day is the last of its year.
    let days = (ms / DAY).floor() as i64 + 719_468;
    let of_era = days.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    (month * 100 + day) as u32
}

/// Every holiday of that day, in the game's order: the menu dresses for the first.
pub fn holidays(ms: f64) -> Vec<&'static str> {
    let day = month_day(ms);
    let phase = ((ms - FULL_MOON) / DAY).rem_euclid(MOON_DAYS);
    let all = [
        ("birthday", (823..=825).contains(&day)),
        ("halloween", (1001..=1108).contains(&day)),
        ("christmas", day >= 1201 || day <= 108),
        ("valentines", (213..=215).contains(&day)),
        ("fullmoon", phase.min(MOON_DAYS - phase) <= 1.0),
        ("april_fools", (331..=402).contains(&day)),
        ("soldier", (412..=414).contains(&day)),
        ("summer", SUMMER.contains(&ms)),
    ];
    all.into_iter().filter(|(_, on)| *on).map(|(name, _)| name).collect()
}

/// How the menu is dressed today.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    /// The `if_…` blocks of the menu's file that hold, but for that of the screen's shape.
    pub conditions: Vec<String>,
    /// The picture of who stands on it. None when the background has its own figures.
    pub character: Option<String>,
}

/// More of one than this says nothing more.
const MOST_WEIGHT: f64 = 100.0;

/// What `CHudMainMenuOverride` picks once: the holiday's background, and a character by weight. `characters` is the
/// text of the file, and `roll(n)` a whole number below `n`.
pub fn look(characters: Option<&str>, ms: f64, roll: &mut dyn FnMut(usize) -> usize) -> Look {
    let on = holidays(ms);
    let first = on.first().copied();
    let mut conditions: Vec<String> = first.iter().map(|name| ["if_", name].concat()).collect();
    match first {
        Some("halloween") => {
            let which = roll(6);
            conditions.push(["if_halloween_", &which.to_string()].concat());
            // These two have figures in them.
            if which == 3 || which == 4 {
                return Look { conditions, character: None };
            }
        }
        Some("christmas") => conditions.push(["if_christmas_", &roll(2).to_string()].concat()),
        _ => {}
    }
    let seasonal = on.iter().any(|name| matches!(*name, "summer" | "halloween" | "fullmoon" | "christmas"));
    let doc = characters.map(Doc::read);
    let mut pool: Vec<(&str, usize)> = Vec::new();
    for one in doc.iter().flat_map(Doc::block).flat_map(Node::children).filter(Node::is_block) {
        let of = |key: &str| one.text(key).filter(|value| !value.is_empty());
        let is_path = |image: &&str| image.bytes().all(|b| b.is_ascii_alphanumeric() || b"_./".contains(&b));
        // Those of a war or an operation are out only while it is on.
        let Some(image) = of("image").filter(is_path).filter(|_| of("war_restriction").is_none()) else { continue };
        let own = one.text("weight").map_or(Some(1.0), number).unwrap_or(0.0);
        let weight = match of("holiday_restriction") {
            Some(only) if only.split("_or_").any(|name| on.contains(&name)) => own.max(6.0),
            None if !seasonal => own,
            _ => 0.0,
        };
        pool.push((image, weight.clamp(0.0, MOST_WEIGHT).ceil() as usize));
    }
    let count: usize = pool.iter().map(|(_, weight)| weight).sum();
    let mut left = if count > 0 { roll(count) } else { 0 };
    if left >= count {
        left = 0;
    }
    let character = pool.iter().find(|(_, weight)| {
        let is = left < *weight;
        left = left.saturating_sub(*weight);
        is
    });
    Look { conditions, character: character.map(|(image, _)| (*image).to_owned()) }
}

/// The condition of the screen's shape (`LoadControlSettings`).
pub fn shape(screen: Screen) -> &'static str {
    if screen.w / screen.h.max(1.0) >= 1.6 { "if_wider" } else { "if_taller" }
}
