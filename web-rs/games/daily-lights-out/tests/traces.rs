//! The boards, the solver, the ratings and the share text are the TypeScript's:
//! `pnpm games:traces daily-lights-out 4000`.

use std::path::Path;

use daily::seed::Day;
use daily_lights_out::engine::{Grid, Shape};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct State {
    label: String,
    board: Grid,
    optimal: usize,
    grid: Grid,
    hinted: Option<Vec<(usize, usize)>>,
    moves: i64,
    solved: bool,
    share: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Act {
    date: String,
    presses: Vec<usize>,
    solve: bool,
    hint: bool,
}

fn play(act: &Act) -> State {
    let day = Day::parse(&act.date).unwrap();
    let shape = Shape::of_day(day);
    let board = shape.generate(day.seed().into());
    let optimal = shape.optimal(&board).unwrap();
    let cells = shape.cells();
    let mut grid = board.clone();
    let mut moves = 0;
    for &press in &act.presses {
        let (r, c) = cells[press % cells.len()];
        grid = shape.press(&grid, r, c);
        moves += 1;
    }
    let hinted = shape.solve(&grid);
    if act.solve {
        for &(r, c) in hinted.iter().flatten() {
            grid = shape.press(&grid, r, c);
            moves += 1;
        }
    }
    let solved = shape.dark(&grid);
    let share = daily::share::lights_out(&act.date, &shape.name(), moves, optimal as i64, !solved, act.hint);
    State { label: shape.name(), board, optimal, grid, hinted, moves, solved, share }
}

#[test]
fn every_day_is_the_typescripts() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |_: &State, act: &Act| Some(play(act)));
}
