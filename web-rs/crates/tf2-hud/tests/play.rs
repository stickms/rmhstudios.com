//! Keys, buttons and time, and what is wrong with files (`compare/play.ts`).

mod common;

use std::borrow::Cow;

use common::{base, compare, json};
use serde_json::{Value, json};
use tf2_hud::cond::Env;
use tf2_hud::gate::{low_ammo, weapon};
use tf2_hud::play::{Action, Tour, animations, interpret, press, tick};
use tf2_hud::scheme::Scheme;
use tf2_hud::state::State;
use tf2_hud::validate::{Code, Project, Severity, count, validate};

fn action(action: Action) -> Value {
    match action {
        Action::Back => json!({ "type": "back" }),
        Action::Page(page) => json!({ "type": "page", "page": page }),
        Action::Team(team) => json!({ "type": "team", "team": team, "then": "classselect" }),
        Action::Class(class) => json!({ "type": "class", "cls": class }),
        Action::Unknown(raw) => json!({ "type": "unknown", "raw": raw }),
    }
}

fn tour(ask: &Value) -> Value {
    let mut state: State = serde_json::from_value(ask["state"].clone()).unwrap();
    let mut tour = Tour::new(ask["page"].as_str().unwrap());
    let mut now = 0.0;
    let mut before: Option<State> = None;
    let steps = ask["acts"].as_array().unwrap().iter().map(|act| {
        let name = act[1].as_str().unwrap_or_default();
        let number = act[1].as_f64().unwrap_or_default();
        let said = match act[0].as_str().unwrap() {
            "key" => json!(tour.key(&mut state, name, now)),
            "tick" => {
                let patch = tick(&state, number);
                let changed = patch.is_some();
                state = state.clone().with(&patch.unwrap_or_default());
                json!(changed)
            }
            "time" => {
                now = number;
                assert_eq!(tour.due().is_some_and(|due| due <= now), tour.clone().settle(&mut state.clone(), now));
                tour.settle(&mut state, now);
                Value::Null
            }
            _ => json!(tour.run(interpret(Some(name)), &mut state)),
        };
        let events = animations(before.as_ref(), &state);
        before = Some(state.clone());
        let weapon = weapon(&state).map(|weapon| weapon.id);
        json!([said, state, tour.page, tour.back, events, low_ammo(&state), weapon])
    });
    steps.collect()
}

fn check(ask: &Value) -> Value {
    let env = Env::named(ask["env"].as_str().unwrap()).unwrap();
    let scheme = Scheme::read(&base("resource/clientscheme.res").unwrap(), env);
    let scope: Vec<&str> = ask["scope"].as_array().unwrap().iter().map(|path| path.as_str().unwrap()).collect();
    let is_text = |path: &str| [".res", ".txt", ".vmt"].iter().any(|end| path.ends_with(end));
    let read = |path: &str| {
        let own = ask["own"].get(path).map(|text| text.as_str().unwrap().to_owned());
        own.or_else(|| base(path).filter(|_| is_text(path))).map(Cow::Owned)
    };
    let project = Project {
        read: &read,
        size: &|path| ask["sizes"].get(path)?.as_f64(),
        exists: &|path| read(path).is_some(),
        scheme: &scheme,
        env,
    };
    let issues = validate(&scope, project);
    let all: Vec<_> = issues
        .iter()
        .map(|one| {
            let severity = match one.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Info => "info",
            };
            let code = match one.code {
                Code::Syntax => "syntax",
                Code::MissingBase => "missing-base",
                Code::UnknownFont => "unknown-font",
                Code::UnknownColor => "unknown-color",
                Code::UnknownBorder => "unknown-border",
                Code::MissingTexture => "missing-texture",
                Code::Misplaced => "misplaced",
                Code::UppercasePath => "uppercase-path",
                Code::Oversized => "oversized",
            };
            json!([severity, code, one.path, one.message, one.line, one.at])
        })
        .collect();
    json!([all, count(&issues)])
}

#[test]
fn a_hud_is_played_with_and_checked_as_the_typescript_does() {
    compare("play", |ask| {
        if let Some(all) = ask["commands"].as_array() {
            return all.iter().map(|raw| action(interpret(raw.as_str()))).collect();
        }
        if ask["scope"].is_array() {
            return check(ask);
        }
        let Some(key) = ask["press"].as_str() else { return tour(ask) };
        let state: State = serde_json::from_value(ask["state"].clone()).unwrap();
        press(&state, key).map_or(Value::Null, |pressed| {
            json!([json(state.with(&pressed.patch)), pressed.pulse.map(|pulse| (pulse.event, pulse.ms))])
        })
    });
}
