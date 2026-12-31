//! The sums are the TypeScript's: `pnpm games:traces doctrine 4000` asks both that many seeds' worth of questions.

use std::collections::BTreeMap;
use std::path::Path;

use doctrine::engine::{self, Reactions};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Ask {
    Bar { xp: i64 },
    Reactions { names: Vec<String> },
    Label { action: String },
    Countdown { target: f64, now: f64 },
    Fixed { x: f64 },
    Heatmap { data: BTreeMap<String, i64>, today: i64, weeks: i64 },
    Instant { iso: String },
    Share { mode: String, correct: bool, score: i64, time: f64, difficulty: usize },
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Said {
    #[serde(skip_serializing_if = "Option::is_none")]
    rank: Option<String>,
    // Empty where there is no rank after, or no time left.
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    counts: Option<Reactions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    di: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    said: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cells: Option<Vec<Cell>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    day: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct Cell {
    date: String,
    count: i64,
    level: u8,
}

fn answer(ask: &Ask) -> Said {
    let mut said = Said::default();
    match ask {
        Ask::Bar { xp } => {
            let (next, width) = engine::progress(*xp);
            said.rank = Some(engine::rank(*xp).name.0.into());
            said.next = Some(next.map_or_else(String::new, |rank| rank.name.0.into()));
            said.width = Some(width);
        }
        Ask::Reactions { names } => {
            let counts = Reactions::of(names.iter().map(String::as_str));
            (said.di, said.counts) = (Some(counts.divisiveness()), Some(counts));
        }
        Ask::Label { action } => said.key = Some(engine::label_key(action).into()),
        Ask::Countdown { target, now } => {
            said.said = Some(engine::countdown(*target, *now).map_or_else(String::new, engine::clock))
        }
        Ask::Fixed { x } => said.said = Some(engine::fixed1(*x)),
        Ask::Heatmap { data, today, weeks } => {
            let cells = engine::heatmap(|date| data.get(date).copied().unwrap_or(0), *today, *weeks);
            said.cells =
                Some(cells.into_iter().map(|c| Cell { date: c.date, count: c.count, level: c.level }).collect());
        }
        Ask::Instant { iso } => {
            said.ms = engine::instant(iso);
            said.day = said.ms.map(engine::utc_day);
        }
        Ask::Share { mode, correct, score, time, difficulty } => {
            said.text = Some(engine::share_text(mode, *correct, *score, *time, *difficulty, "2026-12-30"));
        }
    }
    said
}

#[test]
fn every_answer_is_the_typescripts() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |_: &Said, ask: &Ask| Some(answer(ask)));
}
