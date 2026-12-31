//! Animation scripts read and run (`compare/motion.ts`).

mod common;

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;

use common::{base, compare};
use serde_json::{Value as Json, json};
use tf2_hud::anim::{Act, Channel, Controller, Look, Rest, Script, Value, panels, style};
use tf2_hud::cond::Env;
use tf2_hud::js::{round, show};
use tf2_hud::pages;
use tf2_hud::props::{Props, Reading};
use tf2_hud::scheme::Scheme;

fn exactly(n: f64) -> String {
    format!("{:x}", (n + 0.0).to_bits())
}
fn nearly(n: f64) -> String {
    show(round(n * 1e9))
}

fn listed(script: &Script) -> Json {
    let all = script.events().iter().map(|event| {
        let steps = event.steps.iter().map(|step| {
            let start = exactly(step.start);
            match &step.act {
                Act::Animate { panel, variable, target, curve, duration } => {
                    let (param, duration) = (exactly(curve.param), exactly(*duration));
                    json!([start, "animate", panel, variable, target, curve.kind, param, duration])
                }
                Act::Run(event) => json!([start, "run", event]),
                Act::Stop(event) => json!([start, "stop", event]),
                Act::StopAnimation { panel, variable } => json!([start, "stopAnimation", panel, variable]),
                Act::StopPanel(panel) => json!([start, "stopPanel", panel]),
                Act::Show { panel, on } => json!([start, "visible", panel, on]),
            }
        });
        json!([event.name, steps.collect::<Vec<_>>()])
    });
    all.collect()
}

fn look(look: &Look, num: fn(f64) -> String) -> Json {
    let channels = [
        ("alpha", Channel::Alpha),
        ("fg", Channel::Fg),
        ("bg", Channel::Bg),
        ("x", Channel::X),
        ("y", Channel::Y),
        ("w", Channel::W),
        ("h", Channel::H),
        ("vis", Channel::Shown),
    ];
    let all = channels.into_iter().filter_map(|(name, channel)| {
        let value = match look.get(channel)? {
            Value::Number(n) => json!(num(n)),
            Value::Color(c) => json!([c.r, c.g, c.b, c.a]),
            Value::Side(side) => json!([side.prefix, num(side.value)]),
            Value::Shown(on) => json!(on),
        };
        Some((name.to_owned(), value))
    });
    Json::Object(all.collect())
}

fn run(ask: &Json, game: &Rc<Script>) -> Json {
    let script = ask["run"].as_str().map_or_else(|| game.clone(), |text| Rc::new(Script::read(text)));
    let env = Env::named(ask["env"].as_str().unwrap()).unwrap();
    let reading = Reading { env, minmode: ask["minmode"].as_bool().unwrap() };
    let page = pages::shown(ask["page"].as_str().unwrap()).unwrap();
    let panels = panels(&page.files, &|path| base(path).map(Cow::Owned), reading);
    let scheme = Scheme::read(&base("resource/clientscheme.res").unwrap(), env);
    let rest = Rest { panels: &panels, scheme: &scheme };
    let num = if ask["exact"].as_bool().unwrap() { exactly } else { nearly };
    let props = Props::from_pairs([("xpos", "10"), ("wide", "f0"), ("fgcolor", "Red"), ("other", "keep")]);
    let mut controller = Controller::new(script);
    let steps = ask["acts"].as_array().unwrap().iter().map(|act| {
        let name = act[1].as_str().unwrap_or_default();
        let said = match act[0].as_str().unwrap() {
            "fire" => Some(controller.fire(name, act[2].as_f64().unwrap())),
            "advance" => Some(controller.advance(act[1].as_f64().unwrap(), rest)),
            "stop" => {
                controller.stop(name);
                None
            }
            _ => {
                controller.reset();
                None
            }
        };
        let looks = controller.looks();
        let all = looks.iter().map(|(name, of)| {
            let dressed = style(looks).unwrap()("f.res", &name.to_uppercase(), props.clone());
            let keys: Vec<_> = dressed.keys().into_iter().map(|key| (key, dressed.get(key))).collect();
            json!([name, look(of, num), keys])
        });
        json!([said, controller.busy(), all.collect::<Vec<_>>()])
    });
    steps.collect()
}

#[test]
fn animations_are_read_and_run_as_the_typescript_does() {
    let game = Rc::new(Script::read(&base("scripts/hudanimations_tf.txt").unwrap()));
    compare("motion", |ask| {
        if let Some(text) = ask["text"].as_str() {
            return listed(&Script::read(text));
        }
        if let Some(file) = ask["file"].as_str() {
            return listed(&Script::read(&base(file).unwrap()));
        }
        if let Some(hud) = ask["hud"].as_object() {
            let hud: HashMap<_, _> = hud.iter().map(|(file, text)| (file.as_str(), text.as_str().unwrap())).collect();
            let read = |file: &str| hud.get(file).map(|text| (*text).to_owned()).or_else(|| base(file)).map(Cow::Owned);
            return Script::of(&read).as_ref().map_or(Json::Null, listed);
        }
        run(ask, &game)
    });
}
