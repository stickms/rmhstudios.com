//! The menus that a HUD draws, and which HUD that is (`compare/boards.ts`).

mod common;
#[path = "common/hud.rs"]
mod hud;

use common::compare;
use hud::{num, plain, read, scheme, screen, text, words, yes};
use serde_json::{Value, json};
use tf2_client::hud::State;
use tf2_client::panels::menus::{self, Action, Menu, Target, TeamChoice};
use tf2_client::panels::selection::Selection;
use tf2_client::panels::typing::Typing;
use tf2_client::panels::{Live, Moments, test, words as names};
use tf2_client::scene::Source;
use tf2_hud::cond::PC;
use tf2_hud::project::{File, Overlay};
use tf2_hud::scene::Scene;

fn class(class: Option<i32>) -> &'static str {
    let all = ["", "scout", "sniper", "soldier", "demoman", "medic", "heavy", "pyro", "spy", "engineer"];
    class.map_or("random", |class| all[class as usize])
}
fn team(team: TeamChoice) -> &'static str {
    match team {
        TeamChoice::Blue => "blue",
        TeamChoice::Red => "red",
        TeamChoice::Auto => "auto",
        TeamChoice::Spectator => "spectator",
    }
}
fn say(action: Action) -> String {
    match action {
        Action::Team(choice) => ["team ", team(choice)].concat(),
        Action::Class(choice) => ["class ", class(choice)].concat(),
        Action::Close => "close".into(),
        Action::Loadout => "loadout".into(),
    }
}
fn seen(scene: &Scene) -> Value {
    let mut scene = plain(scene, [(); 0]);
    scene["images"].as_array_mut().unwrap().sort_by_key(|image| text(image).to_owned());
    scene
}

fn answer(ask: &Value) -> Value {
    let of = &ask["menu"];
    let strings = words(&ask["words"]);
    let state: State = serde_json::from_value(of["state"].clone()).unwrap();
    let read = |path: &str| read(&ask["files"], menus::real_file(path));
    let source = Source { read: &read, scheme: scheme(), env: PC, minmode: yes(&ask["minmode"]), strings: &strings };
    let (test, moments) = (test::test_state(&state), Moments::default());
    let live = Live {
        state: &state,
        test: &test,
        source: &source,
        screen: screen(&of["screen"]),
        moments: &moments,
        still: true,
        keys: None,
        pda: None,
        measure: &|text, _| text.chars().count() as f64 * 5.0,
    };
    // The scoreboard's own copy of the wave has no clock: its lights go on and off, and nothing in it runs.
    let live = Live { still: false, ..live };
    let menu = Menu { live, hover: of["hover"].as_str() };
    let targets = |all: &[Target]| -> Vec<Value> {
        let one = |t: &Target| json!([t.id, t.name, t.rect, say(t.action), t.key, t.current, t.image]);
        all.iter().map(one).collect()
    };
    let (teams, doors) = menu.teams();
    let doors: Vec<_> =
        doors.iter().map(|door| json!({ "button": door.button, "model": door.model, "shut": door.shut })).collect();
    let (classes, chosen) = menu.classes(of["selected"].as_str(), of["team"].as_f64().map(|team| team as i32));
    let none: [(); 0] = [];
    json!({
        "shown": [
            { "scene": seen(&teams.scene), "targets": targets(&teams.targets), "doors": doors, "chosen": null },
            {
                "scene": seen(&classes.scene),
                "targets": targets(&classes.targets),
                "doors": none,
                "chosen": class(chosen),
            },
            { "scene": seen(&menu.casual_scoreboard()), "targets": none, "doors": none, "chosen": null },
        ],
        "mvm": state.mvm.is_some().then(|| seen(&menu.mvm_scoreboard())),
        "keys": menus::team_keys(&source).into_iter().map(|(key, choice)| json!([key, team(choice)])).collect::<Vec<_>>(),
    })
}

fn little(ask: &Value) -> Value {
    let kept = |own: Option<Selection>| own.map(|own| json!([own.write(), own.kept(), own.address()]));
    let link = text(&ask["link"]);
    json!([
        menus::action(text(&ask["command"])).map(say),
        kept(Selection::read(link)),
        kept(Selection::of_link(link)),
        names::map_name(text(&ask["map"])),
        menus::stand_in(text(&ask["path"]), num(&json!(3)) as i32),
    ])
}

fn typing(ask: &Value) -> Value {
    let mut typing = Typing::default();
    let base = |path: &str| ask["base"][path].as_str().map(Into::into);
    let states = ask["states"].as_array().unwrap().iter().map(|files| {
        let mut overlay = Overlay::default();
        for file in files.as_array().unwrap() {
            overlay.set(text(&file[0]), file[1].as_str().map(File::text));
        }
        let (out, waiting) = typing.take(&overlay, &base);
        let out: std::collections::BTreeMap<_, _> = out
            .iter()
            .map(|(path, file)| (path.to_string(), file.and_then(File::as_text).map(ToString::to_string)))
            .collect();
        json!([out, waiting])
    });
    states.collect()
}

#[test]
fn menus_are_as_the_typescript_draws_them() {
    compare("boards", |ask| {
        if ask["menu"].is_object() {
            answer(ask)
        } else if ask["states"].is_array() {
            typing(ask)
        } else {
            little(ask)
        }
    });
}
