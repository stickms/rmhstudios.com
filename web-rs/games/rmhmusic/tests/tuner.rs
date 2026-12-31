//! The tuner's machine and the note reader beside the TypeScript's, step for step (`trace/tuner.ts`).

use rmhmusic::engine::tuner::machine::{Event, Preset, State};
use rmhmusic::engine::tuner::read;
use serde_json::Value;

/// Equal, but for the last digits of a logarithm.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-7,
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

#[test]
fn the_machine_and_the_reader_do_as_the_typescript_does() {
    let text = include_str!("data/tuner.jsonl");
    let (mut runs, mut steps) = (0, 0);
    for line in text.lines() {
        let line: Value = serde_json::from_str(line).unwrap();
        if let Some(notes) = line["notes"].as_array() {
            for note in notes {
                let midi = note[0].as_f64().unwrap();
                assert_eq!(read::name(midi), note[1].as_str().unwrap());
                for (guitar, at) in [(false, 2), (true, 3)] {
                    let mine = serde_json::to_value(read::placement(midi, guitar)).unwrap();
                    assert_eq!(mine, note[at], "placement of {midi}, guitar {guitar}");
                }
            }
            continue;
        }
        let preset: Preset = serde_json::from_value(line["preset"].clone()).unwrap();
        let mut state = State::new(preset);
        for step in line["steps"].as_array().unwrap() {
            let event: Event = serde_json::from_value(step[0].clone()).unwrap();
            let before = state.clone();
            let changed = state.step(&event);
            let mine = serde_json::to_value(&state).unwrap();
            assert!(same(&mine, &step[1]), "run {runs}, step {steps}: {event:?} on {before:?}\n{mine}\n{}", step[1]);
            assert!(changed || state == before);
            steps += 1;
        }
        runs += 1;
    }
    assert!(runs >= 12 && steps > 2000, "{runs} runs, {steps} steps");
}
