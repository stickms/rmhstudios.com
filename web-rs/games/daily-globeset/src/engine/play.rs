//! The run as `trace.ts` plays it in TypeScript: every act, and the state after it.

use serde::{Deserialize, Serialize};

use super::save::Stats;
use super::{Card, Run, Summary, deal_from_seed, find_smallest, share};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Play {
    pub date_key: String,
    pub number: i64,
    pub run: Option<Run>,
    pub selected: Vec<Card>,
    pub hinted: Vec<Card>,
    pub solver_from: Option<usize>,
    pub stats: Option<Stats>,
    /// Once the deck is clear.
    pub points: Option<u32>,
    pub streak: Option<u32>,
    pub share: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Act {
    Deal { date_key: String, number: i64 },
    Race(u32),
    Toggle { card: Card, at: f64 },
    Submit { indices: Vec<usize>, at: f64 },
    Hint,
    Solve { at: f64 },
    Finish { seconds: f64, today: String },
}

impl Play {
    pub fn after(&self, act: &Act) -> Option<Self> {
        let mut play = self.clone();
        match act {
            Act::Deal { date_key, number } => {
                play = Self {
                    date_key: date_key.clone(),
                    number: *number,
                    run: Some(Run::new(super::deal_for_date(date_key))),
                    stats: self.stats.clone(),
                    ..Self::default()
                };
            }
            Act::Race(seed) => play.run = Some(Run::new(deal_from_seed(*seed))),
            Act::Toggle { card, at } => {
                let run = play.run.as_mut()?;
                if !run.board.contains(card) {
                    return None;
                }
                let taken = run.found.len();
                play.selected = run.toggle(&play.selected, *card, *at);
                if run.found.len() > taken {
                    play.hinted.clear();
                }
            }
            Act::Submit { indices, at } => {
                let run = play.run.as_mut()?;
                let before = run.clone();
                run.submit(indices, *at);
                if *run == before {
                    return None;
                }
            }
            Act::Hint => {
                play.hinted = play.run.as_mut()?.hint(play.hinted.len())?;
            }
            Act::Solve { at } => {
                let run = play.run.as_mut()?;
                let from = run.found.len();
                let indices = find_smallest(&run.board)?;
                if !run.solve_step(&indices, *at) {
                    return None;
                }
                play.solver_from.get_or_insert(from);
                (play.selected, play.hinted) = (Vec::new(), Vec::new());
            }
            Act::Finish { seconds, today } => {
                let run = play.run.as_ref()?;
                if !run.complete() || play.points.is_some() {
                    return None;
                }
                let summary: Summary = run.summary(&play.date_key, play.number, *seconds);
                let stats = play.stats.clone().unwrap_or_default().record(
                    &play.date_key,
                    summary.time_seconds as u32,
                    summary.sizes.len() as u32,
                    summary.solver_used,
                );
                let streak = stats.streak(today);
                play.points = Some(summary.points());
                play.streak = Some(streak);
                play.share = Some(share::text(&summary, Some(streak), play.solver_from));
                play.stats = Some(stats);
            }
        }
        Some(play)
    }
}
