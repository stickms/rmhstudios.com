//! Solitaire, Spider and Minesweeper pressed without a browser. What needs a game of a chosen shape is in
//! `src/apps/cards/tests.rs`.

use std::collections::BTreeSet;

use dunesday::apps::AppMsg;
use dunesday::apps::cards::table::Msg as Cards;
use dunesday::apps::minesweeper::Msg as Mines;
use dunesday::engine::apps::AppId;
use dunesday::engine::os::Params;
use dunesday::ui::Dunesday;
use dunesday::ui::msg::{Drag, Msg};
use kit::Start;
use kit::headless::Stage;

fn logged_on(kept: &[(&str, &str)]) -> Stage<Dunesday> {
    let mut all = vec![("session:dunesday:session", "in")];
    all.extend_from_slice(kept);
    let mut stage: Stage<Dunesday> = Stage::new(Start::with(None, &all));
    stage.game.desk.os.windows.clear();
    stage
}

fn open(stage: &mut Stage<Dunesday>, app: AppId) -> u32 {
    stage.send(Msg::Open(app, Params::new(), None));
    stage.wait(10.0);
    stage.game.desk.os.active.unwrap()
}

fn drag(phase: &str, x: f64, y: f64) -> Drag {
    Drag { phase: phase.into(), at: vec![x, y], ..Drag::default() }
}

/// A pointer's press and release on a pile, with no way between them.
fn click(stage: &mut Stage<Dunesday>, id: u32, wrap: fn(Cards) -> AppMsg, pile: usize, i: i32) {
    stage.send(Msg::App(id, wrap(Cards::Press(pile, i, drag("down", 10.0, 10.0)))));
    stage.send(Msg::App(id, wrap(Cards::Press(pile, i, drag("up", 11.0, 10.0)))));
}

