//! The game as a player has it: pages, presses and keys, without a browser.

use std::collections::BTreeSet;
use std::path::Path;

use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::{Start, act};
use serde_json::{Value, json};
use temple_of_joy::engine::save::{ENDPOINT, LOCAL_KEY, META_KEY};
use temple_of_joy::engine::{Action, State};
use temple_of_joy::lane;
use temple_of_joy::ui::web::Media;
use temple_of_joy::ui::{Msg, Side, Temple, Way, panels};

/// The headless clock's start (`Date.now()`).
const CLOCK: f64 = 1_800_000_000_000.0;
const MINE: &str = "/api/temple-of-joy/efficiency";

fn member() -> Option<User> {
    Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() })
}

/// A temple that has been played, saved `ago` seconds before now.
fn played(joy: f64, ago: f64, change: impl FnOnce(&mut State)) -> String {
    let mut state = State::new(CLOCK);
    (state.joy, state.run_joy, state.lifetime_joy, state.peak_joy) = (joy, joy, joy, joy);
    state.sources.set("acolyte", 7.0);
    state.total_touches = 40.0;
    state.playtime = 7_200.0;
    change(&mut state);
    state.save_text(CLOCK - ago * 1000.0)
}

fn answered(mut stage: Stage<Temple>, cloud: Option<&str>) -> Stage<Temple> {
    let data: Value = cloud.map_or(Value::Null, |text| serde_json::from_str(text).unwrap());
    assert!(stage.answer(ENDPOINT, 200, json!({ "saveData": data })));
    stage
}

fn enter(stage: &mut Stage<Temple>) {
    stage.press(&Msg::Enter);
    stage.wait(600.0);
    assert!(stage.html.contains("toj-frame"), "the doors open");
}

fn visitor() -> Stage<Temple> {
    let mut stage = Stage::<Temple>::new(Start::default());
    enter(&mut stage);
    stage
}

/// Time passes, a frame at a time.
fn run(stage: &mut Stage<Temple>, ms: f64) {
    let mut left = ms;
    while left > 0.0 {
        stage.wait(250.0_f64.min(left));
        stage.frame();
        left -= 250.0;
    }
}

fn posts(stage: &Stage<Temple>) -> usize {
    stage.asked.iter().filter(|a| a.path == ENDPOINT && a.method == "POST").count()
}

fn kept(stage: &Stage<Temple>) -> Value {
    serde_json::from_str(&stage.stored[LOCAL_KEY]).unwrap()
}

#[test]
fn the_cover_is_the_loading_screen() {
    cover::<Temple>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
    let stage = Stage::<Temple>::new(Start::with(member(), &[]));
    assert!(stage.html.contains("Opening the doors"));
}

#[test]
fn a_visitor_plays_and_is_kept_on_this_device_only() {
    let mut stage = Stage::<Temple>::new(Start::default());
    assert!(stage.html.contains("Enter the Temple") && stage.asked.is_empty());
    enter(&mut stage);
    stage.press(&Msg::GlobeKey);
    assert_eq!(stage.game.state().unwrap().total_touches, 1.0);
    assert!(stage.html.contains("toj-burst") && stage.samples.len() == 1);
    // Fifteen seconds of quiet.
    run(&mut stage, 16_000.0);
    assert_eq!(kept(&stage)["totalTouches"], 1.0);
    assert!(stage.stored[META_KEY].contains("\"owner\":null"));
    assert!(!stage.asked.iter().any(|a| a.path == ENDPOINT || a.path == MINE), "nothing of a visitor's is sent");
    assert!(!stage.html.contains("toj-burst"));
}

#[test]
fn an_account_save_is_opened_and_written_back() {
    let save = played(5_000.0, 3_600.0, |_| {});
    let mut stage = answered(Stage::new(Start::with(member(), &[])), Some(&save));
    assert!(stage.html.contains("Continue") && stage.html.contains("Saved joy"));
    enter(&mut stage);
    assert!(stage.html.contains("The night office"));
    stage.press(&Msg::Do(Action::ShowVigilDialog(false)));
    assert!(!stage.html.contains("aria-modal"));
    let state = stage.game.state().unwrap();
    assert!(state.sources.of("acolyte") == 7.0 && state.joy > 5_000.0);
    // Looking away writes both.
    stage.send(kit::Game::away(&stage.game).unwrap());
    assert_eq!(posts(&stage), 1);
    let sent = stage.asked.iter().find(|a| a.path == ENDPOINT && a.method == "POST").unwrap().sent();
    assert_eq!(sent["saveData"], kept(&stage));
    assert_eq!(sent["saveData"]["version"], 3);
    assert!(stage.stored[META_KEY].contains("\"owner\":\"u1\""));
    // The heartbeat, and a write that fails is tried again without waiting out the gap.
    assert!(stage.answer(ENDPOINT, 200, json!({})));
    stage.wait(20_000.0);
    stage.frame();
    assert_eq!(posts(&stage), 1);
    assert!(stage.answer(ENDPOINT, 429, json!({})));
    run(&mut stage, 1_000.0);
    stage.send(Msg::SaveNow);
    assert_eq!(posts(&stage), 1);
    // The title screen reads the temple as it was left.
    stage.send(Msg::Tab("settings".into()));
    stage.press(&Msg::MainMenu);
    assert!(stage.html.contains("Continue"));
    enter(&mut stage);
    assert!(stage.game.state().unwrap().tab == "settings");
}

