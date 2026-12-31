//! The page as a player has it, without a browser and without the game's files.

use std::path::Path;

use half_life_2::Game;
use kit::Start;
use kit::headless::{Stage, cover};
use serde_json::{Value, json};
use source_shell::Msg as Shell;
use source_shell::options::Msg as Options;
use source_shell::sp::{Msg, Open};
use tf2_client::menus::options::Tab;

const API: &str = "/api/hl2-game/assets/";
const SAVE: &str = "rmh:sp-game:save:hl2";

/// As React writes it.
fn save() -> String {
    let save = json!({ "v": 1, "game": "hl2", "map": "d1_trainstation_02", "transition": null, "savedAt": 1.5e12, "checkpoints": 2 });
    save.to_string()
}

fn answer(stage: &mut Stage<Game>, path: &str, body: Value) {
    assert!(stage.answer(&[API, path].concat(), 200, body), "nobody asked for {path}");
}

fn maps(stage: &mut Stage<Game>, there: &[&str]) {
    let maps: serde_json::Map<_, _> = there.iter().map(|map| ((*map).to_owned(), json!({ "title": map }))).collect();
    answer(stage, "maps/index.json", json!({ "v": 1, "maps": maps }));
}

/// The menu's files, of which the game has its own words for one entry.
fn menu(stage: &mut Stage<Game>) {
    let index = json!({
        "v": 1, "game": "hl2", "files": "files/a.json", "lang": { "english": "lang/en.json" },
        "images": { "console/background01": "img/one.webp", "vgui/chapters/chapter1": "img/first.webp" },
        "icons": {}, "fonts": {}, "video": null
    });
    answer(stage, "menu/index.json", index);
    let entry = |label: &str, command: &str| format!("\"x\" {{ \"label\" \"{label}\" \"command\" \"{command}\" }}");
    let list = [
        entry("#GameUI_GameMenu_ResumeGame", "ResumeGame").replace(" }", " \"OnlyInGame\" \"1\" }"),
        entry("#GameUI_GameMenu_NewGame", "OpenNewGameDialog"),
        entry("#GameUI_GameMenu_LoadGame", "OpenLoadGameDialog"),
        entry("#GameUI_GameMenu_Options", "OpenOptionsDialog"),
    ];
    let files = json!({
        "resource/gamemenu.res": format!("\"GameMenu\" {{ {} }}", list.concat()),
        "gameinfo.txt": "\"GameInfo\" { \"title\" \"THE GAME\" }",
    });
    answer(stage, "menu/files/a.json", files);
    answer(
        stage,
        "menu/lang/en.json",
        json!({ "tokens": { "gameui_gamemenu_newgame": "NEW GAME", "gameui_chapter": "CHAPTER" } }),
    );
}

#[test]
fn the_cover_is_the_empty_page() {
    cover::<Game>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn without_the_games_files_there_is_a_plain_menu() {
    let mut stage: Stage<Game> = Stage::new(Start::with(None, &[(SAVE, &save())]));
    assert!(stage.html.contains("Point Insertion: City 17 Plaza") && stage.html.contains("href=\"/games\""));
    stage.press(&Msg::Continue);
    assert!(stage.html.contains("tf2g-play-layer") && stage.html.contains("Loading"));
    stage.press(&Msg::Shell(Shell::Leave));
    // A chapter leaves the save alone, a new game does not.
    stage.press(&Msg::Chapter(0));
    stage.press(&Msg::Shell(Shell::Leave));
    assert!(stage.stored.contains_key(SAVE));
    stage.press(&Msg::New);
    assert!(!stage.stored.contains_key(SAVE));
    stage.press(&Msg::Shell(Shell::Leave));
    maps(&mut stage, &["d1_trainstation_01"]);
    assert!(stage.html.contains("Not available yet") && !stage.presses().contains(&kit::act(&Msg::Chapter(1))));
}

#[test]
fn a_save_for_a_map_that_is_none_is_no_save() {
    let odd = save().replace("d1_trainstation_02", "../etc");
    let stage: Stage<Game> = Stage::new(Start::with(None, &[(SAVE, &odd)]));
    assert!(!stage.html.contains("Continue"));
}

#[test]
fn the_games_own_menu() {
    let mut stage: Stage<Game> = Stage::new(Start::with(None, &[(SAVE, &save())]));
    maps(&mut stage, &["d1_trainstation_01", "d1_trainstation_02"]);
    menu(&mut stage);
    for one in ["NEW GAME", "Continue", "Options", "Quit", "THE GAME", "menu/img/one.webp"] {
        assert!(stage.html.contains(one), "{one}: {}", stage.html);
    }
    assert!(!stage.html.contains("Resume game"));

    stage.press(&Msg::Open(Open::Options));
    stage.press(&Msg::Shell(Shell::Options(Options::Tab(Tab::Audio))));
    assert!(stage.html.contains("Master volume"));
    stage.send(Msg::Shell(Shell::Options(Options::Set("volume".into(), "0.25".into()))));
    assert!(stage.html.contains("25%") && stage.stored["rmh:tf2-game:settings:hl2"].contains("\"master\":0.25"));
    stage.press(&Msg::Close);

    stage.press(&Msg::Open(Open::NewGame));
    assert!(stage.html.contains("CHAPTER 1") && stage.html.contains("menu/img/first.webp"));
    let second = maps_at("d1_trainstation_02");
    stage.press(&Msg::Pick(second));
    assert!(!stage.html.contains("tf2g-play-layer"));
    stage.press(&Msg::Begin(second));
    assert!(stage.html.contains("gui-loading") && stage.html.contains("Point Insertion: City 17 Plaza"));
    assert!(!stage.stored.contains_key(SAVE));
    stage.press(&Msg::Shell(Shell::Leave));
    assert!(stage.html.contains("gui-menu"));
    stage.press(&Msg::Quit);
    assert_eq!(stage.gone.as_deref(), Some("/games"));
}

/// The place of a map in the game's list.
fn maps_at(name: &str) -> usize {
    let all = source_shell::SHELL.maps.iter().find(|maps| &*maps.game == "hl2").map(|maps| maps.maps);
    all.and_then(|maps| maps.iter().position(|map| &*map.name == name)).unwrap_or_default()
}
