//! Seeded runs (`lib/arcade/`): the daily basket, the daily mutator and a shared seed, for a round alone.

use kit::{Start, json};
use serde::{Deserialize, Serialize};

use crate::engine::data::{Difficulty, RULES};
use crate::engine::round::Stats;

pub const ID: &str = "laundry-sort";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Free,
    Seed,
    Daily,
    Basket,
}

/// What the next round alone is played with.
#[derive(Clone, Debug)]
pub struct Plan {
    pub kind: Kind,
    pub seed: u32,
    /// The options that change it, as `standard-90`; the day, of a basket.
    pub variant: String,
    /// None: as the player chose.
    pub forced: Option<(Difficulty, i32)>,
    /// False once today's attempt is used.
    pub counted: bool,
}

impl Plan {
    pub fn seed_key(&self) -> String {
        [&self.seed.to_string(), ":", &self.variant].concat()
    }
}

/// What the address or the basket's card asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum Pending {
    Daily,
    /// For one round; the next is a free one.
    Basket,
    Seed {
        seed: u32,
        variant: String,
    },
}

pub fn pending(start: &Start) -> Option<Pending> {
    if start.query("daily") == Some("1") {
        return Some(Pending::Daily);
    }
    if start.query("basket") == Some("1") {
        return Some(Pending::Basket);
    }
    let seed: u32 = start.query("seed")?.parse().ok().filter(|seed| *seed > 0)?;
    let variant = start.query("v").filter(|v| !v.is_empty())?.to_owned();
    Some(Pending::Seed { seed, variant })
}

pub fn variant_of(difficulty: Difficulty, seconds: i32) -> String {
    [difficulty.word(), "-", &seconds.to_string()].concat()
}

/// `difficulty-seconds`, if there is such a round.
pub fn variant(word: &str) -> Option<(Difficulty, i32)> {
    let mut parts = word.split('-');
    let (difficulty, seconds) = (parts.next()?, parts.next()?.parse().ok()?);
    allowed(json::read(&json::write(difficulty)?)?, seconds)
}

