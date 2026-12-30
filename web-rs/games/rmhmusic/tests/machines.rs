//! The lessons' machines beside the TypeScript's, event for event (`trace/machines.ts`). Questions are dealt here from
//! the same seeded draws.

use rmhmusic::engine::content::decks::{Card, build_session, deck};
use rmhmusic::engine::content::rhythm_patterns::rhythm_reading_patterns;
use rmhmusic::engine::input::events::Source;
use rmhmusic::engine::learn::schemas::VoiceRange;
use rmhmusic::engine::machines::*;
use rmhmusic::engine::theory::key_signatures::Key;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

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

fn value(of: impl Serialize) -> Value {
    serde_json::to_value(of).unwrap()
}

fn event<E: DeserializeOwned>(of: &Value) -> E {
    serde_json::from_value(of.clone()).unwrap_or_else(|error| panic!("{of}: {error}"))
}

/// `dice` of the trace.
fn dice(seed: i64) -> impl FnMut() -> f64 {
    let mut state = seed as i32;
    move || kit::js::mulberry32(&mut state)
}

/// Plays one run's events: `step` takes the event and says the state and the effects after it.
fn replay(run: &Value, start: Value, mut step: impl FnMut(&Value) -> (Value, Value)) -> usize {
    let at = format!("{} {}", run["m"], run["seed"]);
    assert!(same(&start, &run["start"]), "{at} start: Rust {start}, TypeScript {}", run["start"]);
    let steps = run["steps"].as_array().unwrap();
    for (i, taken) in steps.iter().enumerate() {
        let (state, effects) = step(&taken[0]);
        assert!(same(&state, &taken[1]), "{at} step {i} {}: Rust {state}, TypeScript {}", taken[0], taken[1]);
        assert!(same(&effects, &taken[2]), "{at} step {i} {}: Rust {effects}, TypeScript {}", taken[0], taken[2]);
    }
    steps.len()
}

fn key_word(k: &Key) -> String {
    let mode = if k.mode == rmhmusic::engine::theory::key_signatures::KeyMode::Major { "major" } else { "minor" };
    format!("{}{}:{mode}", k.tonic.letter.word(), k.tonic.accidental)
}

fn source(word: &str) -> Source {
    match word {
        "screen" => Source::Screen,
        "keys" => Source::Keys,
        "midi" => Source::Midi,
        _ => Source::Mic,
    }
}

fn lower(of: impl Serialize) -> Value {
    let text = value(of).to_string();
    let text = ["Screen", "Keys", "Midi", "Mic"]
        .iter()
        .fold(text, |t, w| t.replace(&format!("\"input\":\"{w}\""), &format!("\"input\":\"{}\"", w.to_lowercase())));
    serde_json::from_str(&text).unwrap()
}

fn reading_state(s: &rhythm_reading::State) -> Value {
    use rhythm_reading::Kind;
    let at = &s.at;
    let progress = json!({ "index": at.index, "misses": at.misses, "scores": at.scores, "heard": at.heard });
    let (mut out, with_progress) = match &s.kind {
        Kind::Asking { notice } => (json!({ "kind": "asking", "notice": notice }), true),
        Kind::Listening => (json!({ "kind": "listening" }), true),
        Kind::Preparing => (json!({ "kind": "preparing" }), true),
        Kind::CountingIn { beat } => (json!({ "kind": "counting-in", "beat": beat }), true),
        Kind::Tapping { beat, taps } => (json!({ "kind": "tapping", "beat": beat, "taps": taps }), true),
        Kind::Feedback { attempt } => {
            let scored = &attempt.scored;
            let notes: Vec<Value> = scored
                .notes
                .iter()
                .map(|n| json!({ "state": n.state.word(), "offsetMs": n.offset_ms, "points": n.points }))
                .collect();
            let attempt = json!({
                "score": scored.score, "notes": notes, "hits": scored.hits, "early": scored.early,
                "late": scored.late, "missed": scored.missed, "extras": scored.extras,
                "extraBeats": attempt.extra_beats, "passed": attempt.passed,
            });
            (json!({ "kind": "feedback", "attempt": attempt }), true)
        }
        Kind::Saving { attempt, score } => {
            (json!({ "kind": "saving", "attempt": attempt, "score": score, "scores": at.scores }), false)
        }
        Kind::Saved { score, stars } => {
            (json!({ "kind": "saved", "score": score, "stars": stars, "scores": at.scores }), false)
        }
        Kind::Failed { attempt, score } => {
            (json!({ "kind": "failed", "attempt": attempt, "score": score, "scores": at.scores }), false)
        }
        Kind::SignedOut { score } => (json!({ "kind": "signed-out", "score": score, "scores": at.scores }), false),
    };
    let map = out.as_object_mut().unwrap();
    map.insert("token".into(), json!(s.token));
    if with_progress {
        map.extend(progress.as_object().unwrap().clone());
    }
    out
}

