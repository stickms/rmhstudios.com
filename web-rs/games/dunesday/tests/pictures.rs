//! Paint and Windows Photo Viewer pressed without a browser.

use dunesday::apps::AppMsg;
use dunesday::apps::paint::{Hover, Msg as Paint, Stroke, Tool};
use dunesday::apps::photos::{Msg as Photos, Pinch, Size};
use dunesday::engine::apps::AppId;
use dunesday::engine::os::{Params, params};
use dunesday::engine::vfs::{self, PICTURES, RECYCLE};
use dunesday::ui::Dunesday;
use dunesday::ui::msg::Msg;
use dunesday::ui::pictures::{self, Picture};
use kit::headless::Stage;
use kit::{Game, Key, Start};

fn logged_on() -> Stage<Dunesday> {
    let mut stage: Stage<Dunesday> = Stage::new(Start::with(None, &[("session:dunesday:session", "in")]));
    stage.game.desk.os.windows.clear();
    stage
}

fn open(stage: &mut Stage<Dunesday>, app: AppId, with: Params) -> u32 {
    stage.send(Msg::Open(app, with, None));
    stage.game.desk.os.active.unwrap()
}

fn paint(stage: &mut Stage<Dunesday>, id: u32, msg: Paint) {
    stage.send(Msg::App(id, AppMsg::Paint(msg)));
}

fn photos(stage: &mut Stage<Dunesday>, id: u32, msg: Photos) {
    stage.send(Msg::App(id, AppMsg::Photos(msg)));
}

/// A stroke on a canvas that lies at the window's corner at its own size.
fn stroke(phase: &str, x: f64, y: f64, button: i16) -> Stroke {
    Stroke { phase: phase.into(), at: vec![x, y, 0.0, 0.0, 0.0, 640.0, 400.0, 1280.0, 800.0], shift: false, button }
}

fn drag(stage: &mut Stage<Dunesday>, id: u32, from: (f64, f64), to: (f64, f64), button: i16) {
    for (phase, (x, y)) in [("down", from), ("move", to), ("up", to)] {
        paint(stage, id, Paint::Draw(stroke(phase, x, y, button)));
    }
}

fn pixel(stage: &Stage<Dunesday>, id: u32, x: usize, y: usize) -> [u8; 3] {
    let shown = stage.game.pixels(&id.to_string()).unwrap();
    let at = (y * shown.width as usize + x) * 4;
    [shown.rgba[at], shown.rgba[at + 1], shown.rgba[at + 2]]
}

fn title(stage: &Stage<Dunesday>, id: u32) -> String {
    stage.game.desk.os.win(id).unwrap().title.clone().unwrap()
}

fn named<'a>(stage: &'a Stage<Dunesday>, name: &str) -> Option<&'a vfs::Node> {
    stage.game.desk.os.vfs.values().find(|n| n.name == name)
}

const WHITE: [u8; 3] = [255; 3];
const BLACK: [u8; 3] = [0; 3];
const RED: [u8; 3] = [0xed, 0x1c, 0x24];