fn allowed(difficulty: Difficulty, seconds: i32) -> Option<(Difficulty, i32)> {
    RULES.durations.contains(&seconds).then_some((difficulty, seconds))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Options {
    difficulty: Difficulty,
    duration_sec: i32,
}

#[derive(Deserialize)]
struct Modifier {
    id: String,
    options: json::Raw,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mutator {
    game_id: String,
    seed: f64,
    modifier: Modifier,
}

#[derive(Deserialize)]
struct Daily {
    counted: bool,
    mutator: Mutator,
}

#[derive(Deserialize)]
struct Today {
    day: String,
    seed: f64,
    options: Options,
}

#[derive(Deserialize)]
struct Started {
    counted: bool,
    basket: Today,
}

/// Of `POST /api/arcade/daily/start`, when today's mutator is this game's.
pub fn daily(answer: &str) -> Option<Plan> {
    let Daily { counted, mutator } = json::read(answer)?;
    if mutator.game_id != ID {
        return None;
    }
    let Options { difficulty, duration_sec } = json::read(&mutator.modifier.options.0)?;
    Some(Plan {
        kind: Kind::Daily,
        seed: mutator.seed as u32,
        variant: mutator.modifier.id,
        forced: Some(allowed(difficulty, duration_sec)?),
        counted,
    })
}

/// Of `POST /api/arcade/basket/start`.
pub fn basket(answer: &str) -> Option<Plan> {
    let Started { counted, basket } = json::read(answer)?;
    let Options { difficulty, duration_sec } = basket.options;
    Some(Plan {
        kind: Kind::Basket,
        seed: basket.seed as u32,
        variant: basket.day,
        forced: Some(allowed(difficulty, duration_sec)?),
        counted,
    })
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Named {
    pub name: Option<String>,
    pub handle: Option<String>,
}

impl Named {
    /// The name, or the handle.
    pub fn shown(&self) -> &str {
        self.name.as_deref().or(self.handle.as_deref()).unwrap_or("?")
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Row {
    pub rank: i32,
    pub score: f64,
    pub is_me: bool,
    pub user: Named,
}

/// A small board: of a seed, or of today's basket with whether the reader took their attempt.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Board {
    pub board: Vec<Row>,
    pub mine: Option<Mine>,
}

#[derive(Deserialize)]
pub struct Mine {}

#[derive(Deserialize)]
pub struct Filed {
    pub counted: bool,
}

/// `POST /api/arcade/runs`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub kind: &'static str,
    pub game_id: &'static str,
    pub seed_key: String,
    pub score: i32,
    pub detail: Detail,
}

#[derive(Serialize)]
pub struct Detail {
    pub sorted: i32,
}

/// `POST /api/arcade/basket/finish`.
#[derive(Serialize)]
pub struct Basket {
    pub score: i32,
    pub detail: Counts,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub sorted: i32,
    pub wrong: i32,
    pub missed: i32,
    pub best_combo: i32,
}

impl From<Stats> for Counts {
    fn from(stats: Stats) -> Self {
        Self { sorted: stats.sorted, wrong: stats.wrong, missed: stats.missed, best_combo: stats.best_combo }
    }
}

/// `2026-12-30`, of milliseconds since 1970 (UTC).
pub fn day_of(clock: f64) -> String {
    // Howard Hinnant's `civil_from_days`.
    let z = (clock / 86_400_000.0).floor() as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + i64::from(month <= 2);
    let two = |n: i64| [if n < 10 { "0" } else { "" }, &n.to_string()].concat();
    [&year.to_string(), "-", &two(month), "-", &two(day)].concat()
}

/// What is copied of a basket: its day, its score and thirty squares, green for the sorted, red for a wrong bin and
/// yellow for the missed.
pub fn basket_text(day: &str, stats: &Stats, url: &str) -> String {
    let cells = 30;
    let all = f64::from((stats.sorted + stats.wrong + stats.missed).max(1));
    let part = |n: i32| kit::js::round(f64::from(n) / all * f64::from(cells));
    let green = part(stats.sorted);
    let red = part(stats.wrong).min(cells - green);
    let mut grid = String::new();
    for i in 0..cells {
        if i > 0 && i % 6 == 0 {
            grid.push('\n');
        }
        grid.push(if i < green {
            '🟩'
        } else if i < green + red {
            '🟥'
        } else {
            '🟨'
        });
    }
    let combo =
        if stats.best_combo > 0 { [" · best combo ", &stats.best_combo.to_string()].concat() } else { String::new() };
    ["Laundry Sort Basket ", day, "\n", &stats.score.to_string(), " pts", &combo, "\n", &grid, "\n", url].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_variants() {
        assert_eq!(
            [0.0, 951_782_400_000.0, 1_798_588_800_000.0].map(day_of),
            ["1970-01-01", "2000-02-29", "2026-12-30"]
        );
        assert_eq!(variant("frantic-60"), Some((Difficulty::Frantic, 60)));
        assert!(variant("frantic-61").is_none() && variant("easy-60").is_none() && variant("frantic").is_none());
    }

    #[test]
    fn a_basket_is_thirty_squares() {
        let stats = Stats { score: 960, best_combo: 4, sorted: 6, wrong: 2, missed: 4, ..Stats::default() };
        let text = basket_text("2026-12-30", &stats, "https://x");
        let rows = "🟩🟩🟩🟩🟩🟩\n🟩🟩🟩🟩🟩🟩\n🟩🟩🟩🟥🟥🟥\n🟥🟥🟨🟨🟨🟨\n🟨🟨🟨🟨🟨🟨";
        assert_eq!(text, format!("Laundry Sort Basket 2026-12-30\n960 pts · best combo 4\n{rows}\nhttps://x"));
    }
}