mod rhythm_alias {
    pub type Event = rmhmusic::engine::machines::rhythm::ValueEvent;
}

/// A session machine: its state over its cards said as the trace says them.
macro_rules! session {
    ($run:ident, $module:ident, $state:expr, $card:expr, $step:expr) => {{
        let state = std::cell::RefCell::new($state);
        let view = || value(state.borrow().map($card, |a| a.clone()));
        replay($run, view(), |e| {
            let effects = $step(&mut state.borrow_mut(), event::<$module::Event>(e));
            (view(), value(effects))
        })
    }};
}

#[test]
fn every_machine_does_as_the_typescript_does() {
    let text = include_str!("data/machines.jsonl");
    let (mut runs, mut steps) = (0, 0);
    let mut seen = std::collections::BTreeSet::new();
    for line in text.lines() {
        let run: Value = serde_json::from_str(line).unwrap();
        let run = &run;
        let seed = run["seed"].as_i64().unwrap();
        let setup = &run["setup"];
        let flag = |name: &str| setup[name].as_bool().unwrap_or(false);
        let word = |name: &str| setup[name].as_str().unwrap_or("").to_owned();
        let learning = flag("learning");
        let m = run["m"].as_str().unwrap();
        seen.insert(m.to_owned());
        steps += match m {
            "find" => {
                let pool = find_note::pool(&word("mode"), flag("guitar"));
                let targets = find_note::deal(&pool, 10, &mut dice(seed));
                session!(run, find_note, find_note::State::new(targets), |c| *c, |s, e| find_note::step(s, e, learning))
            }
            "flash" => {
                let cards = build_session(deck(&word("deck")).unwrap(), 10, &mut dice(seed));
                session!(run, flashcards, flashcards::State::new(cards), |c: &Card| c.id.clone(), |s, e| {
                    flashcards::step(s, e, learning)
                })
            }
            "chord" => {
                let qs = play_chord::questions(&word("id"), &mut dice(seed));
                session!(run, play_chord, play_chord::State::new(qs), |q| (q.root, q.quality), play_chord::step)
            }
            "scale" => {
                let qs = play_scale::questions(&word("id"), flag("guitar"));
                session!(run, play_scale, play_scale::State::new(qs), |q| q.start, play_scale::step)
            }
            "keys" => {
                let qs = key_signature::questions(&word("id"), &mut dice(seed));
                session!(
                    run,
                    key_signature,
                    key_signature::State::new(qs),
                    |q| (key_word(&q.key), q.clef, q.choices.iter().map(key_word).collect::<Vec<_>>()),
                    key_signature::step
                )
            }
            "read-chords" => {
                let lesson = staff_chords::lesson(&word("id")).unwrap();
                let qs = staff_chords::questions(&word("id"), flag("bass"), &mut dice(seed), 10);
                session!(
                    run,
                    staff_chords,
                    staff_chords::State::new(qs),
                    |q| {
                        let notes: Vec<_> = q.notes.iter().map(|n| (n.written, n.accidental)).collect();
                        (q.clef, q.quality, q.inversion, q.midis.clone(), notes)
                    },
                    |s, e| staff_chords::step(s, e, lesson)
                )
            }
            "ear" => {
                let chord = word("kind") == "chord";
                let pool: Vec<String> = event(&setup["pool"]);
                let mut state = ear::initial(ear::deal(chord, &pool, 10, &mut dice(seed)));
                replay(run, value(&state), |e| {
                    let effects = match e["type"].as_str().unwrap() {
                        "replay" => match &state {
                            ear::State::Asking { index, .. } | ear::State::Feedback { index, .. } => {
                                let q = state.card().unwrap();
                                json!([{ "type": "play", "index": index, "kind": q.kind, "notes": q.notes }])
                            }
                            _ => json!([]),
                        },
                        "played" => {
                            state.played(e["index"].as_u64().unwrap() as usize);
                            json!([])
                        }
                        _ => value(ear::step(&mut state, event(e), learning)),
                    };
                    (value(&state), effects)
                })
            }
            "values" => {
                let qs = rhythm::deal_values(&mut dice(seed));
                session!(run, rhythm_alias, rhythm::ValueState::new(qs), |c| c.clone(), |s, e| {
                    rhythm::value_step(s, e, learning)
                })
            }
            "meter" => {
                let mut state = rhythm::meter_initial(rhythm::deal_meters(5, &mut dice(seed)));
                replay(run, value(&state), |e| {
                    let effects = match e["type"].as_str().unwrap() {
                        "replay" => match &state {
                            rhythm::MeterState::Asking { index, .. } | rhythm::MeterState::Feedback { index, .. } => {
                                let beats = state.card().unwrap().beats_per_bar;
                                json!([{ "type": "play", "index": index, "beatsPerBar": beats }])
                            }
                            _ => json!([]),
                        },
                        "played" => {
                            state.played(e["index"].as_u64().unwrap() as usize);
                            json!([])
                        }
                        _ => value(rhythm::meter_step(&mut state, event(e), learning)),
                    };
                    (value(&state), effects)
                })
            }
            "match" => {
                let cards = if flag("sing") {
                    match_note::sing_targets(&["second", "third", "fifth"], VoiceRange::Tenor, 10, &mut dice(seed))
                } else {
                    let pool = match_note::pool("match-white-keys", None);
                    pool.into_iter().map(|midi| match_note::Target { midi, from: None, interval: None }).collect()
                };
                let mut state = match_note::State::new(cards);
                replay(run, value(&state), |e| {
                    let effects = state.step(event(e));
                    (value(&state), value(effects))
                })
            }
            "tap" => {
                let latency = setup["latency"].as_f64().unwrap();
                let mut state = tap_beat::State::default();
                replay(run, value(&state), |e| {
                    let effects = state.step(event(e), latency);
                    (value(&state), value(effects))
                })
            }
            "reading" => {
                let patterns = rhythm_reading_patterns(&word("id")).unwrap();
                let latency = setup["latency"].as_f64().unwrap();
                let mut state = rhythm_reading::State::default();
                replay(run, reading_state(&state), |e| {
                    let effects = state.step(event(e), patterns, latency, learning);
                    (reading_state(&state), value(effects))
                })
            }
            "first" => {
                let mut state = first_note::State::default();
                replay(run, value(&state), |e| {
                    let effects = state.step(event(e));
                    (value(&state), value(effects))
                })
            }
            "calibration" => {
                let mut state = calibration::State::default();
                replay(run, value(&state), |e| {
                    let effects = state.step(event(e));
                    (value(&state), value(effects))
                })
            }
            "device" => {
                let mut state = device_lifecycle::State::default();
                replay(run, value(&state), |e| {
                    let effects = state.step(event(e));
                    (value(&state), value(effects))
                })
            }
            "choice" => {
                let mut state = input_choice::State::default();
                replay(run, lower(&state), |e| {
                    let e = match e["type"].as_str().unwrap() {
                        "choose" => input_choice::Event::Choose { input: source(e["input"].as_str().unwrap()) },
                        _ => event(e),
                    };
                    let effects = state.step(e);
                    (lower(&state), lower(effects))
                })
            }
            "holds" => {
                let mut state = key_holds::State::default();
                replay(run, value(&state), |e| {
                    let effects = state.step(event(e));
                    (value(&state), value(effects))
                })
            }
            "complete" => {
                let mut rows = Vec::new();
                let taken = run["rows"].as_array().unwrap();
                for row in taken {
                    let done = &row[0];
                    let body = learn_data::Body::new(
                        done["lessonId"].as_str().unwrap(),
                        done["stars"].as_f64().unwrap(),
                        done["score"].as_f64().unwrap(),
                    );
                    assert!(same(&value(&body), &row[1]), "body {done}: {} and {}", value(&body), row[1]);
                    rows = learn_data::complete_row(&rows, &body, done["at"].as_str().unwrap());
                    assert!(same(&value(&rows), &row[2]), "rows {done}: {} and {}", value(&rows), row[2]);
                }
                taken.len()
            }
            other => panic!("no machine {other}"),
        };
        runs += 1;
    }
    println!("{runs} runs, {steps} steps of {} machines equal", seen.len());
    assert_eq!(seen.len(), 18, "{seen:?}");
}
