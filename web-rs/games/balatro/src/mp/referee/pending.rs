//! `referee/pending.ts`: a player out on a blind the others still have to play.

pub use crate::mp::types::BlindOutcome as BlindResult;
use crate::mp::types::Id;

/// `parseInt` of the key's first part; 0 when that is no number.
pub fn blind_key_ante(key: &str) -> f64 {
    let head = key.split(':').next().unwrap_or("").trim_start_matches(crate::mp::schema::js_space);
    let digits = head.strip_prefix(['+', '-']).unwrap_or(head);
    let digits = digits.bytes().take_while(u8::is_ascii_digit);
    let n = digits.fold(0.0, |n, b| n * 10.0 + f64::from(b - b'0'));
    if !n.is_finite() {
        0.0
    } else if head.starts_with('-') {
        -n
    } else {
        n
    }
}

pub fn blind_key_slot(key: &str) -> &str {
    key.split(':').nth(1).unwrap_or("")
}

#[derive(Clone, Debug, PartialEq)]
pub enum Decision {
    Win(Id),
    Draw,
    Pending,
}

pub struct Death2p<'a> {
    pub dead: &'a str,
    pub opponent: &'a str,
    pub opponent_result: Option<BlindResult>,
    pub opponent_lives: u32,
    pub opponent_present: bool,
}

pub fn decide_2p_death(a: &Death2p) -> Decision {
    if a.opponent_result == Some(BlindResult::Beaten) {
        return Decision::Win(a.opponent.to_owned());
    }
    if a.opponent_lives == 0 {
        return Decision::Draw;
    }
    if a.opponent_result == Some(BlindResult::Failed) {
        return Decision::Win(a.opponent.to_owned());
    }
    if !a.opponent_present {
        return Decision::Win(a.dead.to_owned());
    }
    Decision::Pending
}

pub struct OtherSide {
    pub result: Option<BlindResult>,
    pub lives: u32,
    pub left: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeamDecision {
    OtherWins,
    Draw,
    Pending,
}

pub fn decide_team_pending(other_side: &[OtherSide]) -> TeamDecision {
    if other_side.iter().any(|p| p.result == Some(BlindResult::Beaten)) {
        return TeamDecision::OtherWins;
    }
    if other_side.iter().all(|p| p.result == Some(BlindResult::Failed) || p.lives == 0 || p.left) {
        return TeamDecision::Draw;
    }
    TeamDecision::Pending
}
