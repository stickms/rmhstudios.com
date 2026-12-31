//! Streaks and statistics (`lib/daily-puzzles/stats.ts`, `local-rows.ts`), and the line under a finished puzzle
//! (`components/daily-puzzles/ModeStreakNote.tsx`).

use std::collections::{BTreeMap, BTreeSet};

use kit::{Html, Start, html, use_t};
use serde::{Deserialize, Serialize};

use crate::modes::{self, GLOBESET, LIGHTS_OUT, MODES};
use crate::persist::{self, LightsOutDay, Store, shapes};
use crate::seed::Day;

pub const STATS_PATH: &str = "/api/daily-puzzles/stats";

/// A run, as the statistics read it (`DailyStatRow`).
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub game_mode: String,
    pub date_key: String,
    pub score: f64,
    pub moves: Option<f64>,
    pub dnf: bool,
    pub time_seconds: Option<f64>,
}

/// One distribution bucket: from `min` up to and including `max` (none for no upper bound).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bucket {
    pub min: f64,
    pub max: Option<f64>,
    pub count: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ModeStats {
    pub mode: String,
    /// `score` (higher is better), `moves` or `time` (lower is better).
    pub metric: String,
    pub played: u32,
    pub solved: u32,
    pub solve_rate: f64,
    pub current_streak: u32,
    pub longest_streak: u32,
    pub best: Option<f64>,
    pub average: Option<f64>,
    pub distribution: Vec<Bucket>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DailyStats {
    pub current_streak: u32,
    pub longest_streak: u32,
    pub days_played: u32,
    pub total_solves: u32,
    pub modes: Vec<ModeStats>,
    /// Day -> the modes solved that day.
    pub days: BTreeMap<String, Vec<String>>,
    pub first_day: Option<String>,
}

pub fn metric_of(mode: &str) -> &'static str {
    match mode {
        LIGHTS_OUT => "moves",
        GLOBESET => "time",
        _ => "score",
    }
}

fn buckets(metric: &str) -> Vec<Bucket> {
    let starts: [f64; 8] = match metric {
        "moves" => [0.0, 6.0, 11.0, 16.0, 21.0, 31.0, 41.0, 61.0],
        "time" => [0.0, 60.0, 120.0, 180.0, 300.0, 600.0, 900.0, 1800.0],
        _ => [0.0, 125.0, 250.0, 375.0, 500.0, 625.0, 750.0, 875.0],
    };
    (0..8).map(|i| Bucket { min: starts[i], max: starts.get(i + 1).map(|next| next - 1.0), count: 0 }).collect()
}

/// The current and the longest run of days one after another. The current one may end today or yesterday.
pub fn streaks<'a>(days: impl IntoIterator<Item = &'a str>, today: Day) -> (u32, u32) {
    let set: BTreeSet<i64> = days.into_iter().filter_map(Day::parse).map(Day::number).collect();
    let mut longest = 0;
    let (mut run, mut last) = (0, None);
    for &day in &set {
        run = if last == Some(day - 1) { run + 1 } else { 1 };
        last = Some(day);
        longest = longest.max(run);
    }
    let mut cursor = today.number();
    if !set.contains(&cursor) {
        cursor -= 1;
    }
    let mut current = 0;
    while set.contains(&cursor) {
        current += 1;
        cursor -= 1;
    }
    (current, longest)
}

fn mode_stats(mode: &str, rows: &[&Row], today: Day) -> ModeStats {
    let metric = metric_of(mode);
    let solved: Vec<&&Row> = rows.iter().filter(|r| !r.dnf).collect();
    let values: Vec<f64> = solved
        .iter()
        .filter_map(|r| match metric {
            "moves" => r.moves,
            "time" => r.time_seconds,
            _ => Some(r.score),
        })
        .filter(|v| v.is_finite())
        .collect();
    let mut distribution = buckets(metric);
    for &v in &values {
        let mut i = distribution.len() - 1;
        while i > 0 && v < distribution[i].min {
            i -= 1;
        }
        distribution[i].count += 1;
    }
    let (current, longest) = streaks(solved.iter().map(|r| r.date_key.as_str()), today);
    let best = values.iter().copied().reduce(|a, b| if (metric == "score") == (b > a) { b } else { a });
    let average = (!values.is_empty())
        .then(|| (values.iter().fold(0.0, |a, b| a + b) / values.len() as f64 * 10.0 + 0.5).floor() / 10.0);
    ModeStats {
        mode: mode.to_owned(),
        metric: metric.to_owned(),
        played: rows.len() as u32,
        solved: solved.len() as u32,
        solve_rate: if rows.is_empty() { 0.0 } else { solved.len() as f64 / rows.len() as f64 },
        current_streak: current,
        longest_streak: longest,
        best,
        average,
        distribution,
    }
}