#[test]
fn two_saves_that_have_both_been_played_are_asked_about() {
    // The device is ahead in touches, the account in time.
    let local = played(100.0, 60.0, |s| s.total_touches = 900.0);
    let cloud = played(100.0, 60.0, |s| s.playtime = 90_000.0);
    let start = Start::with(member(), &[(LOCAL_KEY, &local)]);
    let mut stage = answered(Stage::new(start), Some(&cloud));
    assert!(stage.html.contains("You have two saves"));
    stage.key("Escape");
    stage.frame();
    assert!(stage.html.contains("You have two saves"), "it cannot be dismissed");
    assert_eq!(posts(&stage), 0);
    stage.press(&Msg::Choose(Side::Cloud));
    assert_eq!(posts(&stage), 1);
    assert_eq!(kept(&stage)["playtime"], 90_000.0);
    assert!(stage.html.contains("Continue"));
}

#[test]
fn a_device_that_is_ahead_catches_the_account_up_and_a_stranger_s_save_is_not_read() {
    let ahead = played(100.0, 60.0, |s| s.total_touches = 900.0);
    let behind = played(100.0, 120.0, |_| {});
    let stage = answered(Stage::new(Start::with(member(), &[(LOCAL_KEY, &ahead)])), Some(&behind));
    assert_eq!(posts(&stage), 1);
    let meta = r#"{"owner":"someone-else","at":1}"#;
    let stage = answered(Stage::new(Start::with(member(), &[(LOCAL_KEY, &ahead), (META_KEY, meta)])), None);
    assert!(stage.html.contains("Enter the Temple") && posts(&stage) == 0);
    // An account that does not answer: the device's copy is played after eight seconds.
    let mut stage = Stage::<Temple>::new(Start::with(member(), &[(LOCAL_KEY, &ahead)]));
    stage.wait(8_100.0);
    assert!(stage.html.contains("Continue"));
}

#[test]
fn settings_change_the_temple_and_the_save() {
    let mut stage = visitor();
    stage.press(&Msg::Tab("settings".into()));
    stage.press(&Msg::Do(Action::SetTheme("vespers".into())));
    assert!(stage.html.contains("data-theme=\"vespers\""));
    stage.send(Msg::Music("0".into()));
    assert_eq!(stage.tracks.as_ref().map(|(_, volume)| *volume), Some(0.0));
    stage.press(&Msg::SaveNow);
    assert!(stage.html.contains("Saved."));
    let code = {
        let mut other = State::new(CLOCK);
        other.joy = 1234.0;
        other.export_code(CLOCK)
    };
    stage.press(&Msg::Paste);
    stage.send(Msg::Pasted("nonsense".into()));
    stage.press(&Msg::ImportPasted);
    assert!(stage.html.contains("That is not a save."));
    stage.send(Msg::Pasted(code));
    stage.press(&Msg::ImportPasted);
    assert!(stage.html.contains("Loaded.") && stage.game.state().unwrap().joy == 1234.0);
    stage.press(&Msg::Do(Action::ShowResetDialog(true)));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
    stage.press(&Msg::Do(Action::ShowResetDialog(true)));
    stage.press(&Msg::Reset);
    assert!(!stage.stored.contains_key(LOCAL_KEY) && stage.game.state().unwrap().joy == 0.0);
}

#[test]
fn the_keyboard_walks_the_menu_and_the_rooms() {
    let mut stage = Stage::<Temple>::new(Start::default());
    stage.key_at("Escape", "");
    assert!(stage.html.contains("data-aim=\"quit\""));
    stage.key_at("ArrowUp", "menu-quit");
    assert!(stage.html.contains("data-aim=\"enter\""));
    stage.send(Msg::Aim(Some(Way::Quit)));
    // Quit is a link; Space presses it all the same.
    assert!(stage.html.contains("<a href=\"/games\" class=\"toj-menu-btn toj-menu-btn-quit\""));
    stage.key_at(" ", "menu-quit");
    assert_eq!(stage.gone.as_deref(), Some("/games"));
    let mut stage = visitor();
    stage.key_at("ArrowRight", "tab");
    assert_eq!(stage.game.state().unwrap().tab, "sources");
    stage.key_at("End", "tab");
    assert_eq!(stage.game.state().unwrap().tab, "settings");
    // On a phone the rest are behind More.
    stage.game.state_mut().grace = 1.0;
    stage.send(Msg::Screen(Media { stacked: true, bar: true, short: false }));
    stage.press(&Msg::Rooms(true));
    assert!(stage.html.contains("toj-sheet"));
    stage.key("Escape");
    assert!(!stage.html.contains("toj-sheet"));
}

