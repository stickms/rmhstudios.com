//! Repeats the drives of the TypeScript engine (`trace.ts`, `pnpm games:traces velum2099`). A car's sines and powers are
//! not the same to the last bit in two languages, so numbers agree within a millionth and everything else exactly.

use std::io::{BufRead, BufReader};

use serde::Deserialize;
use serde_json::{Value, json};
use velum2099::engine::mission::Contract;
use velum2099::engine::save::{Data, Save};
use velum2099::engine::sim::{Input, Sim};
use velum2099::engine::story::{Modal, State};
use velum2099::engine::world::Hit;
use velum2099::engine::{At, Event};

#[derive(Deserialize)]
struct Drive {
    seed: i64,
    start: Start,
    acts: Vec<(Act, u32)>,
}

#[derive(Deserialize)]
struct Start {
    save: Data,
    best: i64,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Act {
    Step {
        step: Step,
        rolls: Vec<f64>,
        see: Value,
    },
    Choose {
        choose: String,
        rolls: Vec<f64>,
        see: Value,
    },
    Proceed {
        proceed: bool,
        rolls: Vec<f64>,
        see: Value,
    },
    Contract {
        contract: Contract,
        rolls: Vec<f64>,
        see: Value,
    },
    Stop {
        #[serde(rename = "stop")]
        _stop: bool,
        rolls: Vec<f64>,
        see: Value,
    },
    Start {
        start: Option<String>,
        rolls: Vec<f64>,
        see: Value,
    },
}

#[derive(Deserialize)]
struct Step {
    input: Input,
    dt: f64,
    frames: u32,
    warp: Option<(f64, f64)>,
    face: Option<f64>,
}

fn at(p: Option<At>) -> Value {
    p.map_or(Value::Null, |p| json!([p.x, p.z]))
}

fn see(sim: &Sim, events: &[Event]) -> Value {
    let (car, m) = (&sim.car, &sim.mission);
    let near = sim.world.collidables(car.pos[0], car.pos[2], 30.0);
    let sum: f64 = near.iter().map(|s| s.min[0] + s.max[2] + s.max[1]).sum();
    let cones: f64 = sim.world.chunks.iter().flat_map(|c| &c.cones).map(|c| c.pos[0] + c.pos[2]).sum();
    assert!(near.iter().all(|s| s.kind != Hit::Police));
    let story = sim.story.as_ref().map(|s| {
        let c = s.current.as_ref();
        json!({
            "state": match s.state {
                State::Idle => "idle",
                State::Running => "running",
                State::AwaitChoice => "awaitChoice",
                State::Done => "done",
                State::Failed => "failed",
            },
            "objective": s.obj_index,
            "label": s.label(),
            "cargo": s.cargo_integrity,
            "carrying": s.carrying,
            "got": c.map(|c| c.got),
            "held": c.map(|c| c.held),
            "timer": c.and_then(|c| c.timer),
            "race": c.map(|c| c.race_idx),
            "beacons": c.filter(|c| c.target.is_none())
                .map_or(Vec::new(), |c| c.beacons.iter().map(|b| json!([b.pos.x, b.pos.z, b.done])).collect()),
            "zones": c.map_or(0, |c| c.zones.len()),
            "ghost": c.and_then(|c| c.ghost),
        })
    });
    let events: Vec<Value> = events
        .iter()
        .map(|e| match e {
            Event::Toast(text, kind) => json!({ "toast": [text, kind.word()] }),
            Event::Dialogue(name, text, _) => json!({ "dialogue": [name_of(name), text] }),
            Event::Delivered { pickup_x, pickup_z, drop_x, drop_z, seconds, contract } => json!({ "delivered": {
                "pickupX": pickup_x, "pickupZ": pickup_z, "dropX": drop_x, "dropZ": drop_z,
                "seconds": seconds, "contract": contract } }),
            Event::ContractFailed => json!("contractFailed"),
        })
        .collect();
    let modal = sim.story.as_ref().and_then(|s| s.modal.as_ref()).map(|m| match m {
        Modal::Choice | Modal::Endings(_) => "choice",
        Modal::Ending(_) | Modal::Complete(_) => "next",
        Modal::Fail => "fail",
    });
    json!({
        "car": [car.pos[0], car.pos[1], car.pos[2], car.ry, car.velocity, car.lateral, car.steer, car.drift_angle,
            car.cooling.len()],
        "chunks": sim.world.chunks.len(),
        "near": near.len(),
        "sum": sum,
        "cones": cones,
        "traffic": sim.world.traffic.iter().map(|c| json!([c.x, c.z])).collect::<Vec<_>>(),
        "mission": {
            "credits": m.credits, "best": m.best, "combo": m.combo, "phase": m.phase, "heat": m.heat,
            "drug": m.is_drug, "target": at(m.target), "color": m.target_color, "timeLeft": m.time_left,
            "bust": m.bust_timer, "escape": m.escape_timer, "downed": m.cops_busted,
            "police": m.police.iter().map(|p| json!([p.x, p.y, p.z, p.rot, p.speed, p.hp])).collect::<Vec<_>>(),
        },
        "laser": { "heat": sim.weapon.heat, "over": sim.weapon.overheated,
            "bolts": sim.weapon.bolts.iter().filter(|b| b.alive).map(|b| json!([b.x, b.z])).collect::<Vec<_>>() },
        "story": story,
        "save": serde_json::to_value(&sim.save.data).unwrap_or_default(),
        "events": events,
        "modal": modal,
    })
}

/// The engine says a speaker by its id in the table's line; the panel by its name.
fn name_of(id: &str) -> String {
    velum2099::engine::STORY.speakers.into_iter().find(|s| *s.id == *id).map_or(id.to_owned(), |s| s.name.to_string())
}

fn differences(at: &str, rust: &Value, script: &Value, out: &mut Vec<String>) {
    match (rust, script) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
            if (a - b).abs() > 1e-6 * a.abs().max(1.0) {
                out.push(format!("  {at}: Rust {a}, TypeScript {b}"));
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))) {
                differences(&format!("{at}.{key}"), &rust[key], &script[key], out);
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                differences(&format!("{at}[{i}]"), a, b, out);
            }
        }
        _ if rust != script => out.push(format!("  {at}: Rust {rust}, TypeScript {script}")),
        _ => {}
    }
}

