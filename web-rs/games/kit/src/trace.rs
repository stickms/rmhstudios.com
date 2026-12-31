//! Repeats games the TypeScript engine played (`scripts/web-rs/traces.ts`) and holds every state to a hash of its own.
//! For a crate's `tests/traces.rs`.

use std::io::{BufRead, BufReader};
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Deserialize)]
struct Played<S, A> {
    seed: i64,
    start: S,
    acts: Vec<(A, u32)>,
    end: Value,
}

/// FNV-1a.
fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// Through the kit's own JSON, as a save goes.
fn canonical(state: &impl Serialize) -> Value {
    let text = crate::json::write(state).unwrap_or_else(|| panic!("a state is no JSON"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("a state is no JSON: {error}"))
}

/// Where two values differ, one line each.
fn differences(at: &str, rust: &Value, script: &Value, out: &mut Vec<String>) {
    match (rust, script) {
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys().filter(|key| !a.contains_key(*key))) {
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

/// Plays every game in `file`, or in those `TRACES` names. `step` is the engine: the state after an act, or None when
/// it is refused.
pub fn repeat<S, A>(file: &Path, step: impl Fn(&S, &A) -> Option<S>)
where
    S: DeserializeOwned + Serialize,
    A: DeserializeOwned + std::fmt::Debug,
{
    let named = std::env::var("TRACES").unwrap_or_else(|_| file.display().to_string());
    let (mut games, mut acts, mut refused) = (0, 0, 0);
    for file in named.split(':') {
        let open = std::fs::File::open(file).unwrap_or_else(|error| panic!("{file}: {error}"));
        for line in BufReader::new(open).lines() {
            let line = line.unwrap_or_else(|error| panic!("{file}: {error}"));
            let game: Played<S, A> =
                serde_json::from_str(&line).unwrap_or_else(|error| panic!("{file}, game {games}: {error}"));
            let mut state = game.start;
            for (i, (act, expected)) in game.acts.iter().enumerate() {
                let after = step(&state, act);
                let got = after.as_ref().map_or(0, |after| hash(&canonical(after).to_string()));
                if got != *expected {
                    let mut out = Vec::new();
                    // Only the last state came whole.
                    if i + 1 == game.acts.len()
                        && let Some(after) = &after
                    {
                        differences("state", &canonical(after), &game.end, &mut out);
                    }
                    panic!(
                        "seed {}, act {i} of {}: {act:?} from {}\n{}",
                        game.seed,
                        game.acts.len(),
                        canonical(&state),
                        out.join("\n")
                    );
                }
                acts += 1;
                match after {
                    Some(after) => state = after,
                    None => refused += 1,
                }
            }
            let saved = canonical(&state);
            let again = crate::json::read::<S>(&saved.to_string()).map(|state| canonical(&state));
            assert!(again == Some(saved), "seed {}: its last state is not read back as it was written", game.seed);
            games += 1;
        }
    }
    println!("{games} games, {acts} acts ({refused} refused): every state is the TypeScript engine's");
    assert!(games > 0);
}
