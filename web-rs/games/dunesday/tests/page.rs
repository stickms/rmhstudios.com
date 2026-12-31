//! The desktop drawn and pressed without a browser.

use std::path::Path;

use dunesday::apps::AppMsg;
use dunesday::apps::run::Msg as Run;
use dunesday::engine::apps::{AppId, DEFS};
use dunesday::engine::os::{Params, Snap};
use dunesday::engine::state::{STORAGE_KEY, State};
use dunesday::engine::value::Object;
use dunesday::ui::Dunesday;
use dunesday::ui::msg::{Drag, End, Menu, Msg, Pos, Pref};
use kit::Start;
use kit::headless::{Stage, cover};

fn visitor() -> Stage<Dunesday> {
    Stage::new(Start::with(None, &[]))
}

fn logged_on(kept: &[(&str, &str)]) -> Stage<Dunesday> {
    let mut all = vec![("session:dunesday:session", "in")];
    all.extend_from_slice(kept);
    Stage::new(Start::with(None, &all))
}

fn drag(phase: &str, x: f64, y: f64, over: Option<&str>) -> Drag {
    Drag { phase: phase.into(), at: vec![x, y], over: over.map(str::to_owned), ..Drag::default() }
}

fn open(stage: &mut Stage<Dunesday>, app: AppId) -> u32 {
    stage.send(Msg::Open(app, Params::new(), None));
    stage.game.desk.os.active.unwrap()
}

