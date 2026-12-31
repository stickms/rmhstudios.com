//! Scenes, and what the game would have on the screen (`compare/scene.ts`).

mod common;

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;

use common::{base, compare};
use serde_json::{Value, json};
use tf2_hud::cond::Env;
use tf2_hud::js::Named;
use tf2_hud::language::Tokens;
use tf2_hud::layout::{Rect, Screen};
use tf2_hud::placeholders::placeholder;
use tf2_hud::props::Props;
use tf2_hud::scene::{self, Context, Embed};
use tf2_hud::scheme::Scheme;
use tf2_hud::state::State;
use tf2_hud::{gate, kv::Doc};

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}
fn list(value: &Value) -> &[Value] {
    value.as_array().unwrap()
}
fn texts(value: &Value) -> Vec<String> {
    list(value).iter().map(|one| text(one).to_owned()).collect()
}
fn pairs(value: &Value) -> impl Iterator<Item = (&str, &str)> {
    value.as_object().into_iter().flatten().map(|(key, value)| (key.as_str(), text(value)))
}
fn props(value: &Value) -> Props {
    Props::from_pairs(pairs(value))
}

/// The game's own files, each read from the disk once.
fn file(path: &str) -> Option<&'static str> {
    thread_local!(static HAD: RefCell<HashMap<String, Option<&'static str>>> = RefCell::default());
    HAD.with_borrow_mut(|had| {
        *had.entry(path.to_owned()).or_insert_with(|| base(path).map(|text| &*Box::leak(text.into_boxed_str())))
    })
}

fn embed(value: &Value) -> Embed {
    let at = &value["at"];
    let n = |key: &str| at[key].as_f64().unwrap();
    Embed {
        file: text(&value["file"]).to_owned(),
        at: at.is_object().then(|| Rect { x: n("x"), y: n("y"), w: n("w"), h: n("h") }),
        vars: pairs(&value["vars"]).map(|(key, value)| (key.to_owned(), value.to_owned())).collect(),
        panels: value["panels"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), props(v))).collect(),
    }
}

fn answer(ask: &Value, scheme: &Scheme) -> Value {
    let state: State = serde_json::from_value(ask["state"].clone()).unwrap();
    let env = Env::named(text(&ask["env"])).unwrap();
    let is = |key: &str| ask[key].as_bool().unwrap();
    let read = |path: &str| ask["texts"][path].as_str().or_else(|| file(path)).map(Cow::Borrowed);
    let of_state = |file: &str, name: &str| gate::gate(&state, file, name);
    let progress = |file: &str, name: &str| gate::progress(&state, file, name);
    let find = |of: &str, file: &str, at: &str| {
        list(&ask[of]).iter().find(|one| one[0] == file && one[1] == at).map(|one| one[2].clone())
    };
    let set = |file: &str, path: &[String]| find("set", file, &path.join("/")).map(|keys| props(&keys));
    let style = |_: &str, name: &str, own: Props| {
        let name = name.to_lowercase();
        match list(&ask["style"]).iter().find(|one| one[0] == name.as_str()) {
            Some(over) => props(&over[1]).over(own),
            None => own,
        }
    };
    let embeds = |file: &str, name: &str| -> Vec<Embed> {
        find("embeds", file, name).map(|all| list(&all).iter().map(embed).collect()).unwrap_or_default()
    };
    let vars = gate::vars(&state);
    let strings: Tokens = pairs(&ask["words"]).map(|(key, says)| (key.to_owned(), says.to_owned())).collect();
    let [shown, off, on, files] = ["shown", "off", "on", "files"].map(|key| texts(&ask[key]));
    let playing = !is("bare");
    let screen = Screen { w: ask["screen"][0].as_f64().unwrap(), h: ask["screen"][1].as_f64().unwrap() };
    let ctx = Context {
        env,
        minmode: is("minmode"),
        show_hidden: is("hidden"),
        force_shown: &shown,
        force_hidden: &off,
        vars: &vars,
        strings: Some(&strings),
        progress: state.progress / 100.0,
        progress_for: playing.then_some(&progress),
        gate: playing.then_some(&of_state),
        player: playing.then_some((state.player_class, state.team)),
        style: Some(&style),
        set: Some(&set),
        conditions: &on,
        embeds: Some(&embeds),
        armed: ask["armed"].as_str(),
        ..Context::new(&read, scheme, screen)
    };
    let files: Vec<_> = files.iter().map(String::as_str).collect();
    let scene = scene::build(&ctx, &files);
    let hits: Vec<_> = list(&ask["points"])
        .iter()
        .map(|at| scene.hit(at[0].as_f64().unwrap(), at[1].as_f64().unwrap()).map(|panel| &panel.id))
        .collect();
    let inside = |path: &&str| scene::embedded_files(&Doc::read(read(path).unwrap_or_default()), env);
    json!({
        "scene": scene,
        "hits": hits,
        "cells": scene::backpack_cells(&scene, &read, env),
        "bases": scene::base_closure(&files, &read),
        "inside": files.iter().map(inside).collect::<Vec<_>>(),
    })
}

