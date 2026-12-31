//! Explorer, Notepad, Calculator, Task Manager, the prompt, Internet Explorer and Personalization, pressed without a
//! browser.

use dunesday::apps::AppMsg;
use dunesday::apps::calculator::{Key, Msg as Calc, Op};
use dunesday::apps::cmd::Msg as Cmd;
use dunesday::apps::explorer::{Msg as Ex, Verb};
use dunesday::apps::ie::{self, Msg as Ie, Page};
use dunesday::apps::notepad::Msg as Np;
use dunesday::apps::personalize::Msg as Pz;
use dunesday::apps::taskmgr::{Msg as Tm, Section};
use dunesday::engine::apps::AppId;
use dunesday::engine::os::{Params, params};
use dunesday::engine::vfs::{DESKTOP, DOCUMENTS, RECYCLE, VIDEOS};
use dunesday::ui::Dunesday;
use dunesday::ui::msg::{Drag, Menu, Msg, Pos};
use kit::Start;
use kit::headless::Stage;

fn desktop() -> Stage<Dunesday> {
    let mut stage: Stage<Dunesday> = Stage::new(Start::with(None, &[("session:dunesday:session", "in")]));
    stage.game.desk.os.windows.clear();
    stage
}

fn open(stage: &mut Stage<Dunesday>, app: AppId, with: Params) -> u32 {
    stage.send(Msg::Open(app, with, None));
    stage.game.desk.os.active.unwrap()
}

fn node(stage: &Stage<Dunesday>, name: &str) -> Option<String> {
    stage.game.desk.os.vfs.values().find(|n| n.name == name).map(|n| n.id.clone())
}

fn title(stage: &Stage<Dunesday>, id: u32) -> String {
    stage.game.desk.os.win(id).unwrap().title.clone().unwrap_or_default()
}