#[test]
fn a_visitor_logs_on_to_a_new_desktop() {
    let mut stage = visitor();
    assert!(stage.html.contains("ds-logon") && stage.html.contains("Guest"));
    stage.send(Msg::LogOn);
    stage.wait(1500.0);
    assert!(stage.html.contains("ds-taskbar") && stage.html.contains("Read Me.txt"));
    // The first visit opens Getting Started, once.
    assert_eq!(stage.game.desk.os.windows.len(), 1);
    assert!(stage.stored["dunesday:os"].contains(r#""firstRun":false"#));
    assert!(stage.stored["dunesday:os"].ends_with(r#""version":1}"#));
    let state = State::hydrate(&Object::read(&stage.stored[STORAGE_KEY]), &stage.game.desk.book.today);
    assert_eq!(state, stage.game.desk.book.state);
}

#[test]
fn a_reload_comes_back_to_what_was_saved() {
    let mut stage = logged_on(&[]);
    stage.send(Msg::Set(Pref::NewFolder));
    stage.send(Msg::RenameText("Snacks".into()));
    stage.send(Msg::RenameKey("enter".into()));
    stage.send(Msg::Set(Pref::Contrast));
    let os = stage.stored["dunesday:os"].clone();
    let again = logged_on(&[("dunesday:os", &os), ("dunesday:sound", "off")]);
    assert!(again.html.contains("Snacks") && again.html.contains("ds-os--contrast"));
    assert!(again.game.desk.muted && again.game.desk.os.windows.is_empty());
}

#[test]
fn windows_move_snap_resize_and_close() {
    let mut stage = logged_on(&[]);
    stage.game.desk.os.windows.clear();
    let id = open(&mut stage, AppId::Aquarium);
    let before = stage.game.desk.os.win(id).unwrap().rect;
    stage.send(Msg::TitleDrag(id, drag("down", 500.0, 200.0, None)));
    stage.send(Msg::TitleDrag(id, drag("move", 530.0, 220.0, None)));
    stage.send(Msg::TitleDrag(id, drag("up", 530.0, 220.0, None)));
    let after = stage.game.desk.os.win(id).unwrap().rect;
    assert_eq!((after.x - before.x, after.y - before.y), (30.0, 20.0));
    stage.send(Msg::TitleDrag(id, drag("down", 500.0, 200.0, None)));
    stage.send(Msg::TitleDrag(id, drag("move", 2.0, 300.0, None)));
    assert!(stage.html.contains("ds-snap-preview--left"));
    stage.send(Msg::TitleDrag(id, drag("up", 2.0, 300.0, None)));
    assert_eq!(stage.game.desk.os.win(id).unwrap().snap, Some(Snap::Left));
    stage.send(Msg::Maximize(id));
    stage.send(Msg::Resize(id, "se".into(), drag("down", 0.0, 0.0, None)));
    stage.send(Msg::Resize(id, "se".into(), drag("up", 40.0, -5000.0, None)));
    let sized = stage.game.desk.os.win(id).unwrap().rect;
    assert_eq!(sized.h, 180.0);
    assert!(stage.stored["dunesday:os"].contains(r#""aquarium":{"#));
    stage.send(Msg::Minimize(id));
    assert!(stage.html.contains("ds-os-win--min"));
    stage.send(Msg::TaskButton(AppId::Aquarium));
    assert_eq!(stage.game.desk.os.active, Some(id));
    stage.send(Msg::Close(id));
    assert!(stage.game.desk.os.windows.is_empty() && !stage.html.contains("ds-aquarium-app"));
}

#[test]
fn a_phone_fills_the_screen_with_each_window() {
    let mut stage = logged_on(&[]);
    stage.send(Msg::Sized(390.0, 800.0));
    assert!(stage.html.contains("ds-os--compact") && stage.html.contains("ds-os-win--compact"));
    assert!(!stage.html.contains("ds-showdesk") && !stage.html.contains("ds-gadget-col"));
    assert!(!stage.html.contains("ds-os-resize"));
}

#[test]
fn the_run_box_opens_what_is_typed_and_keeps_it() {
    let mut stage = logged_on(&[("dunesday:run", r#"["calc"]"#)]);
    let id = open(&mut stage, AppId::Run);
    assert!(stage.html.contains(r#"value="calc""#));
    stage.send(Msg::App(id, AppMsg::Run(Run::Typed("winver".into()))));
    stage.send(Msg::App(id, AppMsg::Run(Run::Run)));
    assert!(stage.html.contains("Version 6.1"));
    assert_eq!(stage.stored["dunesday:run"], r#"["winver","calc"]"#);
    let id = open(&mut stage, AppId::Run);
    stage.send(Msg::App(id, AppMsg::Run(Run::Typed("nonsense".into()))));
    stage.send(Msg::App(id, AppMsg::Run(Run::Run)));
    assert!(stage.html.contains("Windows cannot find “nonsense”"));
}

#[test]
fn an_icon_dragged_to_the_bin_is_recycled() {
    let mut stage = logged_on(&[]);
    let note = stage.game.desk.os.vfs.values().find(|n| n.name == "Read Me.txt").unwrap().id.clone();
    stage.send(Msg::IconDrag(note.clone(), drag("down", 40.0, 300.0, None)));
    stage.send(Msg::IconDrag(note.clone(), drag("move", 40.0, 120.0, Some("recycle"))));
    assert!(stage.html.contains("ds-drag-ghost") && stage.html.contains("ds-drop-over"));
    stage.send(Msg::IconDrag(note.clone(), drag("up", 40.0, 120.0, Some("recycle"))));
    assert_eq!(stage.game.desk.os.vfs[&note].parent.as_deref(), Some("recycle"));
    stage.send(Msg::Context(Menu::Desk(Some("recycle".into())), Pos([50.0, 150.0])));
    assert!(stage.html.contains("Empty Recycle Bin"));
}

#[test]
fn start_finds_programs_and_leaves() {
    let mut stage = logged_on(&[]);
    stage.send(Msg::Start);
    assert!(stage.html.contains("ds-sm-search"));
    stage.send(Msg::Query("aqua".into()));
    stage.send(Msg::StartKey("enter".into()));
    assert!(stage.html.contains("ds-tank") && !stage.html.contains("ds-sm-search"));
    stage.send(Msg::Leave(End::Shutdown));
    stage.wait(2000.0);
    assert!(stage.html.contains("safe to turn off") && stage.game.desk.os.windows.is_empty());
    stage.send(Msg::PowerOn);
    assert!(stage.html.contains("ds-boot"));
    stage.wait(2000.0);
    assert!(stage.html.contains("ds-logon"));
}

#[test]
fn the_plan_is_saved_followed_and_told_of() {
    let mut stage = logged_on(&[("dunesday:sync", r#"{"feedId":"abcdefgh12","token":"0123456789abcdef0123"}"#)]);
    assert!(stage.asked.iter().any(|a| a.method == "GET" && a.path == "/api/dunesday/sync/abcdefgh12"));
    stage.send(Msg::Preset(dunesday::engine::state::Preset::Essentials));
    assert!(stage.stored[STORAGE_KEY].contains(r#""incredible-hulk":false"#));
    stage.wait(1600.0);
    let put = stage.asked.iter().find(|a| a.method == "PUT").expect("the change is saved");
    assert!(put.sent()["state"]["included"]["iron-man"].as_bool().unwrap());
    assert!(stage.answer("/api/dunesday/sync/abcdefgh12", 404, serde_json::json!({})));
    assert!(!stage.stored.contains_key("dunesday:sync"));
    assert!(stage.html.contains("sync was turned off"));
}

#[test]
fn every_program_opens_and_anything_may_be_pressed() {
    let mut stage = logged_on(&[]);
    for def in DEFS {
        let id = open(&mut stage, def.id);
        assert!(stage.html.contains(&format!(r#"data-app="{}""#, def.name)), "{}", def.name);
        stage.send(Msg::Close(id));
    }
    let mut seed = 5;
    for _ in 0..1500 {
        let all = stage.presses();
        if all.is_empty() {
            stage.wait(2000.0);
            continue;
        }
        let at = (kit::js::mulberry32(&mut seed) * all.len() as f64) as usize;
        stage.press_text(&all[at]);
        if at.is_multiple_of(7) {
            stage.wait(500.0);
        }
    }
}

#[test]
fn the_cover_is_the_logon_screens_wall() {
    cover::<Dunesday>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}
