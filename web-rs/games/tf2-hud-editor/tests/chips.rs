//! The colours of the picked panel, and the bar over the preview.

mod common;

use common::{bring, commands, device, edit, editor, member};
use kit::act;
use kit::headless::Stage;
use serde_json::json;
use tf2_hud_editor::core::SCHEME;
use tf2_hud_editor::picker::{self, For};
use tf2_hud_editor::{Editor, Msg, chips, io, toolbar};

fn on(page: &str) -> Stage<Editor> {
    let mut stage = editor(member(), "/tf2/hud-editor/editor");
    stage.send(Msg::Toolbar(toolbar::Msg::Page(page.into())));
    bring(&mut stage);
    stage
}

/// Picks a shown panel whose file has this for `fgcolor`, and gives its id.
fn pick(stage: &mut Stage<Editor>, color: Option<&str>) -> String {
    let core = &mut stage.game.core;
    let scene = core.scene().unwrap().clone();
    let has = |panel: &&tf2_hud::scene::Panel| {
        let doc = tf2_hud::kv::Doc::read(&*core.text(&panel.file).unwrap_or_default());
        let node = doc.at(&panel.key_path);
        let colors = |key: &str| key.to_lowercase().contains("color");
        panel.shown
            && node.is_some_and(|node| match color {
                Some(color) => node.text("fgcolor") == Some(color),
                None => !node.children().any(|child| colors(child.key())),
            })
    };
    let id = scene.nodes.iter().find(has).unwrap().id.clone();
    core.pick(Some(&id));
    stage.send(Msg::Close);
    id
}

#[test]
fn a_colour_with_a_name_is_changed_here_or_everywhere() {
    let mut stage = on("gameplay");
    edit(&mut stage, common::HEALTH, "\"HudPlayerHealth\"", "\"HudPlayerHealth\"");
    let id = pick(&mut stage, Some("TanLight"));
    assert!(stage.html.contains("Colours of the selected panel") && stage.html.contains(">TanLight</span>"));
    let key = For::Key(id.clone(), "fgcolor".into());
    stage.press_text(&picker::open(key, "chip-fgcolor"));
    assert!(stage.html.contains("TanLight, everywhere") && stage.html.contains("detaches it from TanLight"));
    assert!(stage.html.contains("other places on this page and in the scheme"));
    // The scheme's colour is aimed at, and set.
    stage.send(Msg::Picker(picker::Msg::Aim(For::Color("TanLight".into()))));
    stage.send(Msg::Picker(picker::Msg::Set("1 2 3 255".into())));
    let scheme = stage.game.core.text(SCHEME).unwrap();
    assert!(scheme.contains("1 2 3 255"));
    assert_eq!(stage.game.core.project.past.len(), 1);
    // The assistant is asked, and told what about.
    stage.press(&Msg::Chips(chips::Msg::Ask("fgcolor".into())));
    stage.wait(1.0);
    assert!(!stage.html.contains("TanLight, everywhere"), "the picker has closed");
}

#[test]
fn a_panel_without_a_colour_is_given_one() {
    let mut stage = on("gameplay");
    let id = pick(&mut stage, None);
    stage.press(&Msg::Chips(chips::Msg::Add));
    stage.wait(1.0);
    let panel = stage.game.core.panel(&id).unwrap().clone();
    let doc = tf2_hud::kv::Doc::read(&*stage.game.core.text(&panel.file).unwrap());
    let node = doc.at(&panel.key_path).unwrap();
    assert!(["fgcolor", "drawcolor", "bgcolor_override"].iter().any(|key| node.text(key) == Some("255 255 255 255")));
    assert!(stage.html.contains("aria-expanded=\"true\"") && stage.html.contains("aria-label=\"Change colour\""));
}

#[test]
fn the_bar_sets_what_is_seen() {
    let mut stage = editor(None, "/tf2/hud-editor/editor");
    stage.press(&Msg::Menu("tool-page".into()));
    assert!(stage.html.contains("role=\"option\""));
    stage.press(&Msg::Toolbar(toolbar::Msg::Page("mainmenu".into())));
    assert!(stage.game.core.menu.is_none() && stage.game.core.tour.page == "mainmenu");
    stage.press(&Msg::Menu("tool-resolution".into()));
    stage.press(&Msg::Toolbar(toolbar::Msg::Resolution("custom".into())));
    stage.send(Msg::Toolbar(toolbar::Msg::Wide("1000".into())));
    // An empty field is no number yet.
    stage.send(Msg::Toolbar(toolbar::Msg::Tall(String::new())));
    let core = &stage.game.core;
    assert_eq!((core.view.screen().w, core.view.screen().h), (1000.0, 1080.0));
    stage.press(&Msg::Toolbar(toolbar::Msg::Swap));
    assert_eq!(stage.game.core.view.screen().w, 1080.0);
    stage.press(&Msg::Toolbar(toolbar::Msg::Mine));
    assert_eq!(commands(&mut stage, "preview:screen").len(), 1);
    device(&mut stage, "preview:screen", json!([2560.0, 1440.0]));
    assert!(stage.html.contains("16:9 · 853×480"));
    for (msg, is) in [
        (toolbar::Msg::Hidden, (|view| view.show_hidden) as fn(&tf2_hud::view::View) -> bool),
        (toolbar::Msg::Bounds, |view| view.show_bounds),
        (toolbar::Msg::Minmode, |view| view.minmode),
        (toolbar::Msg::Player, |view| view.player3d),
        (toolbar::Msg::Models, |view| !view.models3d),
    ] {
        stage.press(&Msg::Toolbar(msg));
        assert!(is(&stage.game.core.view));
    }
    stage.press(&Msg::Menu("tool-platform".into()));
    stage.press(&Msg::Toolbar(toolbar::Msg::Platform("x360".into())));
    assert_eq!(stage.game.core.view.env, "x360");
}

#[test]
fn a_language_file_is_read_and_kept() {
    let mut stage = editor(None, "/tf2/hud-editor/editor");
    stage.press(&Msg::Menu("tool-language".into()));
    assert!(stage.html.contains(" · no file"));
    assert!(stage.html.contains(&kit::html! { (act(&Msg::Toolbar(toolbar::Msg::LanguageFile))) }.into_string()));
    let give = |stage: &mut Stage<Editor>, text: &str| {
        io::put(toolbar::LANGUAGE_FILE, text.as_bytes().to_vec());
        device(stage, "preview:language", json!(null));
    };
    give(&mut stage, "\"lang\" { \"Language\" \"Klingon\" \"Tokens\" { \"A\" \"B\" } }");
    assert!(stage.html.contains("That is not a TF2 language file"));
    give(&mut stage, "\"lang\" { \"Language\" \"German\" \"Tokens\" { \"RMH_Test\" \"Hallo\" } }");
    assert!(stage.html.contains("Loaded german strings"));
    let core = &stage.game.core;
    assert_eq!(
        (core.language().as_str(), core.tokens().get("rmh_test").map(String::as_str)),
        ("german", Some("Hallo"))
    );
    assert_eq!(commands(&mut stage, "preview:keep-assets").len(), 1);
}
