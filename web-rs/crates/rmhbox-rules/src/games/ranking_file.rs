//! Ranking File: the words that pass between `server/rmhbox/minigames/ranking-file` and its screen, and the rules of
//! `lib/rmhbox/ranking-file`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const ITEMS_PER_ROUND: usize = 5;
pub const POINTS_PER_STEP: i64 = 50;
pub const PERFECT_BONUS: i64 = 200;
pub const TOTAL_ROUNDS: i64 = 5;
pub const ROUND_SECONDS: i64 = 45;
pub const REVEAL_SECONDS: i64 = 8;

/// The largest footrule distance for `n` items.
pub fn max_footrule(n: usize) -> i64 {
    (n * n / 2) as i64
}

/// The sum, over the items, of how many places each is from its true one; None if they are not orders of one set.
pub fn footrule<A: AsRef<str>, B: AsRef<str>>(official: &[A], guess: &[B]) -> Option<i64> {
    if official.len() != guess.len() {
        return None;
    }
    let mut seen: Vec<&str> = Vec::with_capacity(guess.len());
    let mut distance = 0;
    for (i, label) in guess.iter().enumerate() {
        let label = label.as_ref();
        let at = official.iter().rposition(|o| o.as_ref() == label)?;
        if seen.contains(&label) {
            return None;
        }
        seen.push(label);
        distance += at.abs_diff(i) as i64;
    }
    Some(distance)
}

pub fn points_for_distance(distance: i64) -> i64 {
    let max = max_footrule(ITEMS_PER_ROUND);
    let clamped = distance.clamp(0, max);
    (max - clamped) * POINTS_PER_STEP + if clamped == 0 { PERFECT_BONUS } else { 0 }
}

/// `formatRankingValue`: "1066", "44 BC", "10^6", "8,849 m".
pub fn format_value(value: f64, unit: &str) -> String {
    match unit {
        "year" if value < 0.0 => format!("{} BC", -value),
        "year" => value.to_string(),
        "power of ten" => format!("10^{value}"),
        "degrees latitude" => format!("{}° {}", value.abs(), if value >= 0.0 { "N" } else { "S" }),
        _ => format!("{} {unit}", grouped(value)),
    }
}

/// `value.toLocaleString('en-US', { maximumFractionDigits: 3 })`.
fn grouped(value: f64) -> String {
    let thousandths = (value.abs() * 1000.0).round() as u128;
    let whole = (thousandths / 1000).to_string();
    let mut out = if value < 0.0 { String::from("-") } else { String::new() };
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    let mut part = thousandths % 1000;
    if part > 0 {
        out.push('.');
        let mut unit = 100;
        while part > 0 {
            out.push(char::from(b'0' + (part / unit) as u8));
            part %= unit;
            unit /= 10;
        }
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub label: String,
    pub value: f64,
    pub unit: String,
}

/// One player's result for one round.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerResult {
    pub user_id: String,
    pub user_name: String,
    pub order: Vec<String>,
    pub distance: i64,
    pub points: i64,
    pub perfect: bool,
    pub locked: bool,
    pub new_total_score: i64,
}

/// The only place the order and the values leave the server.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Reveal {
    pub round_index: i64,
    pub prompt: String,
    pub category: String,
    pub set_id: String,
    pub source: String,
    pub official: Vec<Item>,
    pub results: Vec<PlayerResult>,
}

/// `getStateForPlayer`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Snapshot {
    pub phase: String,
    pub current_round_index: i64,
    pub total_rounds: i64,
    pub prompt: String,
    pub category: String,
    pub labels: Vec<String>,
    pub scores: BTreeMap<String, i64>,
    pub locked_player_ids: Vec<String>,
    pub phase_started_at: f64,
    pub phase_ends_at: f64,
    pub time_remaining: Option<i64>,
    pub paused: bool,
    pub reveal: Option<Reveal>,
    pub my_order: Option<Vec<String>>,
    pub my_locked: bool,
}

/// `reorder`'s data.
#[derive(Clone, Debug, Serialize)]
pub struct Reorder<'a> {
    pub order: &'a [String],
}

/// `lock`'s data: `{}`.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Lock {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_written_as_the_page_wrote_them() {
        assert_eq!(format_value(142984.0, "km"), "142,984 km");
        assert_eq!(format_value(-44.0, "year"), "44 BC");
        assert_eq!(format_value(1.0495, "m"), "1.05 m");
        assert_eq!(format_value(-33.5, "degrees latitude"), "33.5° S");
    }
}
