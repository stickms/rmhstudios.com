//! What this device keeps of GlobeSet (`lib/globeset/persistence.ts`): the run under way and the player's record,
//! under React's keys and in its shapes.

use kit::json::{Loose, Raw};
use serde::{Deserialize, Serialize};

use super::{Card, Found, Run, Status, deal_for_date, is_card, whole};

pub const RUN_KEY: &str = "rmh-globeset-run";
pub const STATS_KEY: &str = "rmh-globeset-stats";
pub const SHAPES_KEY: &str = "rmh-globeset-shapes";
pub const VIEW_KEY: &str = "rmh-globeset-view";
const MAX_PLAYED_DATES: usize = 400;

/// `RunSnapshot`, its fields in the order React writes them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub date_key: String,
    pub board: Vec<Card>,
    pub draw_index: usize,
    pub found: Vec<Found>,
    pub misses: u32,
    pub hints: u32,
    pub solver_used: bool,
    #[serde(serialize_with = "whole")]
    pub elapsed_ms: f64,
    pub v: u32,
    #[serde(default, serialize_with = "whole")]
    pub updated_at: f64,
}

impl Snapshot {
    pub fn of(run: &Run, date_key: &str, elapsed_ms: f64, now: f64) -> Self {
        Self {
            date_key: date_key.to_owned(),
            board: run.board.clone(),
            draw_index: run.draw_index,
            found: run.found.clone(),
            misses: run.misses,
            hints: run.hints,
            solver_used: run.solver_used,
            elapsed_ms,
            v: 1,
            updated_at: now,
        }
    }

    /// The cards face up and those taken must be exactly the first `drawIndex` of the deck.
    fn matches(&self, deck: &[Card]) -> bool {
        if self.draw_index > deck.len() {
            return false;
        }
        let dealt = &deck[..self.draw_index];
        let mut seen: Vec<Card> = Vec::new();
        for &card in self.board.iter().chain(self.found.iter().flat_map(|f| &f.cards)) {
            if !is_card(card) || seen.contains(&card) || !dealt.contains(&card) {
                return false;
            }
            seen.push(card);
        }
        seen.len() == dealt.len()
    }
}

/// What the stored run is worth for a day.
pub enum Stored {
    /// The run to go on with, and its milliseconds.
    Run(Box<Run>, f64),
    /// Nothing for this day.
    None,
    /// Not reachable from the day's deal: React removes it.
    Broken,
}

pub fn load_run(text: Option<String>, date_key: &str) -> Stored {
    let Some(saved) = text.and_then(|text| kit::json::read::<Snapshot>(&text)) else { return Stored::None };
    if saved.v != 1 || saved.date_key != date_key || !saved.elapsed_ms.is_finite() || saved.elapsed_ms < 0.0 {
        return Stored::None;
    }
    let deck = deal_for_date(date_key);
    if !saved.matches(&deck) {
        return Stored::Broken;
    }
    let status =
        if saved.board.is_empty() && saved.draw_index >= deck.len() { Status::Complete } else { Status::Playing };
    let elapsed = saved.elapsed_ms;
    let run = Run {
        deck,
        board: saved.board,
        draw_index: saved.draw_index,
        board_size: super::BOARD_SIZE,
        found: saved.found,
        misses: saved.misses,
        hints: saved.hints,
        solver_used: saved.solver_used,
        status,
    };
    Stored::Run(Box::new(run), elapsed)
}

/// `GlobeSetStats`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub v: u32,
    pub runs: u32,
    pub best_seconds: Option<u32>,
    pub total_globe_sets: u32,
    pub played_dates: Vec<String>,
}

impl Default for Stats {
    fn default() -> Self {
        Self { v: 1, runs: 0, best_seconds: None, total_globe_sets: 0, played_dates: Vec::new() }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Read {
    #[serde(default)]
    v: Loose,
    #[serde(default)]
    runs: Loose,
    #[serde(default)]
    best_seconds: Loose,
    #[serde(default)]
    total_globe_sets: Loose,
    #[serde(default)]
    played_dates: Option<Raw>,
}

impl Stats {
    pub fn load(text: Option<String>) -> Self {
        let Some(read) = text.and_then(|text| kit::json::read::<Read>(&text)) else { return Self::default() };
        if read.v.number != Some(1.0) {
            return Self::default();
        }
        let count = |of: Loose| of.number.map_or(0, |n| n.floor().max(0.0) as u32);
        let dates = read.played_dates.and_then(|raw| kit::json::read::<Vec<Raw>>(&raw.0)).unwrap_or_default();
        let mut played: Vec<String> = dates.iter().filter_map(|raw| kit::json::read(&raw.0)).collect();
        played.drain(..played.len().saturating_sub(MAX_PLAYED_DATES));
        Self {
            v: 1,
            runs: count(read.runs),
            best_seconds: read.best_seconds.number.map(|n| n.max(0.0) as u32),
            total_globe_sets: count(read.total_globe_sets),
            played_dates: played,
        }
    }

    /// A finished run folded in. A solved-out one counts as played and sets no best time.
    pub fn record(mut self, date_key: &str, time_seconds: u32, sets: u32, solver_used: bool) -> Self {
        let first = !self.played_dates.iter().any(|d| d == date_key);
        if first {
            self.runs += 1;
            self.total_globe_sets += sets;
            self.played_dates.push(date_key.to_owned());
        }
        if !solver_used && time_seconds > 0 {
            self.best_seconds = Some(self.best_seconds.map_or(time_seconds, |best| best.min(time_seconds)));
        }
        // A few hundred at most, nearly sorted.
        kit::js::sort_few(&mut self.played_dates, String::clone);
        self.played_dates.dedup();
        self.played_dates.drain(..self.played_dates.len().saturating_sub(MAX_PLAYED_DATES));
        self
    }

    /// Days in a row, ending today or yesterday.
    pub fn streak(&self, today: &str) -> u32 {
        let played = |day: &str| self.played_dates.iter().any(|d| d == day);
        let mut day = today.to_owned();
        if !played(&day) {
            day = day_before(&day);
            if !played(&day) {
                return 0;
            }
        }
        let mut streak = 0;
        while played(&day) {
            streak += 1;
            day = day_before(&day);
        }
        streak
    }
}

/// The day before `YYYY-MM-DD`, or nothing for what is no date.
pub fn day_before(date_key: &str) -> String {
    let mut parts = date_key.split('-').map(|part| part.parse::<i32>().unwrap_or(0));
    let [y, m, d] = [(); 3].map(|()| parts.next().unwrap_or(0));
    if !(1..=12).contains(&m) || d < 1 {
        return String::new();
    }
    let length = |y: i32, m: i32| match m {
        2 => 28 + i32::from(y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    let (y, m, d) = match (m, d) {
        (1, 1) => (y - 1, 12, 31),
        (_, 1) => (y, m - 1, length(y, m - 1)),
        _ => (y, m, d - 1),
    };
    let two = |n: i32| if n < 10 { ["0", &n.to_string()].concat() } else { n.to_string() };
    [y.to_string(), two(m), two(d)].join("-")
}
