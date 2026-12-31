//! The screens, drawn and pressed with no browser.

use std::collections::BTreeSet;
use std::path::Path;

use kit::headless::{Stage, cover};
use kit::{Live, Start, act};
use velum2099::engine::save::SAVE_KEY;
use velum2099::ui::{Msg, Page, Screen, Velum};

fn stage(kept: &[(&str, &str)]) -> Stage<Velum> {
    Stage::new(Start::with(None, kept))
}

/// Runs `seconds` of frames.
fn run(s: &mut Stage<Velum>, seconds: f64) {
    for _ in 0..(seconds * 20.0) as usize {
        s.wait(50.0);
        s.frame();
    }
}

fn booted(kept: &[(&str, &str)]) -> Stage<Velum> {
    let mut s = stage(kept);
    run(&mut s, 30.0);
    assert_eq!(s.game.screen(), &Screen::Menu);
    s
}

#[test]
fn a_visitor_boots_drives_and_comes_back() {
    let mut s = booted(&[]);
    s.press(&Msg::Pick(0));
    assert_eq!(s.game.screen(), &Screen::Drive);
    s.hands.keys = vec!["KeyW".to_owned()];
    run(&mut s, 4.0);
    let car = &s.game.sim().unwrap().car;
    assert!(car.velocity > 10.0 && car.pos[2] < -10.0, "{car:?}");
    assert!(s.html.contains("取货 · PICK UP") && s.html.contains("KM/H"));
    assert!(!s.sounds.is_empty());
    s.key("Escape");
    assert_eq!(s.game.screen(), &Screen::Menu);
}

#[test]
fn a_campaign_is_begun_and_its_first_mission_driven() {
    let mut s = booted(&[]);
    s.press(&Msg::Pick(1));
    s.press(&Msg::Go(Page::NewGame));
    s.press(&Msg::StartNew);
    assert!(s.stored[SAVE_KEY].contains("\"unlockedMissionIds\":[\"act1_m01_dead_drop\"]"));
    s.press(&Msg::Play("act1_m01_dead_drop".to_owned()));
    run(&mut s, 1.0);
    assert!(s.html.contains("GHOST ROUTE") && s.html.contains("Reach the pickup beacon"));
    assert!(s.html.contains("NYX VALE"));
    // Put at the beacon: the cargo is taken.
    let t = s.game.sim().unwrap().mission.target.unwrap();
    let car = &mut s.game.sim_mut().unwrap().car;
    car.pos = [t.x, 0.0, t.z];
    run(&mut s, 0.2);
    assert!(s.html.contains("Deliver the sealed capsule"));
    s.key("Escape");
    assert_eq!(s.game.screen(), &Screen::Story(Page::Main));
}

#[test]
fn a_save_of_the_react_page_opens_and_keeps_what_it_had() {
    let save = r#"{"version":1,"currentMissionId":"act1_m02_package_screams","completedMissionIds":["act1_m01_dead_drop"],"unlockedMissionIds":["act1_m01_dead_drop","act1_m02_package_screams"],"evidenceFragments":["ev01_training_day"],"velaIntegrity":44,"factionRep":{"staticSaints":10},"choices":{"forgaveVela":true,"firstChoice":"sell"},"neurodriveAlert":"broken"}"#;
    let mut s = booted(&[(SAVE_KEY, save)]);
    s.press(&Msg::Pick(1));
    assert!(s.html.contains("CONTINUE ROUTE") && s.html.contains("The Package Screams"));
    s.press(&Msg::Go(Page::Archive));
    assert!(s.html.contains("EVIDENCE 01"));
    s.press(&Msg::Go(Page::Main));
    s.press(&Msg::Go(Page::Briefing("act1_m02_package_screams".to_owned())));
    s.press(&Msg::Play("act1_m02_package_screams".to_owned()));
    let written = &s.stored[SAVE_KEY];
    for kept in ["\"velaIntegrity\":44", "\"forgaveVela\":true", "\"firstChoice\":\"sell\"", "\"neurodriveAlert\":10"] {
        assert!(written.contains(kept), "{kept} in {written}");
    }
}

#[test]
fn the_console_takes_commands() {
    let mut s = booted(&[]);
    s.press(&Msg::Pick(4));
    for command in ["/fov 90", "/fov 500", "/nothing", "hello", "/help", "/palette 3"] {
        s.send(Msg::Typed(command.to_owned()));
        s.send(Msg::Run);
    }
    assert_eq!((s.game.settings().fov, s.game.settings().palette, s.game.settings().palette_lock), (90, 3, true));
    assert!(s.html.contains("超出范围") && s.html.contains("未知命令"));
    s.key("Escape");
    assert_eq!(s.game.screen(), &Screen::Menu);
}

