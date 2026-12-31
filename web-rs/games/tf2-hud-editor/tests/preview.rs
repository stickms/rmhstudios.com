//! The preview, with what a browser says of its pointer and keys.

mod common;

use common::{bring, commands, device, editor};
use kit::Live;
use kit::headless::Stage;
use serde_json::json;
use tf2_hud::layout::Rect;
use tf2_hud::pages::file_page;
use tf2_hud::scene::{Control, control_of};
use tf2_hud_editor::{Editor, Msg, preview, toolbar};

const FILE: &str = "resource/ui/hudmatchsummary.res";
/// Two panels of the class menu that stand by plain numbers, beside each other.
const MENU: &str = "resource/ui/classselection.res";

fn on(page: &str) -> Stage<Editor> {
    let mut stage = editor(None, "/tf2/hud-editor/editor");
    stage.send(Msg::Toolbar(toolbar::Msg::Page(page.into())));
    bring(&mut stage);
    stage
}

fn rect(stage: &Stage<Editor>, id: &str) -> Rect {
    stage.game.core.panel(id).unwrap().rect
}

/// The pointer at a place of the scene.
fn point(stage: &mut Stage<Editor>, what: &str, x: f64, y: f64, more: bool, alt: bool) {
    let screen = stage.game.core.view.screen();
    let at = json!({ "x": x / screen.w, "y": y / screen.h, "more": more, "alt": alt });
    stage.device(Live::Event(format!("preview:{what}"), at.to_string()));
}

fn middle(r: Rect) -> (f64, f64) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

/// Panels that a press on their middle picks, with their `xpos` as a plain number.
fn plain(stage: &Stage<Editor>) -> Vec<(String, f64)> {
    let core = &stage.game.core;
    let scene = core.scene().unwrap();
    let mut out = Vec::new();
    for panel in scene.nodes.iter().filter(|panel| panel.shown && !panel.is_frame && panel.rect.w > 40.0) {
        let (x, y) = middle(panel.rect);
        let Some(text) = core.text(&panel.file) else { continue };
        let doc = tf2_hud::kv::Doc::read(&*text);
        let Some(node) = doc.at(&panel.key_path) else { continue };
        if node.text("pin_to_sibling").is_some() || scene.hit(x, y).is_none_or(|hit| hit.id != panel.id) {
            continue;
        }
        if let (Some(Ok(at)), Some(Ok(_)), Some(Ok(_))) = (
            node.text("xpos").map(str::parse::<f64>),
            node.text("ypos").map(str::parse::<f64>),
            node.text("wide").map(str::parse::<f64>),
        ) {
            out.push((panel.id.clone(), at));
        }
    }
    out
}

fn value(stage: &Stage<Editor>, id: &str, key: &str) -> String {
    let core = &stage.game.core;
    let panel = core.panel(id).unwrap();
    let doc = tf2_hud::kv::Doc::read(&*core.text(&panel.file).unwrap());
    doc.at(&panel.key_path).unwrap().text(key).unwrap().to_owned()
}

#[test]
fn a_press_picks_and_a_drag_writes() {
    let mut stage = on("classselect");
    let (id, x) = plain(&stage).swap_remove(0);
    let (cx, cy) = middle(rect(&stage, &id));
    point(&mut stage, "down", cx, cy, false, false);
    assert_eq!(stage.game.core.picked, [id.clone()]);
    assert!(stage.html.contains("data-takes=\"Escape ArrowLeft"));
    // A hand that trembles moves nothing.
    point(&mut stage, "move", cx + 1.0, cy, false, false);
    assert!(stage.game.core.project.past.is_empty());
    // 1080 lines are 480 of the files, so 45 pixels are 20.
    for step in 1..=9 {
        point(&mut stage, "move", cx + f64::from(step) * 5.0, cy, false, false);
        stage.wait(1000.0);
    }
    assert_eq!(value(&stage, &id, "xpos"), format!("{}", x + 20.0));
    assert_eq!(stage.game.core.project.past.len(), 1, "a slow drag is one step");
    // Back to where it was: the file is as it was.
    point(&mut stage, "move", cx, cy, false, false);
    assert_eq!(value(&stage, &id, "xpos"), format!("{x}"));
    point(&mut stage, "up", cx, cy, false, false);
    assert!(stage.game.core.project.gesture.is_none() && stage.game.core.project.overlay.is_empty());
}

