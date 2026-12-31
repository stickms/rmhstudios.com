//! The shared parts are the TypeScript's: `trace.ts` writes what it does, and this repeats it.

use daily::modes::MODES;
use daily::persist::{self, PuzzleResult, Store, shapes};
use daily::seed::{self, Day};
use daily::stats;
use kit::headless::Stage;
use kit::json::Raw;
use kit::{Answer, Cx};
use serde_json::{Value, json};

fn traces() -> Value {
    serde_json::from_str(include_str!("parity.json")).unwrap()
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap()
}

/// Numbers are compared as numbers: `1` and `1.0` are one.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

fn written(value: &impl serde::Serialize) -> Value {
    serde_json::from_str(&kit::json::write(value).unwrap()).unwrap()
}

#[test]
fn the_list_of_modes() {
    let ours: Vec<Value> =
        MODES.iter().map(|m| json!([m.id, m.title, m.emoji, m.desc_key, m.desc, m.accent])).collect();
    assert_eq!(Value::from(ours), traces()["modes"]);
}

#[test]
fn the_day_and_the_draws() {
    let traces = traces();
    let days = traces["days"].as_array().unwrap();
    for d in days {
        let ms = d["ms"].as_f64().unwrap();
        let today = seed::today(ms);
        assert_eq!(today.key(), text(&d["key"]), "{ms}");
        assert_eq!(Day::parse(&today.key()), Some(today));
        assert_eq!(i64::from(today.seed()), d["seed"].as_i64().unwrap());
        assert_eq!(today.puzzle_number(), d["number"].as_i64().unwrap());
        assert_eq!(u64::from(today.weekday()), d["weekday"].as_u64().unwrap());
        assert_eq!(seed::ms_to_next_midnight(ms), d["left"].as_f64().unwrap(), "{ms}");
        assert_eq!(seed::iso(ms), text(&d["iso"]));
    }
    for d in traces["draws"].as_array().unwrap() {
        let mut rng = seed::rng(d["seed"].as_i64().unwrap());
        for want in d["draws"].as_array().unwrap() {
            // Each draw is a whole number of 2^-32nds; serde_json reads a float a bit off.
            assert_eq!(rng() * 4_294_967_296.0, (want.as_f64().unwrap() * 4_294_967_296.0).round());
        }
        let shuffled = seed::shuffle(&[0, 1, 2, 3, 4, 5, 6, 7], &mut rng);
        assert_eq!(written(&shuffled), d["shuffled"]);
    }
    println!("{} instants", days.len());
}

/// A page that does nothing but write runs.
struct Writes(Store);

#[derive(serde::Serialize, serde::Deserialize)]
enum Write {
    Sync(String, String),
    Save(String, String, String),
    Posted,
}

impl kit::Game for Writes {
    const ID: &'static str = "writes";
    const NAME: &'static str = "Writes";
    type Msg = Write;
    fn new(start: &kit::Start, _: &mut Cx<Write>) -> Self {
        Self(Store::load(start))
    }
    fn update(&mut self, msg: Write, cx: &mut Cx<Write>) {
        match msg {
            Write::Sync(mode, answer) => self.0.sync(cx, &mode, &Answer { status: 200, text: answer }),
            Write::Save(mode, date, result) => {
                let read = PuzzleResult::read(&Raw(result.clone()));
                assert_eq!(persist::raw(&read).0, result);
                self.0.finish(cx, &mode, &date, &read, true, |_, _| Write::Posted);
            }
            Write::Posted => {}
        }
    }
    fn view(&self) -> kit::Html {
        kit::html! {}
    }
}

#[test]
fn the_store_and_the_score_are_the_same_bytes() {
    let mut steps = 0;
    for case in traces()["stores"].as_array().unwrap() {
        let kept: Vec<(&str, &str)> = case["initial"].as_str().map(|t| (persist::KEY, t)).into_iter().collect();
        let mut stage = Stage::<Writes>::new(kit::Start::with(None, &kept));
        for step in case["steps"].as_array().unwrap() {
            let msg = match step["sync"].as_str() {
                Some(mode) => Write::Sync(mode.into(), text(&step["answer"]).into()),
                None => {
                    Write::Save(text(&step["save"]).into(), text(&step["date"]).into(), text(&step["result"]).into())
                }
            };
            stage.asked.clear();
            stage.send(msg);
            assert_eq!(stage.stored.get(persist::KEY).map(String::as_str), step["text"].as_str(), "{step}");
            assert_eq!(stage.asked.first().and_then(|a| a.body.as_deref()), step["body"].as_str(), "{step}");
            steps += 1;
        }
    }
    println!("{steps} writes");
}

#[test]
fn the_readers_of_results() {
    let traces = traces();
    let all = traces["read"].as_array().unwrap();
    for case in all {
        let raw = Raw(text(&case["raw"]).into());
        let (has, read) = match text(&case["mode"]) {
            "alibi" => (Some(shapes::Alibi::has(&raw)), written(&shapes::Alibi::read(&raw))),
            "chainlink" => (Some(shapes::Chainlink::has(&raw)), written(&shapes::Chainlink::read(&raw))),
            "outcast" => (Some(shapes::Outcast::has(&raw)), written(&shapes::Outcast::read(&raw))),
            "spectrum" => (Some(shapes::Spectrum::has(&raw)), written(&shapes::Spectrum::read(&raw))),
            "impostor" => (Some(shapes::Impostor::has(&raw)), written(&shapes::Impostor::read(&raw))),
            "globeset" => (None, written(&shapes::GlobeSet::read(&raw))),
            _ => (None, written(&shapes::LightsOut::read(&raw))),
        };
        assert_eq!(json!(has), case["has"], "{case}");
        assert!(same(&read, &case["read"]), "{case}: {read}");
    }
    println!("{} stored results", all.len());
}

#[test]
fn the_statistics() {
    for case in traces()["stats"].as_array().unwrap() {
        let store = Store::parse(case["store"].as_str());
        let history = kit::Start::with(None, &[(persist::LIGHTS_OUT_HISTORY_KEY, text(&case["history"]))]);
        let rows = stats::device_rows(&history, &store);
        let got = written(&stats::compute(&rows, Day::parse(text(&case["today"])).unwrap()));
        assert!(same(&got, &case["stats"]), "{}\nours: {got}\ntheirs: {}", case["store"], case["stats"]);
    }
}
