//! Blocks: found, made, written into the panels, and the panels moved (`compare/blocks.ts`).

mod common;

use std::collections::BTreeMap;
use std::rc::Rc;

use common::{base, compare};
use serde_json::{Value, json};
use tf2_hud::blocks::actions::{self, Arrange, Change, Desk, Made, Settle};
use tf2_hud::blocks::apply::{Drift, apply, common as in_common, drift, lost, stands};
use tf2_hud::blocks::arrange::{self, Align, Axis, Moves};
use tf2_hud::blocks::suggest::{Suggestion, suggest};
use tf2_hud::blocks::{self, Block, Member, Rule, SHARABLE, rule};
use tf2_hud::cond::Env;
use tf2_hud::js::Named;
use tf2_hud::layout::{Rect, Screen};
use tf2_hud::panel_edit;
use tf2_hud::props::Reading;
use tf2_hud::scene::{Panel, Scene, Source};
use tf2_hud::view::BlockScope;

type Files = BTreeMap<String, Rc<str>>;

fn text(of: &Value) -> &str {
    of.as_str().unwrap()
}
fn list(of: &Value) -> &[Value] {
    of.as_array().map_or(&[], Vec::as_slice)
}
fn texts(of: &Value) -> Vec<String> {
    list(of).iter().map(|one| text(one).to_owned()).collect()
}

fn files(ask: &Value) -> Files {
    let of = |name: &String| ask["own"][name].as_str().map_or_else(|| base(name).unwrap(), str::to_owned);
    texts(&ask["names"]).into_iter().map(|name| (name.clone(), of(&name).into())).collect()
}
fn reading(ask: &Value) -> Reading {
    Reading { env: Env::named(text(&ask["env"])).unwrap(), minmode: ask["minmode"] == true }
}

fn member(of: &Value) -> Member {
    Member { file: text(&of[0]).into(), path: texts(&of[1]), pinned: texts(&of[2]) }
}
fn plain(of: &Member) -> Value {
    json!([of.file, of.path, of.pinned])
}
fn members(of: &Value) -> Vec<Member> {
    list(of).iter().map(member).collect()
}
fn plains(of: &[Member]) -> Vec<Value> {
    of.iter().map(plain).collect()
}
/// As a block has them.
fn named_members(of: &Value) -> Vec<Member> {
    let of = list(of).iter();
    of.map(|m| Member { file: text(&m["file"]).into(), path: texts(&m["path"]), pinned: texts(&m["pinned"]) }).collect()
}
fn pairs(of: &Named<String>) -> Vec<(&str, &String)> {
    of.iter().collect()
}
fn drifts(of: &[Drift]) -> Vec<Value> {
    of.iter().map(|d| json!([plain(&d.member), d.key, d.expected, d.actual])).collect()
}

fn written(ask: &Value) -> Value {
    let (files, reading) = (files(ask), reading(ask));
    let read = |path: &str| files.get(path).cloned();
    let of = &ask["apply"];
    // The order of an object is lost on the way here, and is that of the list beside it.
    let shared = list(&ask["shared"]).iter().map(|pair| (text(&pair[0]).to_owned(), text(&pair[1]).to_owned()));
    let block = Block { members: named_members(&of["members"]), shared: shared.collect(), ..Block::default() };
    let only = texts(&ask["only"]);
    let only: Vec<_> = only.iter().map(String::as_str).collect();
    let got = apply(&block, &read, reading, (!ask["only"].is_null()).then_some(&only));
    let after = |path: &str| got.get(path).map(|text| text.as_str().into()).or_else(|| read(path));
    let (shared, mixed) = in_common(&block.members, &read, reading, &SHARABLE);
    json!({
        "files": pairs(&got),
        "drift": drifts(&drift(&block, &read, reading)),
        "after": drifts(&drift(&block, &after, reading)),
        "lost": lost(&block, &read, reading).into_iter().map(plain).collect::<Vec<_>>(),
        "stands": stands(&block, &read, reading),
        "shared": pairs(&shared),
        "mixed": mixed,
    })
}

fn found(ask: &Value) -> Value {
    let (files, env) = (files(ask), reading(ask).env);
    let read = |path: &str| files.get(path).cloned();
    let any = |path: &str| read(path).or_else(|| base(path).map(Into::into));
    let of = &ask["rule"];
    let find = Rule {
        files: texts(&of["files"]),
        controls: of["controls"].is_array().then(|| texts(&of["controls"])),
        name: of["name"].as_str().map(str::to_owned),
    };
    let paths = texts(&ask["paths"]);
    let preset = blocks::preset(text(&ask["preset"])).unwrap();
    let panels = texts(&ask["names"]).into_iter().map(|name| {
        let all = rule::panels(&files[&name], env);
        all.iter().map(|panel| json!([panel.path, panel.name(), panel.control])).collect::<Value>()
    });
    json!([
        panels.collect::<Value>(),
        find.files(&paths),
        find.files
            .iter()
            .map(|glob| paths.iter().map(|path| rule::matches(glob, path)).collect())
            .collect::<Vec<Vec<_>>>(),
        plains(&find.find(&paths, &read, env)),
        plains(&preset.rule().find(&texts(&ask["all"]), &any, env)),
        [preset.name, preset.about],
    ])
}

