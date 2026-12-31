//! Asks what `scripts/web-rs/compare.ts` asked the TypeScript, and holds the answers to its own.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};
use tf2_flow::maps::Mode;
use tf2_flow::{Action, Common, Made, Target, flow};
use tf2_hud::cond::Env;
use tf2_hud::language::Tokens;
use tf2_hud::layout::Screen;
use tf2_hud::scene::guess_width;
use tf2_hud::scheme::Scheme;

/// FNV-1a.
fn hash(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

/// As script writes it: a whole number has no point.
fn plain(value: Value) -> Value {
    match value {
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 9e15 => Value::from(f as i64),
            _ => Value::Number(n),
        },
        Value::Array(all) => all.into_iter().map(plain).collect(),
        Value::Object(all) => Value::Object(all.into_iter().map(|(key, value)| (key, plain(value))).collect()),
        other => other,
    }
}

#[allow(dead_code)]
pub fn json(value: impl Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

/// A file of the game's own HUD, or None.
#[allow(dead_code)]
pub fn base(path: &str) -> Option<String> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/tf2-hud/base").join(path);
    std::fs::read(file).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

pub fn compare(area: &str, answer: impl Fn(&Value) -> Value) {
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases").join(format!("{area}.jsonl"));
    let file = std::env::var("CASES").map_or(kept, Into::into);
    let why = std::env::var("WHY").ok().and_then(|at| at.parse::<usize>().ok());
    let text = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    let mut wrong = Vec::new();
    let mut count = 0;
    for (at, line) in text.lines().enumerate() {
        let case: Value = serde_json::from_str(line).unwrap();
        let got = plain(answer(&case["ask"])).to_string();
        if why == Some(at) {
            std::fs::write(std::env::var("WHY_OUT").unwrap(), &got).unwrap();
        }
        if case["got"] != hash(&got) {
            wrong.push(format!("{at}: {}", case["ask"].to_string().chars().take(200).collect::<String>()));
        }
        count += 1;
    }
    println!("{area}: {} of {count} answers are the TypeScript's", count - wrong.len());
    let first: Vec<_> = wrong.iter().take(12).cloned().collect();
    assert!(
        wrong.is_empty() && count > 0,
        "{} differ (see one with --why <number>):\n{}",
        wrong.len(),
        first.join("\n")
    );
}

/// The game's own files, each read from the disk once.
#[allow(dead_code)]
pub fn file(path: &str) -> Option<&'static str> {
    thread_local!(static HAD: RefCell<HashMap<String, Option<&'static str>>> = RefCell::default());
    HAD.with_borrow_mut(|had| {
        *had.entry(path.to_owned()).or_insert_with(|| base(path).map(|text| &*Box::leak(text.into_boxed_str())))
    })
}

#[allow(dead_code)]
pub fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}
#[allow(dead_code)]
pub fn list(value: &Value) -> &[Value] {
    value.as_array().unwrap()
}
#[allow(dead_code)]
pub fn at(value: &Value) -> usize {
    value.as_u64().unwrap() as usize
}

fn leak<T>(value: T) -> &'static T {
    Box::leak(Box::new(value))
}

