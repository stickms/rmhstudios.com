//! The generator, the rules and the share text are the TypeScript's: `pnpm games:traces daily-chainlink 4000`.

use std::path::Path;

use daily::seed::Day;
use daily_chainlink::engine::{Puzzle, associated, generate, score};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct State {
    puzzle: Puzzle,
    links: Vec<bool>,
    score: i64,
    share: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Act {
    date: String,
    chain: Vec<String>,
}

fn play(act: &Act) -> State {
    let day = Day::parse(&act.date).unwrap();
    let puzzle = generate(day);
    let full: Vec<&str> = [puzzle.start_word.as_str()]
        .into_iter()
        .chain(act.chain.iter().map(|w| w.trim()))
        .chain([puzzle.end_word.as_str()])
        .collect();
    let links: Vec<bool> = full.windows(2).map(|two| associated(two[0], two[1])).collect();
    let length = act.chain.len() + 2;
    let points = score(length);
    let share = daily::share::chainlink(
        day.puzzle_number(),
        &puzzle.start_word,
        &puzzle.end_word,
        length,
        points,
        puzzle.par_links,
    );
    State { puzzle, links, score: points, share }
}

#[test]
fn every_day_is_the_typescripts() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |_: &State, act: &Act| Some(play(act)));
}
