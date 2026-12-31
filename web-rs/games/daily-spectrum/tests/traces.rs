//! The generator, the rules and the share text are the TypeScript's: `pnpm games:traces daily-spectrum 4000`.

use std::path::Path;

use daily::persist::shapes;
use daily::seed::{Day, rng, shuffle};
use daily_spectrum::engine::{Puzzle, generate, score};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct State {
    puzzle: Puzzle,
    result: shapes::Spectrum,
    share: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Act {
    date: String,
    shuffle: i64,
}

fn play(act: &Act) -> State {
    let day = Day::parse(&act.date).unwrap();
    let puzzle = generate(day);
    let names: Vec<String> = puzzle.items.iter().map(|i| i.name.clone()).collect();
    let order = shuffle(&names, &mut rng(act.shuffle));
    let result = score(&order, &puzzle.solution);
    let squares: Vec<i64> = result.item_scores.iter().map(|s| s.score as i64).collect();
    let share = daily::share::spectrum(
        day.puzzle_number(),
        result.accuracy as i64,
        &squares,
        result.points as i64,
        &puzzle.label,
    );
    State { puzzle, result, share }
}

#[test]
fn every_day_is_the_typescripts() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |_: &State, act: &Act| Some(play(act)));
}