fn facts(ask: &Value) -> Value {
    let state: State = serde_json::from_value(ask["state"].clone()).unwrap();
    let names = list(&ask["names"]).iter().map(text).map(|name| {
        let class = scene::class_hint(name).map_or("heavy", |class| class.word());
        json!([placeholder(name), class, scene::shows(name).is_some()])
    });
    let gates = list(&ask["asked"]).iter().map(|one| {
        let (file, name) = (text(&one[0]), text(&one[1]));
        json!([gate::gate(&state, file, name), gate::progress(&state, file, name)])
    });
    json!({
        "names": names.collect::<Vec<_>>(),
        "gates": gates.collect::<Vec<_>>(),
        "vars": gate::vars(&state),
        "weapon": gate::weapon(&state).map(|weapon| weapon.id),
        "low": gate::low_ammo(&state),
    })
}

#[test]
fn scenes_are_the_typescripts() {
    let schemes = RefCell::new(HashMap::new());
    compare("scene", |ask| {
        if ask["names"].is_array() {
            return facts(ask);
        }
        let env = text(&ask["env"]);
        let mut schemes = schemes.borrow_mut();
        let read = || Scheme::read(file("resource/clientscheme.res").unwrap(), Env::named(env).unwrap());
        let scheme = schemes.entry(env.to_owned()).or_insert_with(read);
        if ask["scheme"] == true { answer(ask, scheme) } else { answer(ask, &Scheme::default()) }
    });
}

fn build(files: &[(&str, &str)]) -> scene::Scene {
    let read = |path: &str| files.iter().find(|(had, _)| *had == path).map(|(_, text)| Cow::Borrowed(*text));
    let scheme = Scheme::default();
    let ctx = Context::new(&read, &scheme, Screen { w: 640.0, h: 480.0 });
    scene::build(&ctx, &[files[0].0])
}

/// A HUD may be anybody's, and what it says must not stop the page.
#[test]
fn files_made_to_harm_end() {
    let deep = |open: &str, times: usize| ["x { ", &open.repeat(times), &"} ".repeat(times), "}"].concat();
    let panel = "p { ControlName Panel wide 9 tall 9 freezepanelhealth { ControlName Panel wide 9 tall 9 ";
    assert!(build(&[("a", &deep(panel, 5000))]).nodes.len() > 50);

    // Two files that have each other in them, a hundred times and deep down.
    let many =
        |name: &str| ["x { ", &[name, " { ControlName Panel wide 9 tall 9 } "].concat().repeat(200), "}"].concat();
    let (killer, guest) = (many("spectatorguihealth"), many("freezepanelhealth"));
    let harm = [
        ("a", guest.as_str()),
        ("resource/ui/freezepanelkillerhealth.res", &killer),
        ("resource/ui/spectatorguihealth.res", &guest),
    ];
    assert!(build(&harm).nodes.len() < 60_000);
    let nested = "p { ControlName Panel wide 9 tall 9 ".repeat(190);
    let ends = |name: &str| ["x { ", &nested, name, " { ControlName Panel wide 9 tall 9 }", &"}".repeat(191)].concat();
    let (killer, guest) = (ends("spectatorguihealth"), ends("freezepanelhealth"));
    let harm = [
        ("a", guest.as_str()),
        ("resource/ui/freezepanelkillerhealth.res", &killer),
        ("resource/ui/spectatorguihealth.res", &guest),
    ];
    assert!((60..80).contains(&build(&harm).nodes.len()));

    // Pinned one to the next, all the way; blocks for one condition; keys; `#base` upon `#base`.
    let row: String = (0..20_000).map(|at| format!("p{at} {{ pin_to_sibling p{} xpos 1 }} ", at + 1)).collect();
    assert_eq!(build(&[("a", &format!("x {{ {row} }}"))]).nodes.len(), 20_000);
    let keys: String = (0..100_000).map(|at| format!("k{at} 1 ")).collect();
    assert_eq!(build(&[("a", &format!("x {{ p {{ {keys} }} }}"))]).nodes.len(), 1);
    let bases = "#base b\n#base c\n#base d\n".repeat(50);
    build(&["a", "b", "c", "d"].map(|name| (name, bases.as_str())));

    let read = |_: &str| Some(Cow::Owned(["x { p { ", &"if_x { wide 1 } ".repeat(50_000), "} }"].concat()));
    let on = ["if_x".to_owned()];
    let scheme = Scheme::default();
    let ctx = Context { conditions: &on, ..Context::new(&read, &scheme, Screen { w: 640.0, h: 480.0 }) };
    assert_eq!(scene::build(&ctx, &["a"]).nodes.len(), 1);
}

#[test]
fn words_of_a_label() {
    let vars: Named<String> = [("a".to_owned(), "1".to_owned())].into_iter().collect();
    let say = |raw| scene::label_text(raw, &vars, None);
    assert_eq!(say("#TF_IndividualUber__Charges"), "Individual Uber Charges");
    assert_eq!(say("&3 && %A%%b% 5%"), "3 & 1B 5%");
    assert_eq!(scene::image_path("../../../../etc/passwd"), "etc/passwd");
}