#[test]
fn the_alley_takes_a_frame_of_bowling() {
    let mut stage = visitor();
    stage.game.state_mut().lifetime_joy = 1e6;
    stage.frame();
    stage.press(&Msg::Do(Action::OpenBowl));
    assert!(stage.html.contains("The Lane") && !stage.html.contains("data-canvas=\"globes\""));
    for _ in 0..3 {
        if stage.presses().contains(&act(&Msg::Lane(lane::Msg::Roll))) {
            stage.press(&Msg::Lane(lane::Msg::Roll));
            for _ in 0..1_000 {
                stage.wait(16.0);
                stage.frame();
            }
        }
    }
    stage.press(&Msg::Lane(lane::Msg::Bank));
    let bowl = &stage.game.state().unwrap().bowl;
    assert!(bowl.frames == 1.0 && !stage.html.contains("toj-bowl-scrim"));
    assert!(stage.html.contains("data-canvas=\"globes\""));
}

/// A temple late enough that every room is there.
fn rich() -> String {
    played(1e30, 10.0, |s| {
        for source in temple_of_joy::engine::data::SOURCES.iter() {
            s.sources.set(source.id.0, 30.0);
            if source.minigame.is_some() {
                s.source_levels.set(source.id.0, 3.0);
            }
        }
        (s.garden.unlocked, s.choir.unlocked, s.exchange.unlocked, s.hours.unlocked) = (true, true, true, true);
        (s.manna.held, s.manna.revealed) = (40.0, true);
        (s.grace, s.ascensions, s.globes) = (500.0, 1.0, 3.0);
    })
}

/// Presses anything a page offers: every screen draws, and every press is one the game knows.
#[test]
fn anything_can_be_pressed_in_any_order() {
    let save = rich();
    let mut seen = BTreeSet::new();
    let mut dice = 5;
    for round in 0..4 {
        let mut stage = answered(Stage::new(Start::with(member(), &[])), Some(&save));
        enter(&mut stage);
        let small = round % 2 == 1;
        stage.send(Msg::Screen(Media { stacked: small, bar: small, short: false }));
        for turn in 0..700 {
            if !stage.html.contains("toj-frame") {
                if stage.html.contains("toj-menu") {
                    enter(&mut stage);
                    stage.send(Msg::Screen(Media { stacked: small, bar: small, short: false }));
                }
                continue;
            }
            let tabs = [
                "temple",
                "sources",
                "blessings",
                "garden",
                "choir",
                "exchange",
                "hours",
                "legacy",
                "trophies",
                "settings",
            ];
            if turn % 70 == 0 {
                stage.send(Msg::Tab(tabs[turn / 70 % tabs.len()].into()));
            }
            let presses = stage.presses();
            assert!(!presses.is_empty(), "a page with no way on: {}", stage.html);
            let press = presses[(mulberry32(&mut dice) * presses.len() as f64) as usize].clone();
            if press == act(&Msg::Reset) || press == act(&Msg::Do(Action::Ascend)) && turn < 500 {
                continue;
            }
            stage.press_text(&press);
            stage.wait(mulberry32(&mut dice) * 400.0);
            stage.frame();
            stage.answer(ENDPOINT, 200, json!({}));
            stage.answer(MINE, 200, json!({ "efficiency": { "score": 2500 } }));
            for (mark, name) in [
                ("toj-menu", "menu"),
                ("toj-sheet", "sheet"),
                ("vigil-", "vigil"),
                ("Let it go", "ascend"),
                ("ascension, through", "manna"),
                ("through every ascension", "manna"),
                ("Empty the temple</h2>", "reset"),
                ("toj-bowl-scrim", "lane"),
                ("toj-toast", "toast"),
            ] {
                if stage.html.contains(mark) {
                    seen.insert(name);
                }
            }
            if let Some(state) = stage.game.state() {
                seen.insert(tabs.iter().find(|tab| **tab == state.tab).copied().unwrap_or("?"));
            }
        }
    }
    for wanted in [
        "temple",
        "sources",
        "blessings",
        "garden",
        "choir",
        "exchange",
        "hours",
        "legacy",
        "trophies",
        "settings",
        "sheet",
        "manna",
        "reset",
        "lane",
        "toast",
    ] {
        assert!(seen.contains(wanted), "never shown: {wanted}, {seen:?}");
    }
}

#[test]
fn a_message_reads_as_it_was_written() {
    for msg in [
        Msg::Do(Action::Buy("acolyte".into())),
        Msg::Panel(panels::Msg::Act(Action::Sow(3))),
        Msg::Lane(lane::Msg::Aim("0.5".into())),
        Msg::Choose(Side::Local),
    ] {
        let text = act(&msg);
        assert_eq!(act(&kit::json::read::<Msg>(&text).unwrap()), text);
    }
}
