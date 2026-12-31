//! The engine and both generators are the TypeScript's: `pnpm games:traces synapse-storm 4000` plays that many runs in
//! both.

use std::path::Path;

use kit::js::mulberry32;
use serde::{Deserialize, Serialize};
use synapse_storm::engine::deterministic;
use synapse_storm::engine::dice::Dice;
use synapse_storm::engine::generator::{self, Now};
use synapse_storm::engine::run::{Env, Run, Say};
use synapse_storm::engine::types::{Category, Position, Puzzle};

#[derive(Clone, Serialize, Deserialize)]
struct Dealt {
    puzzle: Puzzle,
    at: f64,
    position: Position,
}

#[derive(Serialize, Deserialize)]
struct State {
    run: Run,
    said: Vec<Say>,
    #[serde(default)]
    wait: Option<f64>,
    dice: i32,
    #[serde(default)]
    dealt: Option<Dealt>,
}

#[derive(Debug, Deserialize)]
enum Act {
    Start {
        now: f64,
        #[serde(default)]
        custom: Option<Vec<Category>>,
    },
    Spawn {
        now: f64,
        hour: i64,
    },
    Tick {
        now: f64,
    },
    #[serde(rename_all = "camelCase")]
    Solve {
        id: String,
        correct: bool,
        now: f64,
    },
    Skip {
        id: String,
    },
    End {
        now: f64,
    },
    Menu {
        now: f64,
    },
    #[serde(rename_all = "camelCase")]
    Deal {
        seed: i64,
        index: i64,
        difficulty: f64,
        start_at: f64,
    },
    Solo {
        now: f64,
        hour: i64,
        category: Category,
        difficulty: f64,
    },
}

fn after(state: &State, act: &Act) -> State {
    let mut run = state.run.clone();
    let mut dice = state.dice;
    let (mut wait, mut dealt) = (None, None);
    let said = {
        let mut next = || mulberry32(&mut dice);
        let mut env = Env { now: 0.0, hour: 12, dice: Dice(&mut next), said: Vec::new() };
        match act {
            Act::Start { now, custom } => {
                env.now = *now;
                wait = run.start(custom.clone(), &mut env);
            }
            Act::Spawn { now, hour } => {
                (env.now, env.hour) = (*now, *hour);
                wait = run.spawn(&mut env);
            }
            Act::Tick { now } => {
                env.now = *now;
                run.tick(&mut env);
            }
            Act::Solve { id, correct, now } => {
                env.now = *now;
                run.solve(id, *correct, &mut env);
            }
            Act::Skip { id } => run.skip(id),
            Act::End { now } => {
                env.now = *now;
                run.end(&mut env);
            }
            Act::Menu { now } => {
                env.now = *now;
                run.menu(&mut env);
            }
            Act::Deal { seed, index, difficulty, start_at } => {
                dealt = Some(Dealt {
                    puzzle: deterministic::puzzle(*seed, *index, *difficulty),
                    at: deterministic::spawn_time(index % 90, *start_at),
                    position: deterministic::position(*index),
                });
            }
            Act::Solo { now, hour, category, difficulty } => {
                env.now = *now;
                let now = Now { state: &run.state, hour: *hour };
                let puzzle = generator::make(&mut env.dice, *category, generator::clamped(*difficulty), Some(now));
                run.made += 1;
                dealt = Some(Dealt { puzzle, at: 0.0, position: Position { x: 0.0, y: 0.0 } });
            }
        }
        env.said
    };
    State { run, said, wait, dice, dealt }
}

#[test]
fn every_state_is_the_typescript_engines() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |state: &State, act: &Act| Some(after(state, act)));
}