#[test]
fn explorer_makes_renames_moves_and_empties() {
    let mut stage = desktop();
    let id = open(&mut stage, AppId::Explorer, params(&[("path", DOCUMENTS)]));
    let say = |stage: &mut Stage<Dunesday>, msg: Ex| stage.send(Msg::App(id, AppMsg::Explorer(msg)));
    assert_eq!(title(&stage, id), "Documents");
    say(&mut stage, Ex::Do(Verb::NewFolder));
    assert!(stage.html.contains("ds-rename"));
    say(&mut stage, Ex::RenameText("Snacks".into()));
    say(&mut stage, Ex::RenameKey("enter".into()));
    let folder = node(&stage, "Snacks").unwrap();
    let notes = node(&stage, "Marathon notes.txt").unwrap();
    // Cut the notes and paste them into the new folder.
    say(&mut stage, Ex::Click(["n:", &notes].concat()));
    say(&mut stage, Ex::Key("ctrl+x".into()));
    assert!(stage.html.contains("ds-ex-item--cut"));
    say(&mut stage, Ex::Open(["n:", &folder].concat()));
    assert_eq!(title(&stage, id), "Snacks");
    say(&mut stage, Ex::Key("ctrl+v".into()));
    assert_eq!(stage.game.desk.os.vfs[&notes].parent.as_deref(), Some(folder.as_str()));
    assert!(stage.stored["dunesday:os"].contains(r#""name":"Snacks""#));
    say(&mut stage, Ex::Back);
    say(&mut stage, Ex::Click(["n:", &folder].concat()));
    say(&mut stage, Ex::Do(Verb::Delete));
    assert_eq!(stage.game.desk.os.vfs[&folder].parent.as_deref(), Some(RECYCLE));
    say(&mut stage, Ex::Go(RECYCLE.into()));
    say(&mut stage, Ex::Do(Verb::Empty));
    assert!(stage.html.contains("permanently delete this 1 item?"));
    say(&mut stage, Ex::Yes);
    assert!(!stage.game.desk.os.vfs.contains_key(&folder) && !stage.game.desk.os.vfs.contains_key(&notes));
    say(&mut stage, Ex::Context(None, Pos([10.0, 10.0])));
    assert!(stage.html.contains("Empty Recycle Bin") && stage.html.contains("ds-menu7"));
}

#[test]
fn a_title_is_watched_and_dragged_out_of_the_plan() {
    let mut stage = desktop();
    let id = open(&mut stage, AppId::Explorer, params(&[("path", VIDEOS)]));
    let say = |stage: &mut Stage<Dunesday>, msg: Ex| stage.send(Msg::App(id, AppMsg::Explorer(msg)));
    assert!(stage.html.contains("MCU Phase 1") && stage.html.contains("ds-ex-list--icons"));
    say(&mut stage, Ex::Open("g:p1".into()));
    say(&mut stage, Ex::Click("t:iron-man".into()));
    say(&mut stage, Ex::Do(Verb::Watched(true)));
    assert!(stage.game.desk.book.state.watched.contains_key("iron-man"));
    let drag = |phase: &str, x: f64| Drag {
        phase: phase.into(),
        at: vec![x, 100.0],
        over: Some("recycle".into()),
        ..Drag::default()
    };
    say(&mut stage, Ex::Drag("t:iron-man".into(), drag("down", 10.0)));
    say(&mut stage, Ex::Drag("t:iron-man".into(), drag("move", 90.0)));
    assert!(stage.html.contains("ds-drag-ghost"));
    say(&mut stage, Ex::Drag("t:iron-man".into(), drag("up", 90.0)));
    // The click that follows a drag picks nothing.
    say(&mut stage, Ex::Click("t:iron-man".into()));
    assert_eq!(stage.game.desk.book.state.included.get("iron-man"), Some(&false));
    say(&mut stage, Ex::Go(RECYCLE.into()));
    assert!(stage.html.contains("Iron Man"));
    say(&mut stage, Ex::Click("t:iron-man".into()));
    say(&mut stage, Ex::Do(Verb::Restore));
    assert_ne!(stage.game.desk.book.state.included.get("iron-man"), Some(&false));
}

#[test]
fn notepad_saves_under_a_name_and_asks_before_losing() {
    let mut stage = desktop();
    let id = open(&mut stage, AppId::Notepad, Params::new());
    let say = |stage: &mut Stage<Dunesday>, msg: Np| stage.send(Msg::App(id, AppMsg::Notepad(msg)));
    assert_eq!(title(&stage, id), "Untitled - Notepad");
    say(&mut stage, Np::Typed("one\ntwo".into()));
    assert_eq!(title(&stage, id), "*Untitled - Notepad");
    assert!(stage.html.contains("Ln 2, Col 4"));
    say(&mut stage, Np::New);
    assert!(stage.html.contains("Do you want to save changes to Untitled?"));
    say(&mut stage, Np::SaveChanges);
    say(&mut stage, Np::Name("list".into()));
    say(&mut stage, Np::Submit);
    let file = node(&stage, "list.txt").unwrap();
    assert_eq!(stage.game.desk.os.vfs[&file].content.as_deref(), Some("one\ntwo"));
    assert_eq!(stage.game.desk.os.vfs[&file].parent.as_deref(), Some(DOCUMENTS));
    // New followed the save.
    assert_eq!(title(&stage, id), "Untitled - Notepad");
    say(&mut stage, Np::Open);
    assert!(stage.html.contains("ds-modal7-list"));
    say(&mut stage, Np::OpenFile(file.clone()));
    assert_eq!(title(&stage, id), "list.txt - Notepad");
    say(&mut stage, Np::TimeDate);
    assert_eq!(title(&stage, id), "*list.txt - Notepad");
    say(&mut stage, Np::Key("ctrl+s".into()));
    assert!(stage.game.desk.os.vfs[&file].content.as_deref().unwrap().len() > 7);
    say(&mut stage, Np::Menu("file".into()));
    assert!(stage.html.contains("Ctrl+S"));
    say(&mut stage, Np::Exit);
    assert!(stage.game.desk.os.win(id).is_none());
}

#[test]
fn the_calculator_adds_and_shows_the_days() {
    let mut stage = desktop();
    let id = open(&mut stage, AppId::Calculator, Params::new());
    let say = |stage: &mut Stage<Dunesday>, msg: Calc| stage.send(Msg::App(id, AppMsg::Calculator(msg)));
    for key in [Key::Digit(2), Key::Op(Op::Add), Key::Digit(3), Key::Op(Op::Multiply), Key::Digit(4), Key::Eq] {
        say(&mut stage, Calc::Press(key));
    }
    assert!(stage.html.contains(">20</output>"));
    stage.key("9");
    stage.key("Delete");
    assert!(stage.html.contains(">0</output>"));
    let narrow = stage.game.desk.os.win(id).unwrap().rect.w;
    say(&mut stage, Calc::Heard("ctrl+e".into()));
    assert_eq!(stage.game.desk.os.win(id).unwrap().rect.w, narrow + 280.0);
    assert!(stage.html.contains("ds-calc-date"));
    say(&mut stage, Calc::From("2026-12-03".into()));
    assert!(stage.html.contains("2 weeks, 1 days"));
    say(&mut stage, Calc::Menu("view".into()));
    assert!(stage.html.contains("Days until Dunesday") && stage.html.contains("Ctrl+E"));
}

#[test]
fn task_manager_ends_what_is_picked_and_keeps_the_screensaver() {
    let mut stage = desktop();
    let aquarium = open(&mut stage, AppId::Aquarium, Params::new());
    let id = open(&mut stage, AppId::Taskmgr, Params::new());
    let say = |stage: &mut Stage<Dunesday>, msg: Tm| stage.send(Msg::App(id, AppMsg::Taskmgr(msg)));
    say(&mut stage, Tm::PickApp(aquarium));
    say(&mut stage, Tm::End);
    assert!(stage.game.desk.os.win(aquarium).is_none());
    say(&mut stage, Tm::Section(Section::Procs));
    assert!(stage.html.contains("taskmgr.exe") && stage.html.contains("dwm.exe"));
    say(&mut stage, Tm::PickProc("sys:dwm".into()));
    say(&mut stage, Tm::EndProc);
    assert!(stage.html.contains("is a critical part of Dunesday 7"));
    say(&mut stage, Tm::Section(Section::Perf));
    stage.wait(3000.0);
    assert!(stage.html.contains("00:00:03") && stage.html.contains("ds-tm-line"));
    // Its clock is not the reader's hand.
    stage.game.desk.os.prefs.screensaver_min = 1.0;
    stage.wait(62_000.0);
    assert!(stage.html.contains("ds-saver"));
}

#[test]
fn the_prompt_remembers_and_completes() {
    let mut stage = desktop();
    let id = open(&mut stage, AppId::Cmd, Params::new());
    let say = |stage: &mut Stage<Dunesday>, msg: Cmd| stage.send(Msg::App(id, AppMsg::Cmd(msg)));
    let key = |name: &str| Cmd::Key(name.into());
    say(&mut stage, Cmd::Typed("cd do".into()));
    say(&mut stage, key("tab"));
    assert!(stage.html.contains(r#"value="cd Documents""#));
    say(&mut stage, key("tab"));
    assert!(stage.html.contains(r#"value="cd Downloads""#));
    say(&mut stage, key("shift+tab"));
    say(&mut stage, key("enter"));
    assert!(stage.html.contains("\\Documents&gt;"));
    say(&mut stage, key("arrowup"));
    assert!(stage.html.contains(r#"value="cd Documents""#));
    say(&mut stage, key("escape"));
    say(&mut stage, Cmd::Typed("start winver".into()));
    say(&mut stage, key("enter"));
    assert!(stage.game.desk.os.windows.iter().any(|w| w.app == AppId::About));
    say(&mut stage, Cmd::Typed("taskkill /im cmd.exe".into()));
    say(&mut stage, key("enter"));
    assert!(stage.game.desk.os.win(id).is_none());
}

#[test]
fn internet_explorer_frames_this_site_alone() {
    let origin = "https://rmhstudios.com";
    let page = |typed: &str| ie::classify(typed, origin).page;
    for refused in [
        "javascript:alert(1)",
        "JavaScript:alert(1)",
        "data:text/html,x",
        "file:///etc/passwd",
        "vbscript:x",
        "localhost:3000",
        "plain words",
        "//rmhstudios.com//evil.example/x",
        "https://rmhstudios.com//evil.example",
        "https://rmhstudios.com/\\evil.example",
    ] {
        assert_eq!(page(refused), Page::Invalid, "{refused}");
    }
    for outside in [
        "https://example.com",
        "example.com/a",
        "//evil.example/x",
        "https://rmhstudios.com.evil.example/",
        "https://rmhstudios.com@evil.example/",
    ] {
        assert_eq!(page(outside), Page::External, "{outside}");
    }
    for inside in ["/dunesday", "/Dunesday/x", "rmhstudios.com/dunesday?a", "/blog/../dunesday#plan=x"] {
        assert_eq!(page(inside), Page::Inside, "{inside}");
    }
    assert_eq!(page("/blog"), Page::Site("/blog".into()));
    assert_eq!(page("https://www.rmhstudios.com/news?a=1#b"), Page::Site("/news?a=1#b".into()));
    assert_eq!(page(""), Page::Home);

    let mut stage = desktop();
    let id = open(&mut stage, AppId::Ie, Params::new());
    let say = |stage: &mut Stage<Dunesday>, msg: Ie| stage.send(Msg::App(id, AppMsg::Ie(msg)));
    assert!(stage.html.contains("ds-ie-home") && !stage.html.contains("<iframe"));
    say(&mut stage, Ie::Query("iron".into()));
    assert!(stage.html.contains("ds-ie-results"));
    say(&mut stage, Ie::Go("/blog".into()));
    let sandbox =
        r#"sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-popups-to-escape-sandbox""#;
    assert!(stage.html.contains(sandbox) && stage.html.contains(r#"src="/blog""#));
    say(&mut stage, Ie::Typed("example.com".into()));
    say(&mut stage, Ie::Submit);
    assert!(!stage.html.contains("<iframe") && stage.html.contains("outside the sandbox"));
    say(&mut stage, Ie::Step(-1));
    assert!(stage.html.contains("<iframe"));
}

#[test]
fn personalization_applies_at_once_and_is_kept() {
    let mut stage = desktop();
    let id = open(&mut stage, AppId::Personalize, Params::new());
    let say = |stage: &mut Stage<Dunesday>, msg: Pz| stage.send(Msg::App(id, AppMsg::Personalize(msg)));
    say(&mut stage, Pz::Glass("ruby".into()));
    say(&mut stage, Pz::Wallpaper("aurora".into()));
    say(&mut stage, Pz::TextScale(1.25));
    say(&mut stage, Pz::Night("true".into()));
    say(&mut stage, Pz::Sounds);
    assert!(stage.html.contains("ds-glass--ruby") && stage.html.contains(r#"data-night="true""#));
    assert!(stage.stored["dunesday:os"].contains(r#""textScale":1.25"#));
    assert_eq!(stage.stored["dunesday:sound"], "off");
    stage.send(Msg::Context(Menu::Desk(Some(DESKTOP.into())), Pos([1.0, 1.0])));
}