#[test]
fn paint_draws_with_both_colours_and_takes_it_back() {
    let mut stage = logged_on();
    let id = open(&mut stage, AppId::Paint, Params::new());
    assert!(stage.html.contains("data-pixels") && title(&stage, id) == "Untitled - Paint");
    paint(&mut stage, id, Paint::Colour2("#ed1c24".into()));
    drag(&mut stage, id, (10.0, 10.0), (100.0, 10.0), 0);
    drag(&mut stage, id, (10.0, 50.0), (100.0, 50.0), 2);
    assert_eq!((pixel(&stage, id, 50, 10), pixel(&stage, id, 50, 50)), (BLACK, RED));
    assert_eq!(title(&stage, id), "*Untitled - Paint");
    paint(&mut stage, id, Paint::Key("ctrl+z".into()));
    assert_eq!(pixel(&stage, id, 50, 50), WHITE);
    paint(&mut stage, id, Paint::Key("ctrl+shift+z".into()));
    assert_eq!(pixel(&stage, id, 50, 50), RED);

    // A shape shows while it is drawn, and a press that draws none leaves no step behind.
    paint(&mut stage, id, Paint::Tool(Tool::Rect));
    paint(&mut stage, id, Paint::Draw(stroke("down", 200.0, 100.0, 0)));
    paint(&mut stage, id, Paint::Draw(stroke("move", 300.0, 200.0, 0)));
    assert_eq!(pixel(&stage, id, 250, 100), BLACK);
    paint(&mut stage, id, Paint::Draw(stroke("up", 200.0, 100.0, 0)));
    assert_eq!(pixel(&stage, id, 250, 100), WHITE);
    drag(&mut stage, id, (200.0, 100.0), (300.0, 200.0), 0);
    paint(&mut stage, id, Paint::Tool(Tool::Fill));
    drag(&mut stage, id, (250.0, 150.0), (250.0, 150.0), 2);
    assert_eq!(pixel(&stage, id, 250, 150), RED);
    // The picker takes a colour and hands back the last drawing tool.
    paint(&mut stage, id, Paint::Tool(Tool::Picker));
    drag(&mut stage, id, (250.0, 150.0), (250.0, 150.0), 0);
    paint(&mut stage, id, Paint::Tool(Tool::Eraser));
    assert!(stage.html.contains("background:#ed1c24"));
    drag(&mut stage, id, (250.0, 150.0), (260.0, 150.0), 0);
    assert_eq!(pixel(&stage, id, 255, 150), RED);
    paint(&mut stage, id, Paint::Clear);
    assert_eq!(pixel(&stage, id, 255, 150), WHITE);
    paint(&mut stage, id, Paint::Hover(Hover(vec![3.5, 4.0, 0.0, 0.0, 640.0, 400.0])));
    assert!(stage.html.contains("3, 4px"));
}

#[test]
fn paint_saves_to_pictures_asks_first_and_opens_again() {
    let mut stage = logged_on();
    let id = open(&mut stage, AppId::Paint, Params::new());
    drag(&mut stage, id, (10.0, 10.0), (100.0, 10.0), 0);
    paint(&mut stage, id, Paint::New);
    assert!(stage.html.contains("Do you want to save changes to Untitled?"));
    paint(&mut stage, id, Paint::SaveFirst);
    assert!(stage.html.contains("Save as type: PNG"));
    paint(&mut stage, id, Paint::Name("a/b".into()));
    paint(&mut stage, id, Paint::SubmitName);
    assert!(stage.html.contains("ds-paint-error"));
    paint(&mut stage, id, Paint::Name("cat.jpg".into()));
    paint(&mut stage, id, Paint::SubmitName);
    let cat = named(&stage, "cat.png").unwrap();
    assert_eq!(cat.parent.as_deref(), Some(PICTURES));
    assert!(cat.content.as_deref().unwrap().starts_with("data:image/png;base64,"));
    let cat = cat.id.clone();
    // What was waiting for the save then happens.
    assert_eq!(title(&stage, id), "Untitled - Paint");
    assert!(stage.stored["dunesday:os"].contains("cat.png"));

    // The same name again is asked about.
    drag(&mut stage, id, (10.0, 90.0), (100.0, 90.0), 0);
    paint(&mut stage, id, Paint::Save);
    paint(&mut stage, id, Paint::Name("CAT".into()));
    paint(&mut stage, id, Paint::SubmitName);
    assert!(stage.html.contains("cat.png already exists"));
    paint(&mut stage, id, Paint::Replace);
    assert_eq!(title(&stage, id), "cat.png - Paint");

    paint(&mut stage, id, Paint::New);
    paint(&mut stage, id, Paint::Open);
    assert!(stage.html.contains("ds-paint-filelist"));
    paint(&mut stage, id, Paint::Chosen(cat));
    // A 2 by 1 picture: red, and nothing.
    let rgba = vec![255, 0, 0, 255, 0, 0, 0, 0];
    stage.send(pictures::seen(Some(Picture { natural: (2, 1), width: 2, height: 1, rgba })));
    assert_eq!((pixel(&stage, id, 0, 0), pixel(&stage, id, 1, 0)), ([255, 0, 0], WHITE));
    assert_eq!(title(&stage, id), "cat.png - Paint");
}

