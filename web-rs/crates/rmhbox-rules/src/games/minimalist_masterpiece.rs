//! Minimalist Masterpiece: draw in a few strokes, then bid on each other's art
//! (`server/rmhbox/minigames/minimalist-masterpiece`, `lib/rmhbox/minimalist-masterpiece`).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub pressure: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stroke {
    pub id: String,
    pub points: Vec<Point>,
    pub color: String,
    pub width: f64,
    pub timestamp: f64,
}

/// `#` and six hex digits.
pub fn is_hex_color(color: &str) -> bool {
    color.len() == 7 && color.starts_with('#') && color.bytes().skip(1).all(|b| b.is_ascii_hexdigit())
}

/// `MM_MAX_STROKES_LIMIT`: the top of the `maxStrokes` setting's range.
pub const MAX_STROKES_LIMIT: usize = 30;

/// A drawing as the gallery and the auction show it. The auction's fields are absent outside it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Drawing {
    pub drawing_id: String,
    pub label: String,
    pub strokes: Vec<Stroke>,
    pub background_color: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_bid_total: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub my_bid_amount: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_mine: Option<bool>,
}

/// `MMRanking`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Ranking {
    pub drawing_id: String,
    pub artist_user_id: String,
    pub artist_user_name: String,
    pub market_value: f64,
    pub rank: u32,
    pub points: f64,
    pub strokes: Vec<Stroke>,
    pub background_color: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub winner_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub winner_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub winner_paid: Option<f64>,
}

/// `PlayerScoreBreakdown`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Score {
    pub user_id: String,
    pub user_name: String,
    pub painted_value: f64,
    pub owned_value: f64,
    pub overbid_penalty: f64,
    pub total_score: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prompt {
    pub text: String,
    pub category: String,
    pub difficulty: String,
}

/// How the second-price auction of one painting ends: who won, what they bid, what it is worth, and their penalty.
/// `bids` are in the order the bidders first bid, which decides a tie.
pub fn settle(bids: &[(String, f64)]) -> Option<(&str, f64, f64, f64)> {
    let mut sorted: Vec<&(String, f64)> = bids.iter().filter(|(_, amount)| *amount > 0.0).collect();
    sorted.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (winner, paid) = sorted.first().map(|b| (b.0.as_str(), b.1))?;
    let value = sorted.get(1).map_or(0.0, |b| b.1);
    let penalty = if sorted.len() >= 2 { (0.5 * (paid - value)).floor() } else { 0.0 };
    Some((winner, paid, value, penalty))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_price() {
        let bids = [("a".to_owned(), 100.0), ("b".to_owned(), 300.0), ("c".to_owned(), 300.0)];
        assert_eq!(settle(&bids), Some(("b", 300.0, 300.0, 0.0)));
        assert_eq!(settle(&bids[..1]), Some(("a", 100.0, 0.0, 0.0)));
        assert_eq!(settle(&bids[..2]), Some(("b", 300.0, 100.0, 100.0)));
        assert_eq!(settle(&[]), None);
    }
}
