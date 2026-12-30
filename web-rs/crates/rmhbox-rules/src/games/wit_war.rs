//! Wit-War: two answers to a prompt, and the room votes (`server/rmhbox/minigames/wit-war`, `lib/rmhbox/wit-war`).

use serde::{Deserialize, Serialize};

use crate::constants::{WW_MAX_MATCHUP_POINTS, WW_SAFETY_QUIP, WW_WITWHAM_BONUS};

/// A matchup as the results show it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MatchupView {
    pub prompt_text: String,
    #[serde(rename = "playerA")]
    pub player_a: String,
    #[serde(rename = "playerAName", skip_serializing_if = "Option::is_none")]
    pub player_a_name: Option<String>,
    #[serde(rename = "answerA")]
    pub answer_a: Option<String>,
    #[serde(rename = "playerB")]
    pub player_b: String,
    #[serde(rename = "playerBName", skip_serializing_if = "Option::is_none")]
    pub player_b_name: Option<String>,
    #[serde(rename = "answerB")]
    pub answer_b: Option<String>,
    #[serde(rename = "votePercentA")]
    pub vote_percent_a: f64,
    #[serde(rename = "votePercentB")]
    pub vote_percent_b: f64,
    pub winner_id: Option<String>,
    pub is_wit_wham: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Prompt {
    pub prompt_index: usize,
    pub prompt_text: String,
    pub matchup_index: usize,
}

/// The outcome of one vote: both percentages, the winner (0 is A, 1 is B) and whether it was unanimous.
pub fn tally(votes_a: u32, votes_b: u32) -> (f64, f64, Option<u8>, bool) {
    let total = votes_a + votes_b;
    if total == 0 {
        return (50.0, 50.0, None, false);
    }
    let a = (f64::from(votes_a) / f64::from(total) * 100.0 + 0.5).floor();
    let winner = match votes_a.cmp(&votes_b) {
        std::cmp::Ordering::Greater => Some(0),
        std::cmp::Ordering::Less => Some(1),
        std::cmp::Ordering::Equal => None,
    };
    (a, 100.0 - a, winner, total >= 2 && (votes_a == total || votes_b == total))
}

/// What one side of a matchup earns.
pub fn points(answer: Option<&str>, percent: f64, wit_wham_winner: bool) -> f64 {
    let base = if answer == Some(WW_SAFETY_QUIP) {
        0.0
    } else {
        (percent / 100.0 * WW_MAX_MATCHUP_POINTS as f64 + 0.5).floor()
    };
    base + if wit_wham_winner { WW_WITWHAM_BONUS as f64 } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn votes() {
        assert_eq!(tally(0, 0), (50.0, 50.0, None, false));
        assert_eq!(tally(2, 1), (67.0, 33.0, Some(0), false));
        assert_eq!(tally(0, 2), (0.0, 100.0, Some(1), true));
        assert_eq!(tally(1, 0), (100.0, 0.0, Some(0), false));
        assert_eq!(points(Some("x"), 67.0, false), 670.0);
        assert_eq!(points(Some(WW_SAFETY_QUIP), 100.0, true), 500.0);
    }
}