#[test]
fn the_same_drives_as_script() {
    let kept = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/traces.jsonl");
    let named = std::env::var("TRACES").unwrap_or_else(|_| kept.to_owned());
    let (mut drives, mut acts, mut frames) = (0, 0, 0_u64);
    for file in named.split(':') {
        let open = std::fs::File::open(file).unwrap_or_else(|e| panic!("{file}: {e}"));
        for line in BufReader::new(open).lines() {
            let drive: Drive = serde_json::from_str(&line.unwrap()).unwrap_or_else(|e| panic!("{file}: {e}"));
            let save = Save { data: drive.start.save, exists: true, dirty: false };
            let mut sim = Sim::new(drive.start.best, save);
            for (i, (act, _)) in drive.acts.iter().enumerate() {
                let rolls = match act {
                    Act::Step { rolls, .. }
                    | Act::Choose { rolls, .. }
                    | Act::Proceed { rolls, .. }
                    | Act::Contract { rolls, .. }
                    | Act::Stop { rolls, .. }
                    | Act::Start { rolls, .. } => rolls,
                };
                let mut taken = 0;
                let mut dice = || {
                    let roll = rolls.get(taken).copied();
                    taken += 1;
                    roll.unwrap_or_else(|| panic!("seed {}, act {i}: a draw the script did not make", drive.seed))
                };
                let mut out = Vec::new();
                let expected = match act {
                    Act::Step { step, see, .. } => {
                        if let Some((x, z)) = step.warp {
                            sim.car.pos[0] = x;
                            sim.car.pos[2] = z;
                        }
                        if let Some(ry) = step.face {
                            sim.car.ry = ry;
                        }
                        for _ in 0..step.frames {
                            sim.step(step.input, step.dt, &mut dice, &mut out);
                        }
                        frames += u64::from(step.frames);
                        see
                    }
                    Act::Choose { choose, see, .. } => {
                        sim.choose(choose, &mut dice, &mut out);
                        see
                    }
                    Act::Proceed { proceed, see, .. } => {
                        sim.proceed(*proceed, &mut dice, &mut out);
                        see
                    }
                    Act::Contract { contract, see, .. } => {
                        sim.take_contract(*contract, &mut out);
                        see
                    }
                    Act::Stop { see, .. } => {
                        sim.stop();
                        see
                    }
                    Act::Start { start, see, .. } => {
                        sim.start(start.as_deref(), &mut dice, &mut out);
                        see
                    }
                };
                let got = see(&sim, &out);
                let mut differs = Vec::new();
                differences("state", &got, expected, &mut differs);
                assert!(
                    differs.is_empty() && taken == rolls.len(),
                    "seed {}, act {i}: {taken} draws of {}\n{}",
                    drive.seed,
                    rolls.len(),
                    differs.join("\n")
                );
                acts += 1;
            }
            drives += 1;
        }
    }
    println!("{drives} drives, {acts} acts, {frames} frames: as the TypeScript engine, within a millionth");
    assert!(drives > 0);
}
