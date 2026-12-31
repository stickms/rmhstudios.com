//! The sums are the TypeScript's: `pnpm games:traces rmhtype 4000` plays that many in both.

use std::path::Path;

use rmhtype::engine::{lessons, play, run, text};
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct Act {
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    now: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    date: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lesson: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    wpm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    accuracy: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    raw: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    day: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    by: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    samples: Option<Vec<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    elapsed: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    done: Option<Vec<String>>,
}

/// A character's key, its finger and the finger that holds Shift.
type Keys = (Option<String>, Option<String>, Option<String>);

/// What the page holds, as the trace says it. A step is every act again from the start, and the new one.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct State {
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    acts: Vec<Act>,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<run::Result>,
    #[serde(skip_serializing_if = "Option::is_none")]
    typed: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    done: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    body: Option<run::KeyStatsBody>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cleaned: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    finished: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    position: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    errors: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    samples: Option<Vec<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stats: Option<Vec<run::Stat>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    wpm: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    accuracy: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    time_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    drill: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    keys: Option<Vec<Keys>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stars: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    next: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    day: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    iso: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    solo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    daily: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ghost: Option<f64>,
}

fn after(state: &State, act: &Act) -> Option<State> {
    let mut acts = state.acts.clone();
    acts.push(act.clone());
    let mut new = State { kind: state.kind.clone(), text: state.text.clone(), acts, ..State::default() };
    match &*state.kind {
        "run" => {
            let mut typing = run::Run::new(new.text.as_deref()?);
            for act in &new.acts {
                match &act.key {
                    Some(key) => typing.type_key(key, act.at?),
                    None => typing.backspace(act.at?),
                }
            }
            let result = typing.result();
            new.body = run::key_stats_body(true, "dvorak", &result.key_stats);
            new.typed = Some(typing.typed.concat());
            new.done = Some(typing.done());
            new.result = Some(result);
        }
        "field" => {
            let passage = new.text.clone()?;
            let mut field = play::Field::new(&passage, 1_800_000_000_000.0);
            let mut last = None;
            for act in &new.acts {
                last = field.input(act.value.as_deref()?, passage.contains('\n'), act.now?, act.date?);
            }
            let change = last?;
            (new.position, new.errors) = (Some(change.position), Some(change.errors));
            if let Some(done) = change.done {
                (new.samples, new.stats) = (Some(done.samples), Some(done.stats));
                (new.wpm, new.accuracy, new.time_ms) = (Some(done.wpm), Some(done.accuracy), Some(done.time_ms));
            }
            (new.typed, new.finished) = (Some(field.typed), Some(field.finished));
        }
        "drill" => {
            let lesson = lessons::by_id(act.lesson.as_deref()?)?;
            let layout = lessons::layout_of(&lesson.id);
            let drill = lessons::drill(lesson, act.seed?);
            let finger = |f: Option<usize>| f.map(|f| lessons::FINGERS[f].to_owned());
            let mut chars: Vec<char> = Vec::new();
            for c in drill.chars() {
                if !chars.contains(&c) && chars.len() < 12 {
                    chars.push(c);
                }
            }
            new.keys = Some(
                chars
                    .iter()
                    .map(|&c| {
                        let base = lessons::base_key(layout, c).map(String::from);
                        (base, finger(lessons::finger(layout, c)), finger(lessons::shift_finger(layout, c)))
                    })
                    .collect(),
            );
            new.stars = Some(lessons::stars_for(act.wpm?, act.accuracy?, lesson));
            new.drill = Some(drill);
            let done = act.done.as_deref()?;
            let stars = |id: &str| if done.iter().any(|had| had == id) { 1 + id.len() as u32 % 3 } else { 0 };
            new.next = lessons::recommended(stars, layout).map(str::to_owned);
        }
        _ => {
            let raw = act.raw.as_deref()?;
            let day = act.day.as_deref()?;
            let said = |r: Result<String, text::Problem>| r.unwrap_or_else(|p| p.name().to_owned());
            new.title = Some(said(text::title(raw)));
            new.cleaned = Some(said(text::body(raw)));
            new.day = Some(text::shift_day(day, act.by?));
            new.iso = Some(text::iso_day(day));
            new.solo = Some(text::solo_result(act.wpm?, act.accuracy?, act.ms?));
            new.daily = Some(text::daily_result(&text::iso_day(day), act.wpm?, act.accuracy?));
            new.ghost = Some(run::ghost_position(act.samples.as_deref()?, act.elapsed?));
        }
    }
    Some(new)
}

#[test]
fn the_runs_are_the_typescripts() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/traces.jsonl");
    kit::trace::repeat(&file, |state: &State, act: &Act| after(state, act));
}