#[test]
fn a_handle_makes_it_larger_from_its_side() {
    let mut stage = on("classselect");
    let (id, x) = plain(&stage).swap_remove(0);
    let (cx, cy) = middle(rect(&stage, &id));
    point(&mut stage, "down", cx, cy, false, false);
    point(&mut stage, "up", cx, cy, false, false);
    let wide: f64 = value(&stage, &id, "wide").parse().unwrap();
    let r = rect(&stage, &id);
    point(&mut stage, "move", r.x, cy, false, false);
    assert!(stage.html.contains("cursor:ew-resize"));
    point(&mut stage, "down", r.x, cy, false, false);
    point(&mut stage, "move", r.x - 45.0, cy, false, false);
    point(&mut stage, "up", r.x - 45.0, cy, false, false);
    assert_eq!(
        (value(&stage, &id, "xpos"), value(&stage, &id, "wide")),
        (format!("{}", x - 20.0), format!("{}", wide + 20.0))
    );
}

#[test]
fn several_go_together() {
    let mut stage = on("classselect");
    let all = plain(&stage);
    let [(a, ax), (b, bx)] = [all[0].clone(), all[1].clone()];
    for id in [&a, &b] {
        let (x, y) = middle(rect(&stage, id));
        point(&mut stage, "down", x, y, true, false);
        point(&mut stage, "up", x, y, true, false);
    }
    assert_eq!(stage.game.core.picked, [a.clone(), b.clone()]);
    let (x, y) = middle(rect(&stage, &a));
    point(&mut stage, "down", x, y, false, false);
    point(&mut stage, "move", x + 45.0, y, false, false);
    assert_eq!([value(&stage, &a, "xpos"), value(&stage, &b, "xpos")], [ax + 20.0, bx + 20.0].map(|x| format!("{x}")));
    point(&mut stage, "move", x, y, false, false);
    point(&mut stage, "up", x, y, false, false);
    assert_eq!([value(&stage, &a, "xpos"), value(&stage, &b, "xpos")], [ax, bx].map(|x| format!("{x}")));
    // And by the keys, ten units at once.
    device(&mut stage, "preview:key", json!({ "key": "ArrowRight", "shift": true, "alt": false }));
    assert_eq!([value(&stage, &a, "xpos"), value(&stage, &b, "xpos")], [ax + 10.0, bx + 10.0].map(|x| format!("{x}")));
}

#[test]
fn keys_nudge_and_let_go() {
    let mut stage = on("classselect");
    let (id, x) = plain(&stage).swap_remove(0);
    stage.game.core.pick(Some(&id));
    for (key, shift) in [("ArrowRight", false), ("ArrowRight", true), ("ArrowLeft", false)] {
        device(&mut stage, "preview:key", json!({ "key": key, "shift": shift, "alt": false }));
    }
    assert_eq!(value(&stage, &id, "xpos"), format!("{}", x + 10.0));
    device(&mut stage, "preview:key", json!({ "key": "Escape" }));
    assert!(stage.game.core.picked.is_empty() && stage.html.contains("data-takes=\"\""));
}

#[test]
fn a_box_picks_what_it_touches() {
    let mut stage = on("classselect");
    let all = plain(&stage);
    let scene = stage.game.core.scene().unwrap().clone();
    // Somewhere on the frame, which is all of the screen, or on nothing.
    let (x, y) = (0..400)
        .map(|at| (f64::from(at % 20) * 96.0 + 3.0, f64::from(at / 20) * 54.0 + 3.0))
        .find(|(x, y)| scene.hit(*x, *y).is_none())
        .unwrap();
    point(&mut stage, "down", x, y, true, false);
    let r = rect(&stage, &all[0].0);
    let (tx, ty) = middle(r);
    point(&mut stage, "move", tx, ty, true, false);
    point(&mut stage, "up", tx, ty, true, false);
    assert!(stage.game.core.picked.contains(&all[0].0));
    // A press on nothing picks nothing.
    point(&mut stage, "down", x, y, false, false);
    assert!(stage.game.core.picked.is_empty());
}