/// `computeDailyStats`.
pub fn compute(rows: &[Row], today: Day) -> DailyStats {
    let by_mode: Vec<Vec<&Row>> = MODES.iter().map(|m| rows.iter().filter(|r| r.game_mode == m.id).collect()).collect();
    let mut days: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut total = 0;
    for (mode, rows) in MODES.iter().zip(&by_mode) {
        for row in rows.iter().filter(|r| !r.dnf) {
            total += 1;
            days.entry(row.date_key.clone()).or_default().push(mode.id.to_owned());
        }
    }
    let (current, longest) = streaks(days.keys().map(String::as_str), today);
    DailyStats {
        current_streak: current,
        longest_streak: longest,
        days_played: days.len() as u32,
        total_solves: total,
        modes: MODES.iter().zip(&by_mode).map(|(m, rows)| mode_stats(m.id, rows, today)).collect(),
        first_day: days.keys().next().cloned(),
        days,
    }
}

/// `buildLocalRows`: the device's two stores as the server's rows. A day of Lights Out in both is its best run.
pub fn local_rows(store: &Store, lights_history: &[LightsOutDay]) -> Vec<Row> {
    let mut rows = Vec::new();
    for mode in MODES.iter().filter(|m| m.id != LIGHTS_OUT) {
        for (date_key, r) in store.completed(mode.id) {
            rows.push(Row {
                game_mode: mode.id.to_owned(),
                date_key,
                score: r.score,
                moves: None,
                dnf: mode.id == GLOBESET && shapes::GlobeSet::read(&r.result_json).solver_used,
                time_seconds: r.time_seconds,
            });
        }
    }
    let mut lights: Vec<Row> = Vec::new();
    let mut add = |date_key: String, moves: Option<f64>, dnf: bool| {
        let row = Row {
            game_mode: LIGHTS_OUT.to_owned(),
            date_key,
            score: 0.0,
            moves: if dnf { None } else { moves },
            dnf,
            time_seconds: None,
        };
        match lights.iter_mut().find(|had| had.date_key == row.date_key) {
            None => lights.push(row),
            Some(had) => {
                let better = (had.dnf && !dnf)
                    || (!dnf && !had.dnf && moves.is_some_and(|m| had.moves.is_none_or(|had| m < had)));
                if better {
                    *had = row;
                }
            }
        }
    };
    for (date_key, r) in store.completed(LIGHTS_OUT) {
        let shape = shapes::LightsOut::read(&r.result_json);
        add(date_key, Some(shape.moves.unwrap_or(r.score)), shape.dnf);
    }
    for day in lights_history {
        add(day.date_key.clone(), day.moves, day.dnf);
    }
    rows.append(&mut lights);
    rows
}

/// `readLocalRows`.
pub fn device_rows(start: &Start, store: &Store) -> Vec<Row> {
    local_rows(store, &persist::lights_out_history(start))
}

/// A mode's streak on this device, this run included.
pub fn mode_streak(rows: &[Row], mode: &str, today: Day) -> u32 {
    streaks(rows.iter().filter(|r| r.game_mode == mode && !r.dnf).map(|r| r.date_key.as_str()), today).0
}

/// A mode's streak as the server has it, from what [`STATS_PATH`] answered.
pub fn server_streak(stats: &DailyStats, mode: &str) -> u32 {
    stats.modes.iter().find(|m| m.mode == mode).map_or(0, |m| m.current_streak)
}

/// `ModeStreakNote`. `streak` is the larger of this device's and the server's.
pub fn streak_note(mode: &str, streak: u32) -> Html {
    let t = use_t("daily-stats");
    let line = t
        .count("mode-streak", "{{mode}} streak: {{count}} day", "{{mode}} streak: {{count}} days", streak.into())
        .replace("{{mode}}", modes::mode_title(t, mode));
    html! {
        p class="t-meta flex flex-wrap items-center justify-center gap-x-3 gap-y-1" {
            @if streak > 0 { span { (line) } }
            a href="/daily/stats" class="underline" { (t.s("see-statistics", "See statistics")) }
        }
    }
}