fn scene(of: &Value) -> Scene {
    let panel = |of: &Value| {
        let side = |at: usize| of[4][at].as_f64().unwrap();
        Panel {
            id: text(&of[0]).into(),
            file: text(&of[1]).into(),
            key_path: texts(&of[2]),
            name: String::new(),
            control: text(&of[3]).into(),
            rect: Rect { x: side(0), y: side(1), w: side(2), h: side(3) },
            z: 0.0,
            visible: true,
            shown: of[7] == true,
            is_frame: of[6] == true,
            alpha: None,
            parent_id: of[5].as_str().map(str::to_owned),
            clip: None,
            source: Source::default(),
            command: None,
            ops: Vec::new(),
        }
    };
    let side = |key: &str| of["screen"][key].as_f64().unwrap();
    Scene {
        screen: Screen { w: side("w"), h: side("h") },
        nodes: list(&of["panels"]).iter().map(panel).collect(),
        images: Vec::new(),
    }
}
fn picked<'a>(scene: &'a Scene, of: &Value) -> Vec<&'a Panel> {
    list(of).iter().map(|at| &scene.nodes[at.as_u64().unwrap() as usize]).collect()
}
fn deltas(of: &Moves) -> Value {
    of.iter().map(|(id, (dx, dy))| json!([id, dx + 0.0, dy + 0.0])).collect()
}

fn align(of: &str) -> Align {
    match of {
        "left" => Align::Left,
        "right" => Align::Right,
        "top" => Align::Top,
        "bottom" => Align::Bottom,
        "centerH" => Align::CenterX,
        _ => Align::CenterY,
    }
}

fn moved(ask: &Value) -> Value {
    let (files, reading, scene) = (files(ask), reading(ask), scene(&ask["scene"]));
    let read = |path: &str| files.get(path).cloned();
    let own = picked(&scene, &ask["picked"]);
    let by = [&ask["by"][0], &ask["by"][1]].map(|by| by.as_f64().unwrap());
    let mut all = vec![arrange::by(&own, by[0], by[1])];
    all.extend(["left", "right", "top", "bottom", "centerH", "centerV"].map(|mode| arrange::align(&own, align(mode))));
    all.extend([Axis::X, Axis::Y].map(|axis| arrange::distribute(&own, axis)));
    all.extend([arrange::stack(&own, Axis::X, by[0]), arrange::stack(&own, Axis::Y, by[1])]);
    let odd = list(&ask["odd"]).iter();
    let odd = odd.map(|d| (text(&d[0]).to_owned(), (d[1].as_f64().unwrap(), d[2].as_f64().unwrap()))).collect();
    let plan = arrange::plan(&own, &scene.nodes, &odd, &read, reading);
    let taken = [Block { members: named_members(&ask["taken"]), ..Block::default() }];
    let suggested: Vec<_> = suggest(&scene, &read, reading, &taken)
        .iter()
        .map(|s| json!([s.id, s.name, plains(&s.members), s.panels, pairs(&s.shared), s.mixed]))
        .collect();
    json!({
        "bounds": (!own.is_empty()).then(|| arrange::bounds(&own)),
        "all": all.iter().map(deltas).collect::<Vec<_>>(),
        "plan": deltas(&plan),
        "files": pairs(&arrange::write(&own, &plan, scene.screen.scale(), &read, reading)),
        "suggested": suggested,
    })
}

