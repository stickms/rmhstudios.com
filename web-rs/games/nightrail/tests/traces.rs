//! The engine is the TypeScript one: `pnpm games:traces nightrail 4000` rides that many runs in both.
//!
//! As `kit::trace`, but for a game of floats: the state after an act is a digest of every number's bits, so that
//! "equal" means to the last one and not as far as two printers of floats agree (`trace.ts` writes it the same way).

use std::io::{BufRead, BufReader};
use std::path::Path;

use nightrail::engine::game::{Event, Input, Run};
use nightrail::engine::{LEVELS, track};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Played {
    seed: i64,
    start: Run,
    acts: Vec<(Act, u32)>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
enum Act {
    Frames { dt: f64, n: u32, input: Input },
    Pause,
    Resume,
}

fn fnv(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

fn exact(value: &Value, out: &mut String) {
    match value {
        Value::Number(n) => {
            let n = n.as_f64().unwrap_or(f64::NAN);
            out.push_str(&format!("{:016x}", if n == 0.0 { 0 } else { n.to_bits() }));
        }
        Value::Array(all) => {
            out.push('[');
            for (i, one) in all.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                exact(one, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            out.push('{');
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            for (i, key) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(key).unwrap());
                out.push(':');
                exact(&map[*key], out);
            }
            out.push('}');
        }
        other => out.push_str(&other.to_string()),
    }
}

/// The state through the kit's own JSON.
fn written(run: &Run) -> Value {
    serde_json::from_str(&kit::json::write(run).expect("a state is JSON")).expect("a state is JSON")
}

/// The same act, by the Rust engine: the events of all its frames, or None when it is refused.
fn step(run: &mut Run, act: &Act) -> Option<Vec<Event>> {
    match act {
        Act::Pause => run.pause().then(|| run.events.clone()),
        Act::Resume => run.resume().then(|| run.events.clone()),
        Act::Frames { dt, n, input } => {
            let mut fed = *input;
            let mut events = Vec::new();
            for _ in 0..*n {
                run.step(&fed, *dt);
                events.extend_from_slice(&run.events);
                fed.trick = None;
            }
            Some(events)
        }
    }
}

#[test]
fn every_state_is_the_typescript_engines() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    let named = std::env::var("TRACES").unwrap_or_else(|_| file.display().to_string());
    let (mut games, mut acts, mut refused, mut ended) = (0, 0, 0, [0, 0]);
    for file in named.split(':') {
        let open = std::fs::File::open(file).unwrap_or_else(|error| panic!("{file}: {error}"));
        for line in BufReader::new(open).lines() {
            let game: Played = serde_json::from_str(&line.unwrap()).unwrap_or_else(|error| panic!("{file}: {error}"));
            let mut run = game.start;
            for (i, (act, expected)) in game.acts.iter().enumerate() {
                let before = run.clone();
                let heard = step(&mut run, act);
                let done = heard.is_some();
                let got = heard.map(|events| {
                    let mut seen = run.clone();
                    seen.events = events;
                    let mut text = String::new();
                    exact(&written(&seen), &mut text);
                    let digest = format!("{{\"d\":\"{:08x}\"}}", fnv(&text));
                    fnv(&digest)
                });
                assert!(
                    got.unwrap_or(0) == *expected,
                    "seed {}, act {i}: {act:?}\nfrom {}\nto {}",
                    game.seed,
                    written(&before),
                    written(&run)
                );
                acts += 1;
                if !done {
                    refused += 1;
                }
            }
            if run.over() {
                ended[usize::from(run.stats.finished)] += 1;
            }
            games += 1;
        }
    }
    println!(
        "{games} runs, {acts} acts ({refused} refused; {} wrecked, {} delivered): every state is the TypeScript engine's",
        ended[0], ended[1]
    );
    assert!(games > 0);
}

/// The picture's track is the React one's, within a millionth of a metre (`tables.ts` does not carry it: these are the
/// ends of `bakeTrack`, taken from the TypeScript).
#[test]
fn the_baked_track_ends_where_reacts_does() {
    let ends: Vec<[f64; 4]> = serde_json::from_str(include_str!("track.json")).unwrap();
    for (level, [x, y, z, heading]) in LEVELS.0.iter().zip(ends) {
        let last = *track::bake(level).last().unwrap();
        for (ours, theirs) in [(last.x, x), (last.y, y), (last.z, z), (last.heading, heading)] {
            assert!((ours - theirs).abs() < 1e-6, "line {}: {ours} is not {theirs}", level.id);
        }
    }
}