#[test]
fn play_mode_runs_a_match() {
    let mut stage = on("gameplay");
    stage.press(&Msg::Toolbar(toolbar::Msg::Play));
    assert!(stage.html.contains("aria-label=\"Play mode\"") && stage.html.contains("Take damage"));
    let (seconds, health) = (stage.game.core.state.round_seconds, stage.game.core.state.health);
    stage.wait(3000.0);
    assert_eq!(stage.game.core.state.round_seconds, seconds - 3.0);
    device(&mut stage, "preview:key", json!({ "key": "h" }));
    assert_eq!(stage.game.core.state.health, health - 25.0);
    assert_eq!(stage.game.core.state.events, ["damage"]);
    stage.wait(1600.0);
    assert!(stage.game.core.state.events.is_empty());
    // What is on as it ends does not stay.
    device(&mut stage, "preview:key", json!({ "key": "n" }));
    stage.key("Escape");
    assert!(!stage.game.core.view.play && stage.game.core.state.events.is_empty());
    let seconds = stage.game.core.state.round_seconds;
    stage.wait(3000.0);
    assert_eq!(stage.game.core.state.round_seconds, seconds);
}

#[test]
fn a_button_leads_on() {
    let mut stage = on("teammenu");
    stage.press(&Msg::Toolbar(toolbar::Msg::Play));
    bring(&mut stage);
    let scene = stage.game.core.scene().unwrap().clone();
    let is = |panel: &&tf2_hud::scene::Panel| {
        panel.shown
            && control_of(&panel.control) == Control::Button
            && panel.command.as_deref().is_some_and(|c| c.starts_with("jointeam blue"))
    };
    let button = scene.nodes.iter().find(is).unwrap();
    let (x, y) = middle(button.rect);
    point(&mut stage, "move", x, y, false, false);
    assert!(stage.html.contains("cursor:pointer"));
    point(&mut stage, "down", x, y, false, false);
    assert_eq!(stage.game.core.tour.page, "classselect");
    stage.press(&Msg::Preview(preview::Msg::Back));
    assert_eq!(stage.game.core.tour.page, "teammenu");
}

#[test]
fn it_is_painted_again_only_for_what_it_shows() {
    let mut stage = on("gameplay");
    let shown = |stage: &Stage<Editor>| stage.game.preview.shown(&stage.game.core);
    let before = shown(&stage);
    stage.press(&Msg::Menu("tool-zoom".into()));
    stage.press(&Msg::Over(tf2_hud_editor::Over::Export));
    assert!(before == shown(&stage));
    stage.send(Msg::Toolbar(toolbar::Msg::Bounds));
    assert!(before != shown(&stage));
}

#[test]
fn the_pictures_of_a_page_are_asked_for() {
    let mut stage = editor(None, "/tf2/hud-editor/editor");
    let scene = stage.game.core.scene().unwrap().clone();
    assert!(!scene.images.is_empty());
    assert!(commands(&mut stage, "base").is_empty(), "all that it wants has come");
    assert!(scene.images.iter().any(|path| stage.game.core.base.bytes(&format!("{path}.vmt")).is_some()));
    stage.send(Msg::Toolbar(toolbar::Msg::Page(file_page(FILE))));
    assert!(!commands(&mut stage, "base").is_empty());
    let _ = MENU;
}

#[test]
fn it_is_as_large_as_there_is_room() {
    let mut stage = on("gameplay");
    device(&mut stage, "preview:room", json!([984.0, 2000.0]));
    assert!(stage.html.contains("style=\"width:960px;height:540px\""));
    stage.press(&Msg::Toolbar(toolbar::Msg::Zoom(true)));
    assert!(stage.html.contains("style=\"width:2880px;height:1620px\""));
}