#[test]
fn solitaire_reads_its_save_and_adds_to_it() {
    let save = r#"{"played":3,"won":1,"best":90,"draw":3,"extra":true}"#;
    let mut stage = logged_on(&[("dunesday:solitaire", save)]);
    let id = open(&mut stage, AppId::Solitaire);
    let sol = |m| AppMsg::Solitaire(m);
    assert!(stage.html.contains("ds-cards ds-sol") && stage.html.contains("Tableau 7, "));
    assert!(stage.html.contains("Moves: 0") && stage.html.contains("Time: 0:00"));
    // Opening writes nothing.
    assert_eq!(stage.stored["dunesday:solitaire"], save);
    click(&mut stage, id, sol, 0, -1);
    assert!(stage.html.contains("Moves: 1") && stage.html.contains("ds-card--slide"));
    assert_eq!(stage.stored["dunesday:solitaire"], r#"{"best":90,"draw":3,"extra":true,"played":4,"won":1}"#);
    // The click the browser makes of the same release is not a second draw.
    stage.send(Msg::App(id, sol(Cards::Activate(0))));
    assert!(stage.html.contains("Moves: 1"));
    stage.wait(2100.0);
    assert!(stage.html.contains("Time: 0:02"));
    stage.send(Msg::App(id, sol(Cards::Activate(0))));
    assert!(stage.html.contains("Moves: 2"));
    stage.send(Msg::App(id, sol(Cards::Key("ctrl+z".into()))));
    assert!(stage.html.contains("Moves: 1") && stage.html.contains("Move undone."));
    stage.key("h");
    assert!(stage.html.contains("--hint"));
    stage.wait(2000.0);
    assert!(!stage.html.contains("--hint"));
    // Another draw asks first, as a game has begun.
    stage.send(Msg::App(id, sol(Cards::Menu(0))));
    assert!(stage.html.contains("menuitemcheckbox") && stage.html.contains("Draw three"));
    stage.press(&Msg::App(id, sol(Cards::Variant(1))));
    assert!(stage.html.contains("Start a new game?") && !stage.html.contains("ds-menu7"));
    stage.press(&Msg::App(id, sol(Cards::Confirm(1))));
    assert!(stage.html.contains("Moves: 0") && stage.stored["dunesday:solitaire"].contains(r#""draw":1"#));
    stage.press(&Msg::App(id, sol(Cards::Menu(0))));
    stage.press(&Msg::App(id, sol(Cards::Stats)));
    assert!(stage.html.contains("Games played") && stage.html.contains("25%"));
    stage.key("Escape");
    assert!(!stage.html.contains("Games played"));
}

#[test]
fn the_keyboard_picks_up_and_puts_down() {
    let mut stage = logged_on(&[]);
    let id = open(&mut stage, AppId::Solitaire);
    stage.press(&Msg::App(id, AppMsg::Solitaire(Cards::Activate(12))));
    assert!(stage.html.contains("ds-card--selected") && stage.html.contains("Selected "));
    stage.key("Escape");
    assert!(!stage.html.contains("ds-card--selected") && stage.html.contains("Selection cancelled."));
    stage.send(Msg::App(id, AppMsg::Solitaire(Cards::Arrow(12, "arrowright".into()))));
    assert!(
        stage
            .html
            .contains(r#"data-pile="0" aria-label="Stock, face down, 24 cards" aria-pressed="false" data-cursor"#)
    );
}

#[test]
fn spider_deals_a_row_and_keeps_its_count() {
    let mut stage = logged_on(&[("dunesday:spider", r#"{"suits":4}"#)]);
    let id = open(&mut stage, AppId::Spider);
    let spider = |m| AppMsg::Spider(m);
    assert!(stage.html.contains("Stock, 5 deals left") && stage.html.contains("Score: 500"));
    click(&mut stage, id, spider, 0, -1);
    assert!(stage.html.contains("Stock, 4 deals left") && stage.html.contains("Score: 499"));
    assert_eq!(stage.stored["dunesday:spider"], r#"{"best":0,"played":1,"suits":4,"won":0}"#);
    stage.send(Msg::App(id, spider(Cards::Key("f2".into()))));
    assert!(stage.html.contains("Stock, 5 deals left") && stage.html.contains("New game dealt."));
    // A card carried nowhere comes back.
    stage.send(Msg::App(id, spider(Cards::Press(9, 5, drag("down", 100.0, 100.0)))));
    stage.send(Msg::App(id, spider(Cards::Press(9, 5, drag("move", 140.0, 700.0)))));
    assert!(stage.html.contains("ds-card--dragging") && stage.html.contains("translate(40px,600px)"));
    stage.send(Msg::App(id, spider(Cards::Press(9, 5, drag("up", 140.0, 2700.0)))));
    assert!(stage.html.contains("ds-card--returning") && stage.html.contains("Moves: 0"));
    stage.wait(300.0);
    assert!(!stage.html.contains("ds-card--returning"));
}

#[test]
fn minesweeper_reads_its_save_and_keeps_its_shape() {
    let save = r#"{"level":"custom","custom":{"rows":10,"cols":12,"mines":20},"marks":false,"best":{"beginner":12},"played":{"beginner":2},"won":{"beginner":1}}"#;
    let mut stage = logged_on(&[("dunesday:minesweeper", save)]);
    let id = open(&mut stage, AppId::Minesweeper);
    let mines = |m| Msg::App(id, AppMsg::Minesweeper(m));
    assert!(stage.html.contains("Custom: 10 rows by 12 columns"));
    stage.press(&mines(Mines::Click(0)));
    assert!(stage.html.contains("ds-ms__cell--open"));
    stage.send(mines(Mines::Menu(0)));
    stage.press(&mines(Mines::Level("beginner".into())));
    assert!(stage.html.contains("Beginner: 9 rows by 9 columns"));
    assert_eq!(
        stage.stored["dunesday:minesweeper"],
        r#"{"best":{"beginner":12},"custom":{"rows":10,"cols":12,"mines":20},"level":"beginner","marks":false,"played":{"beginner":2},"won":{"beginner":1}}"#
    );
    // A flag, and with marks off it goes straight back.
    stage.send(mines(Mines::Context(3)));
    assert!(stage.html.contains("ds-ms__flag") && stage.html.contains("Mines left: </span>9"));
    stage.send(mines(Mines::Context(3)));
    assert!(!stage.html.contains("ds-ms__flag\""));
    stage.press(&mines(Mines::Menu(0)));
    stage.press(&mines(Mines::Stats));
    assert!(stage.html.contains("Minesweeper statistics") && stage.html.contains("12 s"));
    stage.press(&mines(Mines::CloseDialog));
    stage.press(&mines(Mines::Menu(0)));
    stage.press(&mines(Mines::OpenCustom));
    assert!(stage.html.contains("Custom field"));
    stage.send(mines(Mines::Rows("40".into())));
    stage.send(mines(Mines::Custom));
    assert!(stage.html.contains("mines 10–253."));
    stage.send(mines(Mines::Rows("9".into())));
    stage.send(mines(Mines::Custom));
    assert!(stage.html.contains("Custom: 9 rows by 12 columns"));
}

#[test]
fn a_long_press_flags_and_the_keys_move() {
    let mut stage = logged_on(&[]);
    let id = open(&mut stage, AppId::Minesweeper);
    let mines = |m| Msg::App(id, AppMsg::Minesweeper(m));
    let finger = |phase, x| Drag { touch: true, ..drag(phase, x, 5.0) };
    stage.send(mines(Mines::Press(5, finger("down", 0.0))));
    stage.wait(500.0);
    assert!(stage.html.contains("ds-ms__flag"));
    // The browser's own long press and the click that follows add nothing.
    stage.send(mines(Mines::Context(5)));
    stage.send(mines(Mines::Press(5, finger("up", 0.0))));
    stage.send(mines(Mines::Click(5)));
    assert!(stage.html.contains("ds-ms__flag") && !stage.html.contains("ds-ms__cell--open"));
    // A finger that wanders is no long press.
    stage.send(mines(Mines::Press(7, finger("down", 0.0))));
    stage.send(mines(Mines::Press(7, finger("move", 30.0))));
    stage.wait(500.0);
    assert_eq!(stage.html.matches("ds-ms__flag\"").count(), 1);
    stage.send(mines(Mines::GridKey("ctrl+end".into())));
    assert!(stage.html.contains(r#"data-i="80" aria-colindex="9" tabindex="0""#));
    stage.send(mines(Mines::GridKey("f".into())));
    assert_eq!(stage.html.matches("ds-ms__flag\"").count(), 2);
}

#[test]
fn a_game_of_mines_ends_and_is_counted() {
    let mut stage = logged_on(&[]);
    let id = open(&mut stage, AppId::Minesweeper);
    let mines = |m| Msg::App(id, AppMsg::Minesweeper(m));
    for i in 0..81 {
        stage.send(mines(Mines::Click(i)));
        if stage.html.contains("ds-ms__dialog") {
            break;
        }
        stage.wait(1000.0);
    }
    assert!(stage.html.contains("Game lost") || stage.html.contains("You won!"));
    assert!(stage.stored["dunesday:minesweeper"].contains(r#""played":{"beginner":1}"#));
    stage.key("F2");
    assert!(!stage.html.contains("ds-ms__dialog") && stage.html.contains("ds-ms__board--ready"));
}

#[test]
fn anything_may_be_pressed_on_the_three() {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let screens = [
        "Games played",
        "About Solitaire",
        "About Spider",
        "Start a new game?",
        "Game lost",
        "About Minesweeper",
        "ds-menu7",
    ];
    for app in [AppId::Solitaire, AppId::Spider, AppId::Minesweeper] {
        let mut stage = logged_on(&[]);
        open(&mut stage, app);
        let mut seed = 11;
        for step in 0..1500 {
            let all: Vec<String> = stage
                .presses()
                .into_iter()
                // The desktop's own presses, and Exit, would close the window.
                .filter(|p| p.starts_with("{\"App\"") && !p.contains("\"Exit\""))
                .collect();
            let at = (kit::js::mulberry32(&mut seed) * all.len() as f64) as usize;
            stage.press_text(&all[at]);
            if step % 5 == 0 {
                stage.wait(700.0);
            }
            seen.extend(screens.iter().filter(|s| stage.html.contains(*s)));
        }
        assert_eq!(stage.game.desk.os.windows.len(), 1);
    }
    assert_eq!(seen.len(), screens.len(), "{seen:?}");
}
