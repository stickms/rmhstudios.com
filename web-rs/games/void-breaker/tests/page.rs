//! The game as a player has it: pages, presses, keys and frames, without a browser.

use std::collections::BTreeSet;
use std::path::Path;

use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::{Game as _, Start, act};
use serde_json::{Value, json};
use void_breaker::engine::data::WEAPONS;
use void_breaker::engine::meta::Meta;
use void_breaker::engine::save::{self, META_KEY, RUSH_KEY, SAVE_KEY};
use void_breaker::engine::state::Phase;
use void_breaker::ui::{Breaker, Msg, Panel, Screen, pads};

const CLOUD: &str = "/api/game-saves/void-breaker";
const ASSIST_RUN: &str = "/api/games/void-breaker/assist-run";
const SCORE: &str = "/api/void-breaker/score";
const RUSH_SCORE: &str = "/api/games/void-breaker-boss-rush/score";

fn member() -> Option<User> {
    Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() })
}

fn visitor(kept: &[(&str, &str)]) -> Stage<Breaker> {
    Stage::new(Start::with(None, kept))
}

fn signed_in(kept: &[(&str, &str)], account: Value) -> Stage<Breaker> {
    let mut stage = Stage::new(Start::with(member(), kept));
    assert!(stage.answer(CLOUD, 200, account));
    stage
}

/// Frames at `hz` for `ms` of the player's time.
fn play(stage: &mut Stage<Breaker>, hz: f64, ms: f64) {
    let frames = (ms / 1000.0 * hz).round() as usize;
    for _ in 0..frames {
        stage.wait(1000.0 / hz);
        stage.frame();
    }
}

/// Stands still with one hit point left until something arrives.
fn die(stage: &mut Stage<Breaker>) {
    stage.game.game.player.hp = 1.0;
    for _ in 0..20_000 {
        play(stage, 30.0, 100.0);
        if stage.game.screen == Screen::Over {
            return;
        }
        let choice = stage.game.game.pending_upgrades.first().map(|u| u.id);
        if let (Phase::Upgrade, Some(id)) = (stage.game.game.state, choice) {
            stage.send(Msg::Pick(id));
        }
        stage.game.game.player.hp = stage.game.game.player.hp.min(1.0);
    }
    panic!("nothing came");
}

fn sent(stage: &Stage<Breaker>, path: &str) -> Option<Value> {
    stage.asked.iter().rev().find(|asked| asked.path == path).map(|asked| asked.sent())
}

#[test]
fn the_cover_is_what_the_page_begins_with() {
    cover::<Breaker>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
    assert!(visitor(&[]).html.starts_with("<div translate=\"no\" class=\"vb-page notranslate\">"));
}

/// A member at the menu, whose account has no save of the Forge.
fn member_at_the_menu(kept: &[(&str, &str)]) -> Stage<Breaker> {
    signed_in(kept, json!({ "saveData": null }))
}

/// Presses the button that begins a run, and answers what is asked before it.
fn begin(stage: &mut Stage<Breaker>, msg: Msg) {
    stage.press(&msg);
    assert!(stage.answer(ASSIST_RUN, 200, json!({ "profile": null })));
    assert_eq!(stage.game.screen, Screen::Playing);
}

#[test]
fn a_visitor_is_asked_to_sign_in_and_sent_nowhere() {
    let mut stage = visitor(&[]);
    assert!(stage.html.contains("vb-menu"));
    assert!(stage.presses().contains(&act(&Msg::Login)));
    assert!(!stage.presses().contains(&act(&Msg::Play)));
    for panel in [Panel::Help, Panel::Lore, Panel::Forge, Panel::Settings] {
        stage.press(&Msg::Open(panel));
        stage.press(&Msg::Close);
    }
    assert!(!stage.asked.iter().any(|asked| asked.path == CLOUD || asked.path == ASSIST_RUN));
}

