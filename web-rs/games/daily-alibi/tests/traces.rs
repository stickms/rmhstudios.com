//! The generator, the accusations and the share text are the TypeScript's: `pnpm games:traces daily-alibi 4000`.

use std::path::Path;

use daily::seed::Day;
use daily_alibi::engine::{Case, Puzzle, generate};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct State {
    puzzle: Puzzle,
    case: Case,
    score: i64,
    share: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Act {
    date: String,
    picks: Vec<usize>,
    seconds: i64,
}

fn play(act: &Act) -> State {
    let day = Day::parse(&act.date).unwrap();
    let puzzle = generate(day);
    let mut case = Case::default();
    let mut score = 0;
    for &pick in &act.picks {
        let name = puzzle.suspects[pick].name.clone();
        if let Some(points) = case.accuse(&puzzle, &name, act.seconds) {
            score = points;
        }
    }
    let share = daily::share::alibi(
        day.puzzle_number(),
        case.solved,
        case.guesses.len(),
        act.seconds,
        score,
        &puzzle.difficulty,
    );
    State { puzzle, case, score, share }
}

#[test]
fn every_day_is_the_typescripts() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |_: &State, act: &Act| Some(play(act)));
}