/// The screen that a question is about, made as `Ask` in `compare/base.ts` says. It is never let go of: that is as
/// long as a test takes.
#[allow(dead_code)]
pub fn screen(ask: &Value) -> Common<'static> {
    thread_local!(static SCHEMES: RefCell<HashMap<String, &'static Scheme>> = RefCell::default());
    let env = Env::named(text(&ask["env"])).unwrap();
    let scheme = SCHEMES.with_borrow_mut(|had| {
        let read = || leak(Scheme::read(file("resource/clientscheme.res").unwrap(), env));
        *had.entry(text(&ask["env"]).to_owned()).or_insert_with(read)
    });
    let gone: Vec<String> = list(&ask["gone"]).iter().map(|gone| text(gone).to_owned()).collect();
    let own = ask["own"].as_object().into_iter().flatten();
    let mut swapped: HashMap<_, _> = own.map(|(path, own)| (path.clone(), text(own).to_owned())).collect();
    for swap in list(&ask["swap"]) {
        let path = text(&swap[0]);
        let had = swapped.get(path).map(String::as_str).or_else(|| file(path));
        if let Some(had) = had {
            let own = had.replace(text(&swap[1]), text(&swap[2]));
            swapped.insert(path.to_owned(), own);
        }
    }
    let swapped = leak(swapped);
    let read = move |path: &str| {
        let is_gone = gone.iter().any(|gone| gone == path);
        let own = || swapped.get(path).map(String::as_str).or_else(|| file(path));
        if is_gone { None } else { own().map(Cow::Borrowed) }
    };
    let words = ask["words"].as_object().unwrap();
    let strings: Tokens = words.iter().map(|(token, words)| (token.clone(), text(words).to_owned())).collect();
    Common {
        read: leak(read),
        scheme,
        env,
        minmode: ask["minmode"] == true,
        strings: leak(strings),
        screen: Screen { w: ask["screen"][0].as_f64().unwrap(), h: ask["screen"][1].as_f64().unwrap() },
        hover: ask["hover"].as_str().map(|hover| leak(hover.to_owned()).as_str()),
        measure: &guess_width,
    }
}
/// The game's own HUD, on a common screen.
#[allow(dead_code)]
pub fn usual() -> Common<'static> {
    screen(&json!({
        "screen": [1280, 720], "env": "windows", "minmode": false, "hover": null, "words": {}, "gone": [], "swap": [],
    }))
}

fn action(action: &Action) -> Value {
    use flow::{Action as Flow, Kind};
    let kind = |kind: &Kind| if *kind == Kind::Mvm { "mvm" } else { "casual" };
    let mode = |mode: &Option<Mode>| mode.map_or("all", Mode::word);
    match action {
        Action::Request(request) => json!({ "kind": "request", "request": request }),
        Action::Command(command) => json!({ "kind": "command", "command": command }),
        Action::Flow(flow) => match flow {
            Flow::Find => json!({ "kind": "find" }),
            Flow::Casual => json!({ "kind": "open", "panel": "casual" }),
            Flow::MvmModes => json!({ "kind": "open", "panel": "mvm-modes" }),
            Flow::MvmMode(up) => json!({ "kind": "mvm-mode", "mannUp": up }),
            Flow::Missions(at) => json!({ "kind": "mvm-step", "step": if *at { "missions" } else { "tour" } }),
            Flow::Tour(at) => json!({ "kind": "tour", "index": at }),
            Flow::Mission(at) => json!({ "kind": "mission", "index": at }),
            Flow::Mode(one) => json!({ "kind": "mode", "mode": mode(one) }),
            Flow::Map(map) => json!({ "kind": "map", "map": map }),
            Flow::Late => json!({ "kind": "late" }),
            Flow::Unfold(one) => json!({ "kind": "unfold", "mode": one.word() }),
            Flow::Scroll(to) => json!({ "kind": "scroll", "to": to }),
            Flow::SaveMaps => json!({ "kind": "save-maps" }),
            Flow::RestoreMaps => json!({ "kind": "restore-maps" }),
            Flow::Help(at) => json!({ "kind": "help", "index": at }),
            Flow::Queue(of) => json!({ "kind": "queue", "match": kind(of) }),
            Flow::LeaveQueue => json!({ "kind": "leave-queue" }),
            Flow::Join => json!({ "kind": "join" }),
            Flow::Close => json!({ "kind": "close" }),
            Flow::Return => json!({ "kind": "return" }),
            Flow::Started => json!({ "kind": "started" }),
            Flow::Tick => json!({ "kind": "tick" }),
        },
    }
}

/// A screen as `said` in `compare/base.ts` says it.
#[allow(dead_code)]
pub fn said(made: &Made) -> Value {
    let mut scene = json(&made.scene);
    for panel in scene["nodes"].as_array_mut().unwrap() {
        if text(&panel["file"]).contains("/_rmh_") {
            panel.as_object_mut().unwrap().remove("source");
        }
    }
    let target = |target: &Target| {
        json!({
            "id": target.id, "file": target.file, "name": target.name, "rect": target.rect, "label": target.label,
            "action": action(&target.action), "checked": target.checked, "expanded": target.expanded,
            "minor": target.minor,
        })
    };
    let shows: serde_json::Map<_, _> = made.shows.iter().map(|(name, show)| ((*name).to_owned(), json(show))).collect();
    json!({
        "scene": scene,
        "targets": made.targets.iter().map(target).collect::<Vec<_>>(),
        "shows": shows,
        "scroll": made.scroll,
    })
}