fn one(
    files: &Files,
    reading: Reading,
    scene: &Scene,
    next: &str,
    step: &Value,
    focus: Option<&str>,
) -> (Option<Change>, Value) {
    let read = |path: &str| files.get(path).cloned();
    let desk = Desk { read: &read, reading };
    let made = |made: Made| (made.change, json!(made.skipped));
    let (id, a, b) = (step[1].as_str().unwrap_or_default(), &step[2], &step[3]);
    let change = match text(&step[0]) {
        "create" => return made(actions::create(desk, next, "New é", &members(&step[1]), None, None)),
        "preset" if blocks::preset(id).is_none() => None,
        "preset" => return made(actions::create_preset(desk, next, id, &texts(a))),
        "suggest" => {
            let suggestion = Suggestion {
                id: String::new(),
                name: id.into(),
                members: members(a),
                panels: Vec::new(),
                shared: Named::default(),
                mixed: Vec::new(),
            };
            return made(actions::create_suggested(desk, next, &suggestion));
        }
        "refresh" => actions::refresh(desk, id, &texts(a)),
        "add" => actions::add(desk, id, &members(a)),
        "remove" => actions::remove(desk, id, &member(a)),
        "rename" => actions::rename(desk, id, text(a)),
        "delete" => actions::delete(desk, id, focus),
        "set" => actions::set_value(desk, id, text(a), text(b)),
        "unshare" => actions::unshare(desk, id, text(a)),
        "share" => actions::share(desk, id, text(a), b.is_array().then(|| member(b)).as_ref()),
        "apply" => actions::reapply(desk, id, Some(text(a))),
        "reapply" => actions::reapply(desk, id, None),
        "edit" => actions::edit(desk, id, &member(a), text(b), text(&step[4]), scope(&step[5])),
        "follow" => actions::follow(desk, id, &member(a), text(b)),
        "settle" => {
            let all = actions::drift_of(desk, id);
            let how = match text(b) {
                "block" => Settle::Block,
                "override" => Settle::Override,
                _ => Settle::Revert,
            };
            let change = all.get(a.as_u64().unwrap() as usize).and_then(|drift| actions::settle(desk, id, drift, how));
            return (change, json!(drifts(&all)));
        }
        "panel" => {
            let who = member(&step[1]);
            let mut panel = scene_panel();
            panel.id = format!("{}#x", who.file);
            (panel.file, panel.key_path) = (who.file, who.path);
            panel_edit::set(desk, &panel, text(a), text(b), scope(&step[4]))
        }
        _ => {
            let axis = || if a["axis"] == "x" { Axis::X } else { Axis::Y };
            let how = match text(&a["kind"]) {
                "align" => Arrange::Align(align(text(&a["mode"]))),
                "distribute" => Arrange::Distribute(axis()),
                _ => Arrange::Stack(axis(), a["gap"].as_f64().unwrap()),
            };
            actions::arrange(desk, &picked(scene, &step[1]), scene, how)
        }
    };
    (change, Value::Null)
}
fn scope(of: &Value) -> BlockScope {
    if of == "block" { BlockScope::Block } else { BlockScope::Panel }
}
fn scene_panel() -> Panel {
    let of = json!(["", "", [], "", [0, 0, 0, 0], null, false, true]);
    scene(&json!({ "screen": { "w": 1, "h": 1 }, "panels": [of] })).nodes.remove(0)
}

fn done(ask: &Value) -> Value {
    let (mut files, reading, scene) = (files(ask), reading(ask), scene(&ask["scene"]));
    let mut next = 0;
    let steps = list(&ask["steps"]).iter().map(|of| {
        let mut focus = of["focus"].as_str().map(str::to_owned);
        let step = &of["step"];
        let (change, more) = one(&files, reading, &scene, &format!("id{next}"), step, focus.as_deref());
        let mut said = Vec::new();
        if let Some(Change { label, files: changed, key, focus: to }) = change {
            next += usize::from(matches!(text(&step[0]), "create" | "preset" | "suggest"));
            said.push(json!([label, pairs(&changed), key]));
            files.extend(changed.iter().map(|(path, text)| (path.to_owned(), text.as_str().into())));
            focus = to.unwrap_or(focus);
        }
        let blocks = blocks::read(files.get(blocks::FILE).map(|text| &**text));
        let of_block = actions::block_of(&blocks, &member(&of["who"])).map(|(block, _)| block.id.clone());
        let panels =
            blocks.iter().map(|block| actions::panels_of(block, &scene).iter().map(|p| p.id.clone()).collect());
        json!([said, more, focus, of_block, panels.collect::<Vec<Vec<_>>>()])
    });
    steps.collect()
}

#[test]
fn blocks_are_what_the_typescript_makes_of_them() {
    compare("blocks", |ask| {
        let has = |key: &str| !ask[key].is_null();
        match () {
            () if has("doc") => json!(blocks::write(&blocks::read(ask["doc"].as_str()))),
            () if has("apply") => written(ask),
            () if has("rule") => found(ask),
            () if has("steps") => done(ask),
            () => moved(ask),
        }
    });
}

/// All in one file, and each pinned to the next: the way from one to the last is long, and must not be deep.
#[test]
fn a_long_chain_of_pins() {
    const COUNT: usize = 5000;
    let mut panels = Vec::new();
    let mut text = String::from("a\n{\n");
    for at in 0..COUNT {
        let mut panel = scene_panel();
        (panel.id, panel.file, panel.key_path) = (at.to_string(), "f".into(), vec!["a".into(), format!("p{at}")]);
        panels.push(panel);
        text.push_str(&format!("p{at} {{ pin_to_sibling p{} }}\n", (at + 1) % COUNT));
    }
    text.push('}');
    let read = |_: &str| Some(Rc::from(text.as_str()));
    let reading = Reading { env: tf2_hud::cond::PC, minmode: false };
    let own: Vec<_> = panels.iter().collect();
    let plan = arrange::plan(&own, &panels, &arrange::by(&own, 5.0, 0.0), &read, reading);
    assert_eq!(plan.len(), COUNT);
    // All go along with the next, but for the one that the circle ends at.
    assert_eq!(plan.values().filter(|by| **by == (5.0, 0.0)).count(), 1);
}