#[test]
fn a_run_is_saved_and_goes_on() {
    let mut stage = member_at_the_menu(&[]);
    begin(&mut stage, Msg::Play);
    assert!(stage.html.contains("vb-hp"));
    assert!(stage.tracks.as_ref().is_some_and(|(_, volume)| *volume > 0.0), "music");
    play(&mut stage, 60.0, 4_000.0);
    stage.key("Escape");
    assert!(stage.html.contains("aria-modal"));
    assert_eq!(stage.tracks.as_ref().map(|t| t.1), Some(0.0));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
    stage.send(stage.game.away().unwrap());
    let wave = stage.game.game.wave;
    stage.press(&Msg::SaveQuit);
    assert!(stage.html.contains("vb-menu"));
    let kept = stage.stored[SAVE_KEY].clone();

    let mut later = member_at_the_menu(&[(SAVE_KEY, &kept)]);
    begin(&mut later, Msg::Continue);
    // As there: a loaded run begins with the wave after the one it was saved in.
    assert_eq!(later.game.game.wave, wave + 1);

    let mut cleared = member_at_the_menu(&[(SAVE_KEY, &kept)]);
    cleared.press(&Msg::ClearSave);
    assert!(!cleared.stored.contains_key(SAVE_KEY));
    assert!(!cleared.presses().contains(&act(&Msg::Continue)));
    // A save that cannot be read is thrown away.
    assert!(!visitor(&[(SAVE_KEY, "{")]).stored.contains_key(SAVE_KEY));
}

#[test]
fn a_members_run_is_asked_for_first_and_scored_at_its_end() {
    let mut stage = signed_in(&[], json!({ "saveData": null }));
    stage.press(&Msg::Play);
    assert_eq!(stage.game.screen, Screen::Menu, "the assist profile comes first");
    assert!(stage.answer(ASSIST_RUN, 200, json!({ "profile": null })));
    assert_eq!(stage.game.screen, Screen::Playing);
    die(&mut stage);
    assert!(stage.html.contains("vb-over"));
    let score = sent(&stage, SCORE).expect("a score under way");
    assert_eq!(score["username"], "Ada");
    let stats = stage.game.stats.as_ref().unwrap();
    assert_eq!(score["score"].as_f64(), Some(stats.score));
    assert_eq!(score["wave"].as_f64(), Some(f64::from(stats.wave)));
    assert_eq!(score["timeMs"].as_f64(), Some(stats.time_survived_ms));
    stage.answer(SCORE, 200, json!({ "ranked": true, "moment": { "kind": "pb", "score": 900, "previous": 100 } }));
    assert!(stage.presses().contains(&act(&Msg::Share)));
    stage.press(&Msg::Share);
    assert!(sent(&stage, "/api/moments").is_some_and(|body| body["kind"] == "arcade"));
    assert!(stage.answer("/api/moments", 200, json!({ "id": "m1", "url": "https://example.test/m1" })));
    stage.press(&Msg::CloseShare);
    stage.press(&Msg::ToMenu);
    assert!(stage.html.contains("vb-menu"));
}

#[test]
fn boss_rush_is_locked_until_the_forty_waves_are_cleared() {
    let mut locked = visitor(&[]);
    locked.send(Msg::PlayRush);
    assert_eq!(locked.game.screen, Screen::Menu);
    let mut stage = signed_in(&[(RUSH_KEY, "1")], json!({ "saveData": null }));
    stage.press(&Msg::PlayRush);
    stage.answer(ASSIST_RUN, 200, json!({}));
    die(&mut stage);
    assert!(
        sent(&stage, RUSH_SCORE)
            .is_some_and(|body| body["progress"].as_f64() == Some(0.0) && body["durationMs"].is_number())
    );
    assert!(sent(&stage, SCORE).is_none());
    assert_eq!(stage.game.earned, 0.0);
    // Quitting a rush keeps nothing to go on with.
    stage.press(&Msg::PlayRush);
    stage.answer(ASSIST_RUN, 200, json!({}));
    play(&mut stage, 60.0, 4_000.0);
    stage.key("Escape");
    stage.press(&Msg::SaveQuit);
    assert!(!stage.stored.contains_key(SAVE_KEY));
}

