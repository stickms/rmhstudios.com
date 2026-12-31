//! The engine is the TypeScript one: `pnpm games:traces hearthworks 4000` plays that many games in both.

use std::path::Path;

use hearthworks::engine::data::MILESTONES;
use hearthworks::engine::ids::ItemId;
use hearthworks::engine::{Command, Event, World, create_world, step_world};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Serialize, Deserialize)]
struct State {
    world: World,
    /// What the last act said happened. Not read back: the last act of a game says nothing.
    #[serde(skip_deserializing)]
    events: Vec<Value>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Act {
    Create { seed: f64, size: f64 },
    Step { dt: f64, cmds: Vec<Command> },
    Boost { player: String, money: i64, stock: i64, heat: Option<i64>, reached: bool, population: Option<i64> },
}

/// A building, a worker or an officer is told by its number (`trace.ts`).
fn told(event: &Event) -> Value {
    match event {
        Event::Placed { building } => json!({ "type": "placed", "building": building.id }),
        Event::Hired { worker } => json!({ "type": "hired", "worker": worker.id }),
        Event::OfficerSpawned { officer } => json!({ "type": "officerSpawned", "officer": officer.id }),
        other => serde_json::to_value(other).unwrap_or(Value::Null),
    }
}

fn after(state: &State, act: &Act) -> Option<State> {
    let mut world = state.world.clone();
    let mut events = Vec::new();
    match act {
        Act::Create { seed, size } => world = create_world(*seed, *size),
        Act::Step { dt, cmds } => events = step_world(&mut world, *dt, cmds).iter().map(told).collect(),
        Act::Boost { player, money, stock, heat, reached, population } => {
            let p = world.players.get_mut(player)?;
            p.money = *money;
            for &item in ItemId::ALL {
                p.inventory.insert(item, *stock);
            }
            if let Some(heat) = heat {
                p.heat = *heat;
            }
            if *reached {
                for m in MILESTONES.0 {
                    if !world.city.reached.iter().any(|id| id == m.id.0) {
                        world.city.reached.push(m.id.0.to_owned());
                    }
                }
            }
            if let Some(population) = population {
                world.city.population = *population;
            }
            world.city.dirty = true;
        }
    }
    Some(State { world, events })
}

#[test]
fn every_state_is_the_typescript_engines() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, after);
}
