//! The sums are the TypeScript ones: `pnpm games:traces rmhcalculator 4000` does that many sets in both.

use std::path::Path;

use rmhcalculator::engine::types::Graph;
use rmhcalculator::engine::{js, keys, link, notebook, plot, typeset};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Act {
    Note(String),
    Math(String),
    /// The graph, the drawing's size, the pointer, a key and the point it is pressed at.
    Plot((String, f64, f64, f64, f64, String, usize, usize)),
    Link(String),
    Build((Vec<String>, Option<String>, Option<String>)),
    Num(String),
    Key((usize, String, String, bool)),
}

#[derive(Serialize, Deserialize)]
struct State {
    #[serde(skip_deserializing)]
    out: Value,
}

fn text(x: f64) -> Value {
    Value::String(if x.is_finite() { js::number(x) } else { x.to_string() })
}

fn texts(all: &[f64]) -> Value {
    all.iter().map(|x| text(*x)).collect()
}

fn point(p: &plot::RunPoint) -> Value {
    json!({ "i": p.i.to_string(), "x": text(p.x), "y": text(p.y) })
}

fn pair(at: Option<(usize, usize)>) -> Value {
    at.map_or(Value::Null, |(s, k)| json!([s.to_string(), k.to_string()]))
}

#[allow(clippy::too_many_arguments)]
fn geometry(graph: &Graph, width: f64, height: f64, px: f64, py: f64, key: &str, at: (usize, usize)) -> Value {
    let view = graph.view;
    let scale = plot::Scale::new(view, plot::Frame { width, height, left: 40.0, right: 20.0, top: 12.0, bottom: 31.0 });
    let x_ticks = plot::ticks_in_view(&graph.x_ticks, view.x_min, view.x_max);
    let placed = plot::placed(graph.series.iter().map(|s| s.points.as_slice()), view, &scale);
    let mut tags = Vec::new();
    let series: Vec<Value> = graph
        .series
        .iter()
        .map(|s| {
            let runs = plot::runs(&s.points);
            let last = plot::last_in_view(&s.points, view);
            tags.extend(last.map(|p| scale.sy(p.y)));
            let (eased, timing) = plot::timings(&runs, view, 2400.0, 1600.0);
            json!({
                "runs": runs.iter().map(|run| run.iter().map(point).collect::<Vec<_>>()).collect::<Vec<_>>(),
                "paths": runs.iter().map(|run| plot::run_path(run, &scale)).collect::<Vec<_>>(),
                "timing": {
                    "eased": eased,
                    "runs": timing.iter().map(|t| json!({ "delay": text(t.delay), "dur": text(t.dur) })).collect::<Vec<_>>(),
                },
                "last": last.as_ref().map(point),
            })
        })
        .collect();
    let positions: Vec<f64> = x_ticks.iter().map(|x| scale.sx(*x)).collect();
    let sizes: Vec<f64> = x_ticks.iter().map(|x| js::length(&plot::format_tick(*x)) as f64 * 7.8).collect();
    let kept = plot::fitting_labels(&positions, &sizes, 6.0);
    let nudged = plot::nudge_apart(&tags, 14.0, scale.y0 + 7.0, scale.y0 + scale.h - 7.0);
    let values: Vec<String> =
        graph.series.iter().flat_map(|s| s.points.iter().take(3).map(|(x, _)| plot::format_value(*x))).collect();
    let compact: Vec<Value> = rmhcalculator::engine::types::compact(graph)
        .series
        .iter()
        .map(|s| s.points.iter().map(|(x, y)| json!([text(*x), y.map(text)])).collect())
        .collect();
    json!({
        "xTicks": texts(&x_ticks),
        "minor": texts(&plot::minor_ticks(&graph.x_ticks, view.x_min, view.x_max)),
        "minorY": texts(&plot::minor_ticks(&graph.y_ticks, view.y_min, view.y_max)),
        "kept": kept.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "nudged": texts(&nudged),
        "series": series,
        "nearest": pair(plot::nearest(&placed, px, py)),
        "step": pair(plot::step(&placed, at, key)),
        "labels": x_ticks.iter().map(|x| plot::format_tick(*x)).collect::<Vec<_>>(),
        "values": values,
        "compact": compact,
    })
}

fn refused(reason: &str) -> Value {
    json!({ "ok": false, "reason": reason })
}

fn done(act: &Act) -> Value {
    let of = |value: &dyn erased| value.value();
    match act {
        Act::Note(body) => of(&notebook::evaluate(body)),
        Act::Math(source) => of(&typeset::typeset(source)),
        Act::Plot((graph, width, height, px, py, key, s, k)) => {
            let graph: Graph = kit::json::read(graph).expect("a graph");
            geometry(&graph, *width, *height, *px, *py, key, (*s, *k))
        }
        Act::Link(search) => match link::parse(search) {
            Ok(content) => json!({
                "ok": true,
                "functions": content.functions,
                "domain": content.domain.map(|d| json!({ "min": text(d.min), "max": text(d.max) })),
            }),
            Err(reason) => refused(reason),
        },
        Act::Build((functions, min, max)) => {
            let end = |text: &Option<String>| text.as_deref().and_then(|t| t.parse::<f64>().ok());
            let domain = end(min).zip(end(max)).map(|(min, max)| link::Domain { min, max });
            let content = link::Content { functions: functions.clone(), domain };
            json!(link::build("https://rmhstudios.com", &content))
        }
        Act::Num(n) => {
            let n: f64 = n.parse().expect("a number");
            let small = n.abs() < 1e20;
            // `toFixed` with one place is the only other count the trace asks for.
            json!({
                "tick": plot::format_tick(n),
                "value": plot::format_value(n),
                "string": js::number(n),
                "fixed": if small { js::fixed(n, 1) } else { String::new() },
                "two": if small { js::fixed(n, 2) } else { String::new() },
                "precision": js::precision(n, 8),
                "locale": js::locale(n, 0, 8),
                "money": js::locale(n, 2, 2),
            })
        }
        Act::Key((layout, from, key, ctrl)) => {
            let matrix = [keys::PAD.fn_narrow, keys::PAD.fn_wide, keys::PAD.main][*layout];
            json!({ "move": keys::step(matrix, from, key, *ctrl), "input": keys::for_input(key) })
        }
    }
}

/// What the kit's writer makes of a value, as the page would.
#[allow(non_camel_case_types)]
trait erased {
    fn value(&self) -> Value;
}
impl<T: Serialize> erased for T {
    fn value(&self) -> Value {
        serde_json::from_str(&kit::json::write(self).expect("JSON")).expect("JSON")
    }
}

#[test]
fn every_sum_is_the_typescripts() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |_: &State, act: &Act| {
        let out = done(act);
        if std::env::var("DBG").is_ok() {
            eprintln!("OUT {out}");
        }
        Some(State { out })
    });
}