#[test]
fn two_saves_that_differ_wait_for_the_player() {
    let mine = Meta { cores: 5_000.0, ..Meta::default() };
    let theirs = Meta { unlocked_weapons: vec![WEAPONS[1].id.word().to_owned()], ..Meta::default() };
    let file = |meta: &Meta| serde_json::to_value(save::meta_file(meta)).unwrap();
    let kept = file(&mine).to_string();
    let mut stage = signed_in(&[(META_KEY, &kept)], json!({ "saveData": file(&theirs) }));
    assert!(stage.html.contains("vb-conflict"));
    stage.send(Msg::Play);
    assert_eq!(stage.game.screen, Screen::Menu);
    assert!(stage.stored[META_KEY] == kept && sent(&stage, CLOUD).is_none_or(|body| body.is_null()));
    stage.press(&Msg::Keep(false));
    assert!(!stage.html.contains("vb-conflict"));
    assert!(stage.game.forge.meta == theirs);
    let written = sent(&stage, CLOUD).unwrap()["saveData"].to_string();
    assert!(save::read_meta(&written) == Some(theirs));
}

/// The same eight seconds at three paces of screen.
#[test]
fn the_pace_of_the_screen_changes_nothing() {
    let at = |hz: f64| {
        let mut stage = member_at_the_menu(&[]);
        begin(&mut stage, Msg::Play);
        stage.hands.keys = vec!["KeyD".into(), "Space".into()];
        play(&mut stage, hz, 8_000.0);
        let game = &stage.game.game;
        (game.wave, game.score, game.player.x, game.player.y, game.enemies.iter().filter(|e| e.active).count())
    };
    let sixty = at(60.0);
    assert_eq!(sixty, at(120.0));
    assert_eq!(sixty, at(240.0));
}

/// Presses anything a page offers: every screen draws, and every press is one the game knows.
#[test]
fn anything_can_be_pressed_in_any_order() {
    let mut seen = BTreeSet::new();
    for part in 0..3_u32 {
        let mut state = part as i32 + 11;
        let mut random = || mulberry32(&mut state);
        let mut stage = signed_in(&[(RUSH_KEY, "1")], json!({ "saveData": null }));
        for turn in 0..700 {
            let mut presses = stage.presses();
            // These leave the page.
            presses.retain(|p| !p.contains("Renderer") && !p.contains("Login"));
            if stage.game.screen == Screen::Playing {
                play(&mut stage, 60.0, 300.0);
                if turn % 7 == 0 {
                    stage.key(["Escape", "1", "2", "Enter"][(random() * 4.0) as usize]);
                }
                if turn % 90 == 89 {
                    stage.game.game.player.hp = 1.0;
                }
                presses = stage.presses();
            }
            if !presses.is_empty() && (stage.game.screen != Screen::Playing || random() < 0.5) {
                let at = (random() * presses.len() as f64) as usize;
                stage.press_text(&presses[at]);
            }
            stage.answer(ASSIST_RUN, 200, json!({}));
            for mark in ["vb-menu", "vb-forge", "aria-modal", "vb-cards", "vb-over", "vb-range", "vb-hp"] {
                if stage.html.contains(mark) {
                    seen.insert(mark);
                }
            }
        }
    }
    assert_eq!(seen.len(), 7, "{seen:?}");
}

#[test]
fn a_finger_on_a_pad_moves_the_player() {
    let mut stage = member_at_the_menu(&[]);
    begin(&mut stage, Msg::Play);
    play(&mut stage, 60.0, 4_000.0);
    let from = stage.game.game.player.x;
    pads::down(1, "right");
    play(&mut stage, 60.0, 500.0);
    assert!(stage.game.game.player.x > from + 20.0);
    pads::up(1);
    play(&mut stage, 60.0, 500.0);
    let rest = stage.game.game.player.x;
    play(&mut stage, 60.0, 500.0);
    assert!((stage.game.game.player.x - rest).abs() < 1.0, "a lifted finger holds nothing");
}
