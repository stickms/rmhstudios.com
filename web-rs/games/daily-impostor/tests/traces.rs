//! The generator, the rules and the share text are the TypeScript's: `pnpm games:traces daily-impostor 4000`.

use std::path::Path;

use daily::seed::Day;
use daily::share::Verdict;
use daily_impostor::engine::{Guesses, Puzzle, generate};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct State {
    puzzle: Puzzle,
    guesses: Guesses,
    share: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Act {
    date: String,
    rounds: Vec<Vec<usize>>,
}

fn play(act: &Act) -> State {
    let day = Day::parse(&act.date).unwrap();
    let puzzle = generate(day);
    let mut guesses = Guesses::default();
    for presses in &act.rounds {
        for &i in presses {
            guesses.toggle(&puzzle, i);
        }
        guesses.lock(&puzzle);
    }
    let results: Vec<Verdict> = puzzle
        .statements
        .iter()
        .map(|s| {
            if !puzzle.solution.iter().any(|x| x.is_fake && x.text == s.text) {
                Verdict::Real
            } else if guesses.found.contains(&s.text) {
                Verdict::FakeFound
            } else {
                Verdict::FakeMissed
            }
        })
        .collect();
    let score = guesses.done.unwrap_or(0);
    let share = daily::share::impostor(
        day.puzzle_number(),
        &puzzle.topic,
        &puzzle.topic_emoji,
        &results,
        score,
        if score == 100 { 1 } else { 2 },
    );
    State { puzzle, guesses, share }
}

#[test]
fn every_day_is_the_typescripts() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |_: &State, act: &Act| Some(play(act)));
}
