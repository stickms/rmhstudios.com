//! The generator, the rules and the share text are the TypeScript's: `pnpm games:traces daily-outcast 4000`.

use std::path::Path;

use daily::seed::Day;
use daily_outcast::engine::{MAX_SCORE, Puzzle, generate, score};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct State {
    puzzle: Puzzle,
    correct: Vec<bool>,
    score: i64,
    share: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Act {
    date: String,
    picks: Vec<usize>,
}

fn play(act: &Act) -> State {
    let day = Day::parse(&act.date).unwrap();
    let puzzle = generate(day);
    let correct: Vec<bool> = act
        .picks
        .iter()
        .zip(&puzzle.rounds)
        .map(|(&pick, round)| round.items[pick].name == round.solution.outcast_name)
        .collect();
    let points = score(&correct);
    let share = daily::share::outcast(day.puzzle_number(), &correct, points, MAX_SCORE);
    State { puzzle, correct, score: points, share }
}

#[test]
fn every_day_is_the_typescripts() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |_: &State, act: &Act| Some(play(act)));
}
