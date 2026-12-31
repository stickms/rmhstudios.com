//! A HUD's own files in the game (`compare/panels.ts`).

mod common;
#[path = "common/hud.rs"]
mod hud;

use common::compare;
use hud::{file, list, num, plain, read, scheme, screen, text, words, yes};
use serde_json::{Value, json};
use tf2_client::hud::State;
use tf2_client::panels::elements::Cross;
use tf2_client::panels::scene::{Frame, Stage};
use tf2_client::panels::{
    Bindings, Env, Live, MenuLine, Moments, Page, Pda, PdaKind, Times, all_elements, chat, events, files, test,
};
use tf2_client::scene::Source;
use tf2_hud::cond::PC;
use tf2_hud::layout::Rect;
use tf2_hud::scene::Face;
use tf2_hud::scheme::Scheme;

fn width(text: &str, face: &Face) -> f64 {
    let of = |c: char| (face.px * (f64::from(u32::from(c) % 7) + 3.0) / 12.0 + 0.5).floor();
    text.chars().map(|c| of(c) + if face.outline { 2.0 } else { 0.0 }).sum()
}
fn picture(path: &str) -> Option<(f64, f64)> {
    let h = path.chars().fold(0_u64, |h, c| (h * 31 + u64::from(u32::from(c))) % 9973);
    (h % 4 != 0).then_some((256.0, 128.0))
}
fn rect(of: &Value) -> Rect {
    Rect { x: num(&of["x"]), y: num(&of["y"]), w: num(&of["w"]), h: num(&of["h"]) }
}
fn page(ui: &Value) -> Page {
    let line = |of: &Value| MenuLine { token: text(&of["token"]).into(), text: text(&of["text"]).into() };
    let cross = &ui["view"]["crosshair"];
    Page {
        scores: yes(&ui["scores"]),
        chat: ui["chat"].is_string(),
        menu: ui["menu"].as_array().map(|lines| lines.iter().map(line).collect()),
        cross: cross.is_object().then(|| Cross {
            style: text(&cross["style"]).into(),
            color: text(&cross["color"]).into(),
            scale: num(&cross["scale"]),
        }),
        damage_numbers: ui["view"]["damageNumbers"] == true,
    }
}

fn answer(ask: &Value, chat_scheme: &Scheme) -> Value {
    let strings = words(&ask["words"]);
    let keys = ask["keys"].is_object().then(|| words(&ask["keys"]));
    let buttons: Vec<Rect> = ask["reserve"].as_array().into_iter().flatten().map(rect).collect();
    let (mut stage, mut moments, mut times, mut was) =
        (Stage::default(), Moments::default(), Times::default(), Page::default());
    let looks = Default::default();
    let mut before: Option<(State, _)> = None;
    let mut got = Vec::new();
    for step in list(&ask["steps"]) {
        let read = |path: &str| read(&ask["files"], path);
        let source =
            Source { read: &read, scheme: scheme(), env: PC, minmode: yes(&ask["minmode"]), strings: &strings };
        let state: State = serde_json::from_value(step["state"].clone()).unwrap();
        let ui = &step["ui"];
        let page = page(ui);
        was.changed(&page, state.now, &mut times);
        moments.observe(&state);
        let test = test::test_state(&state);
        let vars = test::vars(&state, &test);
        let old = before.as_ref().map(|(state, test)| (state, test));
        let events = json!([events::stops(old, (&state, &test)), events::starts(old, (&state, &test))]);
        let pda = ui["pda"].is_object().then(|| Pda {
            kind: match text(&ui["pda"]["kind"]) {
                "build" => PdaKind::Build,
                "destroy" => PdaKind::Destroy,
                _ => PdaKind::Disguise,
            },
            team: num(&ui["pda"]["team"]) as i32,
        });
        let live = Live {
            state: &state,
            test: &test,
            source: &source,
            screen: screen(&ask["screen"]),
            moments: &moments,
            still: yes(&ask["still"]),
            keys: keys.as_ref(),
            pda,
            measure: &|text, font| text.chars().count() as f64 * 4.5 + font.map_or(1.0, |font| font.len() as f64),
        };
        let icons = files::icons(&source);
        let env = Env {
            live,
            page: &page,
            times: &times,
            chat_scheme,
            icons: &icons,
            width: &width,
            images: &picture,
        };
        let on = if page.scores { Vec::new() } else { Bindings::new(live).files() };
        let elements = all_elements(env);
        let frame =
            Frame { live, test: &test, files: &on, elements, vars: &vars, looks: &looks, buttons: &buttons };
        stage.draw(&frame);
        // What is kept is what would be made anew.
        let mut other = Stage::default();
        other.draw(&frame);
        assert!(other.scene() == stage.scene(), "a scene that was kept is old");
        assert_eq!(stage.draw(&frame).rebuilt, 0, "the same again is built again");
        let mut scene = plain(stage.scene(), [(); 0]);
        scene["images"].as_array_mut().unwrap().sort_by_key(|image| text(image).to_owned());
        got.push(json!({ "files": on, "events": events, "scene": scene, "vars": vars }));
        drop(frame);
        was = page;
        before = Some((state, test));
    }
    json!(got)
}

#[test]
fn a_hud_is_as_the_typescript_draws_it() {
    let chat_scheme = Scheme::read(file(chat::SCHEME).unwrap_or_default(), PC);
    compare("panels", |ask| answer(ask, &chat_scheme));
}