#[test]
fn a_lobby_is_made_and_the_cruise_begun() {
    let mut s = booted(&[]);
    s.press(&Msg::Pick(2));
    assert_eq!(s.joined.as_deref(), Some("/socket/"));
    s.hear(Live::Connected { again: false });
    s.press(&Msg::Create);
    assert_eq!(s.emitted.last().unwrap().0, "velum:createLobby");
    let state = r#"{"roomId":"AB12CD","status":"WAITING","hostId":"me","players":[{"id":"me","name":"Driver","ready":false,"isHost":true,"colorIndex":0}]}"#;
    s.hear(Live::Event("velum:joined".into(), state.into()));
    assert!(s.html.contains("AB12CD"));
    s.press(&Msg::StartCruise);
    s.hear(Live::Event("velum:gameStarted".into(), r#"{"roomId":"AB12CD"}"#.into()));
    assert_eq!(s.game.screen(), &Screen::Drive);
    run(&mut s, 0.5);
    assert!(s.emitted.iter().any(|(name, data)| name == "velum:playerState" && data.contains("AB12CD")));
    s.key("Escape");
    assert!(s.emitted.iter().any(|(name, _)| name == "velum:leaveLobby"));
    assert!(s.joined.is_none());
}

#[test]
fn anything_pressed_in_any_order_draws() {
    let mut s = booted(&[]);
    let mut seen = BTreeSet::new();
    let mut dice = 7_i32;
    for turn in 0..3000 {
        let presses: Vec<String> =
            s.presses().into_iter().filter(|p| *p != act(&Msg::Quit) && *p != act(&Msg::Pick(3))).collect();
        let roll = kit::js::mulberry32(&mut dice);
        if s.game.screen() == &Screen::Drive && roll < 0.8 {
            s.hands.keys = if roll < 0.4 { vec!["KeyW".into(), "KeyF".into()] } else { vec!["KeyA".into()] };
            run(&mut s, 1.0);
            if roll < 0.05 {
                s.key("Escape");
            }
        } else if !presses.is_empty() && s.game.screen() != &Screen::Lobby {
            let i = (kit::js::mulberry32(&mut dice) * presses.len() as f64) as usize;
            s.press_text(&presses[i]);
        } else {
            s.key("Escape");
            if s.game.screen() == &Screen::Lobby {
                s.send(Msg::LeaveLobbyScreen);
            }
        }
        let screen = format!("{:?}", s.game.screen());
        seen.insert(screen.split(['(', ' ']).next().unwrap().to_owned());
        assert!(turn < 3000);
    }
    for screen in ["Menu", "Console", "Story", "Drive"] {
        assert!(seen.contains(screen), "{seen:?}");
    }
}

#[test]
fn the_capture_keeps_to_the_keys() {
    let mut s = booted(&[]);
    // Nothing taken: the menu says so.
    s.press(&Msg::Pick(3));
    assert!(s.html.contains("没有数据可以导出"));
    s.press(&Msg::Pick(0));
    assert!(s.game.data().recording && !s.game.data().continuous);
    s.key("c");
    run(&mut s, 0.1);
    s.key("t");
    assert!(s.game.data().continuous);
    s.key("l");
    s.key("Escape");
    assert!(!s.game.data().recording);
}

#[test]
fn the_city_is_built_around_a_car_and_others() {
    let mut s = booted(&[]);
    s.press(&Msg::Pick(0));
    run(&mut s, 2.0);
    let mut city = velum2099::scene::City::new(0.35, "");
    let mut ghosts = velum2099::engine::online::Ghosts::default();
    ghosts.hear(velum2099::engine::online::State { id: "b".into(), name: "Nyx".into(), ..Default::default() });
    let settings = s.game.settings().clone();
    for palette in [0, 3] {
        let frame = city.frame(s.game.sim().unwrap(), palette, &settings, &ghosts, 1.0, 0.016);
        assert_eq!(frame.post.passes.len(), 1);
    }
    city.frame(s.game.sim().unwrap(), 3, &settings, &Default::default(), 1.1, 0.016);
}

#[test]
fn the_cover_is_what_the_boot_begins_with() {
    cover::<Velum>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}
