//! Sight reading is the TypeScript's: `trace/sprint.ts` wrote these cases.

use std::path::Path;

use rmhmusic::engine::content::practice::CardRow;
use rmhmusic::engine::learn::schemas::{Instrument, VoiceRange};
use rmhmusic::engine::sprint::deal::deal_run;
use rmhmusic::engine::sprint::generate::{Prompt, daily_run, daily_seed, prompt_midis, utc_date};
use rmhmusic::engine::sprint::levels::LevelId;
use rmhmusic::engine::sprint::machine::{Event, Mode, Options, State};
use rmhmusic::engine::sprint::miss::miss;
use rmhmusic::engine::sprint::record::daily_streak;
use rmhmusic::engine::sprint::reviews::{item_id, reviews_of_run};
use rmhmusic::engine::sprint::saver::{DailyBody, FreeplayBody, StartBody};
use rmhmusic::engine::sprint::scoring::PromptResult;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

fn read<T: DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{e}: {v}"))
}

/// Script has one kind of number, and leaves out what Rust writes as absent.
fn plain(v: Value) -> Value {
    match v {
        Value::Number(n) => json!(n.as_f64()),
        Value::Array(a) => Value::Array(a.into_iter().map(plain).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, plain(v))).collect()),
        v => v,
    }
}

fn same(rust: impl Serialize, script: &Value, what: &str) {
    let rust = plain(serde_json::to_value(rust).unwrap());
    assert_eq!(rust, plain(script.clone()), "{what}");
}

fn thin(state: &State) -> Value {
    let mut v = serde_json::to_value(state).unwrap();
    let o = v.as_object_mut().unwrap();
    o.remove("prompts");
    o.remove("targets");
    let results = o.remove("results").unwrap();
    let results = results.as_array().unwrap();
    o.insert("answered".into(), json!(results.len()));
    o.insert("last".into(), results.last().cloned().unwrap_or(Value::Null));
    v
}

#[test]
fn every_case_is_the_typescripts() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/sprint.jsonl");
    let text = std::fs::read_to_string(&file).unwrap();
    let mut cases = 0;
    let mut events = 0;
    for (n, line) in text.lines().enumerate() {
        let c: Value = serde_json::from_str(line).unwrap();
        let at = format!("line {}", n + 1);
        match c["t"].as_str().unwrap() {
            "daily" => {
                let date = c["date"].as_str().unwrap();
                let instrument: Instrument = read(&c["instrument"]);
                let range: Option<VoiceRange> = read(&c["range"]);
                assert_eq!(u64::from(daily_seed(date)), c["seed"].as_u64().unwrap(), "{at}");
                let prompts = daily_run(date, instrument, range);
                same(&prompts, &c["prompts"], &at);
                same(prompts.iter().map(|p| prompt_midis(p, instrument)).collect::<Vec<_>>(), &c["targets"], &at);
                same(prompts.iter().map(item_id).collect::<Vec<_>>(), &c["ids"], &at);
            }
            "date" => assert_eq!(utc_date(c["now"].as_f64().unwrap()), c["date"].as_str().unwrap(), "{at}"),
            "deal" => {
                let mut state = c["seed"].as_i64().unwrap() as i32;
                let mut rand = move || kit::js::mulberry32(&mut state);
                let level: LevelId = read(&c["level"]);
                let rows: Vec<CardRow> = read(&c["rows"]);
                let count = c["count"].as_u64().unwrap() as usize;
                let now = c["now"].as_f64().unwrap();
                let prompts =
                    deal_run(level, count, &mut rand, read(&c["instrument"]), read(&c["range"]), &rows, now);
                same(prompts, &c["prompts"], &at);
            }
            "game" => {
                let mut state = State::new(Options {
                    prompts: read::<Vec<Prompt>>(&c["prompts"]),
                    mode: read::<Mode>(&c["mode"]),
                    scored: c["scored"].as_bool().unwrap(),
                    mic: c["mic"].as_bool().unwrap(),
                    instrument: read(&c["instrument"]),
                    learning: c["learning"].as_bool().unwrap(),
                });
                same(&state, &c["state"], &at);
                for (i, step) in c["steps"].as_array().unwrap().iter().enumerate() {
                    let event: Event = read(&step[0]);
                    let again = matches!(event, Event::Again { .. });
                    let before = state.clone();
                    let effects = state.step(event);
                    let what = format!("{at}, event {i}: {} from {}", step[0], thin(&before));
                    if again && state != before {
                        same(&state, &step[1], &what);
                    } else {
                        same(thin(&state), &step[1], &what);
                    }
                    same(effects, &step[2], &what);
                    events += 1;
                }
            }
            "miss" => {
                let prompt: Prompt = read(&c["prompt"]);
                let targets: Vec<i32> = read(&c["targets"]);
                let played: Vec<i32> = read(&c["played"]);
                let view = miss(&prompt, &targets, &played, read(&c["instrument"]), c["exact"].as_bool().unwrap());
                same(view, &c["view"], &at);
            }
            "reviews" => {
                let prompts: Vec<Prompt> = read(&c["prompts"]);
                let results: Vec<PromptResult> = read(&c["results"]);
                same(reviews_of_run(&prompts, &results), &c["reviews"], &at);
            }
            "sent" => {
                let results: Vec<PromptResult> = read(&c["results"]);
                let duration_ms: Option<f64> = read(&c["durationMs"]);
                let bodies = [
                    serde_json::to_value(FreeplayBody { level: read(&c["level"]), results: &results, duration_ms }),
                    serde_json::to_value(DailyBody { date: "2026-12-30", results: &results, duration_ms }),
                    serde_json::to_value(StartBody { date: "2026-12-30" }),
                ]
                .map(Result::unwrap);
                same(bodies, &c["bodies"], &at);
            }
            "streak" => {
                let dates: Vec<String> = read(&c["dates"]);
                let streak = daily_streak(&dates, c["today"].as_str().unwrap());
                assert_eq!(u64::from(streak), c["streak"].as_u64().unwrap(), "{at}");
            }
            other => panic!("{at}: {other}"),
        }
        cases += 1;
    }
    println!("{cases} cases, {events} events: all as the TypeScript");
    assert!(cases > 100 && events > 1000);
}