#[test]
fn a_full_disk_refuses_the_picture_and_keeps_the_work() {
    let mut stage = logged_on();
    let (files, ids) = stage.game.desk.files();
    let filler = "x".repeat(vfs::QUOTA_BYTES - vfs::byte_size(files) - 200);
    let new = vfs::New { name: "big.txt".into(), content: Some(filler), ..vfs::New::default() };
    vfs::create(files, PICTURES, new, ids).unwrap();
    // Every file is stored as text: a name long enough to pass the limit.
    let id = open(&mut stage, AppId::Paint, Params::new());
    drag(&mut stage, id, (10.0, 10.0), (100.0, 10.0), 0);
    paint(&mut stage, id, Paint::Save);
    paint(&mut stage, id, Paint::Name("x".repeat(100)));
    paint(&mut stage, id, Paint::SubmitName);
    assert!(stage.html.contains("not enough space on Local Disk"));
    assert!(title(&stage, id).starts_with('*'));
}

#[test]
fn photos_fits_zooms_pans_steps_and_deletes() {
    let mut stage = logged_on();
    for name in ["x.png", "y.png"] {
        let (files, ids) = stage.game.desk.files();
        let content = Some("data:image/png;base64,AAAA".to_owned());
        vfs::create(files, PICTURES, vfs::New { name: name.into(), content, ..vfs::New::default() }, ids).unwrap();
    }
    let inside = vfs::children(&stage.game.desk.os.vfs, PICTURES);
    let all: Vec<String> = inside.iter().filter(|n| !n.is_folder()).map(|n| n.id.clone()).collect();
    assert!(all.len() > 1, "the seeded Pictures has several");
    let id = open(&mut stage, AppId::Photos, params(&[("file", &all[0])]));
    stage.send(pictures::seen(Some(Picture { natural: (1000, 500), ..Picture::default() })));
    photos(&mut stage, id, Photos::Sized(Size([524.0, 524.0])));
    assert!(stage.html.contains("scale(0.5)") && stage.html.contains("50%"));
    photos(&mut stage, id, Photos::Wheel("-100".into()));
    assert!(stage.html.contains("57%"));
    for (phase, x) in [("down", 100.0), ("move", 130.0), ("up", 130.0)] {
        let drag = Stroke { phase: phase.into(), at: vec![x, 100.0], ..Stroke::default() };
        photos(&mut stage, id, Photos::Pan(drag));
    }
    assert!(stage.html.contains("translate(30px, 0px)"));
    photos(&mut stage, id, Photos::Pinch(Pinch([0.0, 1.0])));
    photos(&mut stage, id, Photos::Pinch(Pinch([1.0, 2.0])));
    assert!(stage.html.contains("115%"));
    photos(&mut stage, id, Photos::Actual);
    assert!(stage.html.contains("scale(1)"));
    photos(&mut stage, id, Photos::RotateRight);
    photos(&mut stage, id, Photos::Info);
    assert!(stage.html.contains("rotate(90deg)") && stage.html.contains("1000 × 500"));

    photos(&mut stage, id, Photos::Next);
    assert!(stage.html.contains("is-loading") && title(&stage, id).contains("Windows Photo Viewer"));
    stage.send(pictures::seen(None));
    assert!(stage.html.contains("ds-photos-missing"));

    photos(&mut stage, id, Photos::Previous);
    photos(&mut stage, id, Photos::Play);
    assert!(stage.html.contains("ds-photos-showimg"));
    let before = title(&stage, id);
    stage.wait(3100.0);
    assert_ne!(title(&stage, id), before);
    let key = |key: &str| Key { key: key.into(), code: key.into(), repeat: false, dialog: true, ..Key::default() };
    let escape = stage.game.key(&key("Escape")).unwrap();
    stage.send(escape);
    assert!(!stage.html.contains("ds-photos-showimg"));

    let delete = stage.game.key(&key("Delete")).unwrap();
    stage.send(delete);
    assert!(stage.html.contains("to the Recycle Bin?"));
    photos(&mut stage, id, Photos::Delete);
    assert!(stage.game.desk.os.win(id).is_none());
    assert_eq!(vfs::children(&stage.game.desk.os.vfs, RECYCLE).len(), 1);
}
