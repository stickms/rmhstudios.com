//! `lib/rmhtube/party.ts`: predictions, bingo's wire shape, the key of a link.

use indexmap::IndexMap;
use serde::Serialize;

use crate::js;

pub const START_POINTS: i64 = 100;
pub const HEAT_BUCKET_SEC: f64 = 10.0;
pub const BINGO_MIN_POOL: usize = 24;
pub const BINGO_MAX_POOL: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Yes,
    No,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Pick {
    pub choice: Choice,
    pub points: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Open,
    Resolved,
    Cancelled,
}

#[derive(Clone, Debug, Serialize)]
pub struct Prediction {
    pub id: String,
    pub question: String,
    pub status: Status,
    pub outcome: Option<Choice>,
    pub picks: IndexMap<String, Pick>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Points {
    pub name: String,
    pub points: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Winner {
    pub user_id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Bingo {
    pub pool: Vec<String>,
    pub seed: String,
    pub called: Vec<String>,
    pub winner: Option<Winner>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct State {
    pub prediction: Option<Prediction>,
    pub points: IndexMap<String, Points>,
    pub bingo: Option<Bingo>,
}

/// Pari-mutuel: the winners share the losers' stakes; a cancelled round or one with no other side is given back.
/// `outcome` of `None` is a cancel.
pub fn settle(picks: &IndexMap<String, Pick>, outcome: Option<Choice>) -> IndexMap<String, i64> {
    let won: i64 = picks.values().filter(|p| Some(p.choice) == outcome).map(|p| p.points).sum();
    let lost: i64 = picks.values().filter(|p| Some(p.choice) != outcome).map(|p| p.points).sum();
    let refund = outcome.is_none() || won == 0 || lost == 0;
    picks
        .iter()
        .map(|(id, pick)| {
            let paid = if refund {
                pick.points
            } else if Some(pick.choice) == outcome {
                pick.points + ((pick.points as f64 * lost as f64) / won as f64).floor() as i64
            } else {
                0
            };
            (id.clone(), paid)
        })
        .collect()
}

/// No fragment, bounded.
pub fn media_key(url: &str) -> String {
    js::head(js::trim(url).split('#').next().unwrap_or(""), 1024)
}
