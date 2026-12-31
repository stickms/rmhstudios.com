//! The options and their variables, the lists of keys and options, and the menus (`compare/menus.ts`).

mod common;
#[path = "common/hud.rs"]
mod hud;

use common::{compare, json};
use hud::{list, num, plain, read, scheme, screen, text, words, yes};
use serde_json::{Value, json};
use tf2_client::Game;
use tf2_client::cvars::{self, Kind};
use tf2_client::input::Action;
use tf2_client::menus::main_menu::{self, Command, Entry, Menu};
use tf2_client::menus::options::{self, OPTIONS, Value as Set};
use tf2_client::menus::source::{self, Channel, Index};
use tf2_client::menus::{advanced, keys, loadout};
use tf2_client::scene::Source;
use tf2_client::settings::Settings;
use tf2_hud::cond::PC;

fn game(ask: &Value) -> Game {
    Game::read(text(&ask["game"])).unwrap()
}
fn shown(value: Set) -> Value {
    match value {
        Set::On(on) => json!(on),
        Set::Number(n) => json(&n),
        Set::Word(word) => json!(word),
    }
}

fn options(ask: &Value) -> Value {
    let game = game(ask);
    let mut s = Settings::read(ask["text"].as_str(), game);
    let all = cvars::all(game);
    let names: Vec<_> = all.iter().map(|cvar| cvar.name).collect();
    let first: Vec<_> = names.iter().map(|name| cvars::read(game, &s, name)).collect();
    let pages: Vec<_> = OPTIONS
        .tabs
        .iter()
        .flat_map(|tab| [false, true].map(|advanced| options::controls(game, tab.id, advanced)))
        .collect();
    let mut got = Vec::new();
    for act in list(&ask["options"]) {
        let name = text(&act[0]);
        let said = if act.get(2).is_none() {
            cvars::write(game, &mut s, name, text(&act[1]));
            json!(cvars::read(game, &s, name))
        } else {
            let control = pages.iter().flatten().find(|control| control.id.0 == name).unwrap();
            let value = match &act[1] {
                Value::Bool(on) => Set::On(*on),
                Value::String(word) => Set::Word(word.clone()),
                n => Set::Number(num(n)),
            };
            control.knob().write(game, &mut s, &value);
            shown(control.knob().read(game, &s))
        };
        got.push(json!([said, s.write()]));
    }
    let kind = |cvar: &cvars::Cvar| match cvar.kind {
        Kind::Flag => "bool",
        Kind::Int => "int",
        Kind::Float => "float",
        Kind::Word(_) => "string",
    };
    let control = |control: &&options::Control| {
        let (min, max) = control.range(game);
        let choices = control.choices.iter().flat_map(|all| all.iter()).filter(|choice| choice.is_for(game));
        let choices: Vec<_> = choices.map(|choice| choice.value.0).collect();
        json!([control.id.0, shown(control.knob().read(game, &s)), min, max, choices])
    };
    let mut files = tf2_client::menus::files(game);
    files.dedup();
    json!({
        "names": names,
        "normal": all.iter().map(kind).collect::<Vec<_>>(),
        "first": first,
        "got": got,
        "shown": pages.iter().map(|page| page.iter().map(control).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "files": files,
    })
}

fn advanced(ask: &Value) -> Value {
    let game = game(ask);
    let items = options::advanced_items(Some(text(&ask["advanced"])));
    let groups = advanced::groups(items.clone(), |cvar| cvars::find(game, cvar).is_some());
    let control = |item: &advanced::Item| {
        let made = options::advanced(game, item.clone());
        let min = cvars::find(game, &item.cvar).and_then(|cvar| cvar.range).map_or(0.0, |range| range.0);
        json!([
            made.kind.word(),
            made.step,
            made.format.map(|format| format.word()),
            made.words.map_or("opt_advanced_item", |words| words.key.0),
            min
        ])
    };
    let controls: Vec<_> = groups.iter().flat_map(|group| &group.items).map(control).collect();
    json!({ "items": items, "groups": groups, "controls": controls })
}

fn list_of_keys(ask: &Value) -> Value {
    let game = game(ask);
    let bound = ask["text"].as_str().and_then(|kept| {
        let mut binds = Settings::read(Some(kept), game).keybinds;
        let lost = keys::bind(&mut binds, Action::read(text(&ask["action"])).unwrap(), text(&ask["code"]))?;
        Some(json!([json(&binds.0), lost]))
    });
    let lines = keys::read(text(&ask["keys"]));
    json!({ "rows": keys::rows(game, &lines), "file": keys::file(game), "bound": bound })
}

fn menu(ask: &Value) -> Value {
    let entries: Vec<_> = list(&ask["entries"])
        .iter()
        .map(|one| Entry {
            command: Command::read(text(&one["command"])).unwrap(),
            token: one["token"].as_str().map(str::to_owned),
            text: text(&one["text"]).to_owned(),
            image: one["image"].as_str().map(str::to_owned),
        })
        .collect();
    let strings = words(&ask["words"]);
    let missing = ask["missing"].as_bool();
    let has = |path: &str| missing.filter(|_| !path.len().is_multiple_of(3));
    let screen = screen(&ask["screen"]);
    let read = |path: &str| read(&ask["menu"], path);
    let made = main_menu::make(&Menu {
        source: Source { read: &read, scheme: scheme(), env: PC, minmode: yes(&ask["minmode"]), strings: &strings },
        screen,
        in_game: yes(&ask["inGame"]),
        entries: &entries,
        hover: ask["hover"].as_str(),
        background: ask["background"].as_str(),
        character: ask["character"].as_str(),
        compact: yes(&ask["compact"]),
        has_image: missing.is_some().then_some(&has),
    });
    json!({
        "made": made.map(|made| json!({
            "scene": plain(&made.scene, [(); 0]), "targets": made.targets, "tall": made.button_tall,
        })),
        "raw": main_menu::command(text(&ask["raw"])),
        "chapters": main_menu::backgrounds(text(&ask["chapters"])),
        "characters": main_menu::characters(text(&ask["characters"])),
        "background": main_menu::background_image(main_menu::USUAL_BACKGROUND, screen),
    })
}

fn class_loadout(ask: &Value) -> Value {
    let strings = words(&ask["words"]);
    let read = |path: &str| read(&ask["loadout"], path);
    let source =
        Source { read: &read, scheme: scheme(), env: PC, minmode: yes(&ask["minmode"]), strings: &strings };
    let slots: Vec<_> = list(&ask["slots"]).iter().map(text).collect();
    let made = loadout::make(&source, screen(&ask["screen"]), text(&ask["cls"]), text(&ask["name"]), &slots);
    made.map_or(Value::Null, |made| {
        json!({ "scene": plain(&made.scene, [(); 0]), "slots": made.slots, "model": made.model })
    })
}

fn gameui(ask: &Value) -> Value {
    let of = &ask["gameui"];
    let index: Index = serde_json::from_value(json!({ "images": of["images"], "fonts": of["fonts"] })).unwrap();
    let tokens = [("gameui_quit".to_owned(), "Quit it".to_owned())].into_iter().collect();
    let channel = Channel { index, files: words(&of["files"]), tokens };
    let style = source::style(&channel);
    let vars: serde_json::Map<_, _> = style.vars.iter().map(|(key, value)| (key.to_string(), json!(value))).collect();
    let fonts: Vec<_> = style.fonts.iter().map(|(family, file)| json!({ "family": family, "file": file })).collect();
    json!({
        "entries": source::entries(text(&ask["menu"])),
        "title": source::title(text(&ask["info"])).map(|(title, more)| json!({ "title": title, "title2": more })),
        "list": source::chapters(text(&ask["chapters"])),
        "background": channel.background(num(&ask["chapter"]) as i32, num(&ask["aspect"])),
        "words": channel.words(text(&ask["words"]), "Else"),
        "vars": style.vars,
        "style": { "vars": vars, "titleFont": style.title, "menuFont": style.menu, "fontFiles": fonts },
    })
}

#[test]
fn menus_are_the_typescripts() {
    compare("menus", |ask| {
        let is = |key: &str| ask.get(key).is_some();
        if is("options") {
            options(ask)
        } else if is("advanced") {
            advanced(ask)
        } else if is("keys") {
            list_of_keys(ask)
        } else if is("gameui") {
            gameui(ask)
        } else if is("loadout") {
            class_loadout(ask)
        } else {
            menu(ask)
        }
    });
}
