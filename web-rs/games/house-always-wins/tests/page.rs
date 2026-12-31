//! The game as a player has it: pages, presses and keys, without a browser.

use std::collections::BTreeSet;
use std::path::Path;

use house_always_wins::engine::cloud::{MAIN_KEY, META_KEY, NGPLUS_KEY, PATH, STAMP_KEY};
use house_always_wins::engine::sim::Scene;
use house_always_wins::ui::{Haw, Msg, Status};
use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::{Game, Start};
use serde_json::{Value, json};

const PAGE: &str = "/house-always-wins";

fn visitor(kept: &[(&str, &str)]) -> Stage<Haw> {
    Stage::new(Start::with(None, kept))
}

fn member(kept: &[(&str, &str)]) -> Stage<Haw> {
    let user = User { id: "u1".into(), name: Some("Ada".into()), ..User::default() };
    Stage::new(Start::with(Some(user), kept))
}

fn run(stage: &mut Stage<Haw>, ms: f64) {
    for _ in 0..(ms / 20.0).ceil() as usize {
        stage.wait(20.0);
        stage.frame();
    }
}

fn tap(stage: &mut Stage<Haw>, code: &str) {
    stage.send(Msg::Tap(code.into()));
    run(stage, 20.0);
}

/// Stands the player at a tile and lets the room settle.
fn stand(stage: &mut Stage<Haw>, col: f64, row: f64) {
    let player = &mut stage.game.sim_mut().world.player;
    (player.x, player.y, player.vx, player.vy) = (col * 16.0 + 3.0, row * 16.0 + 18.0, 0.0, 0.0);
    run(stage, 600.0);
}

/// A slot as zustand writes it.
fn slot(over: Value) -> String {
    let mut state = json!({
        "debt": 0, "chips": 0, "keys": 0,
        "abilities": { "doubleJump": false, "dash": false, "wallGrip": false },
        "flags": {}, "introSeen": true, "checkpointRoom": "lobby", "checkpointId": "spawn", "deaths": 0,
        "visitedRooms": { "lobby": true }
    });
    for (key, value) in over.as_object().unwrap() {
        state[key] = value.clone();
    }
    json!({ "state": state, "version": 2 }).to_string()
}

fn stored(stage: &Stage<Haw>, key: &str) -> Value {
    stage.stored.get(key).map_or(Value::Null, |text| serde_json::from_str(text).unwrap())
}

fn posts(stage: &Stage<Haw>) -> Vec<Value> {
    stage.asked.iter().filter(|a| a.method == "POST" && a.path == PATH).map(|a| a.sent()).collect()
}

#[test]
fn the_cover_is_the_table_before_anything_is_on_it() {
    cover::<Haw>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn a_visitor_plays_through_the_opening_and_saves_on_the_device_alone() {
    let mut stage = visitor(&[]);
    assert!(stage.html.contains(">Play<") && !stage.html.contains(">New game<"));
    stage.press(&Msg::Help(true));
    assert!(stage.html.contains("How to play") && stage.html.contains("inert"));
    stage.key("Escape");
    assert!(!stage.html.contains("haw-panel"));

    stage.press(&Msg::Play);
    assert_eq!(stage.game.sim().scene, Some(Scene::Intro));
    assert_eq!(stored(&stage, MAIN_KEY)["state"]["introSeen"], true);
    assert_eq!(stage.game.track, "intro");
    // Too soon to call the coin, then call it, then go in.
    tap(&mut stage, "Space");
    run(&mut stage, 1200.0);
    tap(&mut stage, "Space");
    run(&mut stage, 1400.0);
    tap(&mut stage, "Space");
    run(&mut stage, 1800.0);
    assert_eq!(stage.game.sim().scene, Some(Scene::World));
    assert!(stage.html.contains("The Lobby") && stage.html.contains("Find the Dealer"));
    assert_eq!(stage.game.track, "lobby");

    // Running: the keys that are held.
    let from = stage.game.sim().world.player.x;
    stage.hands.keys = vec!["KeyD".into()];
    run(&mut stage, 300.0);
    stage.hands.keys.clear();
    assert!(stage.game.sim().world.player.x > from + 20.0);

    // The Dealer: three lines with E, then a choice, taken once.
    stand(&mut stage, 16.0, 12.0);
    assert!(stage.html.contains("Press E — talk to the Dealer") && stage.html.contains("Tap Use — talk to the Dealer"));
    tap(&mut stage, "KeyE");
    assert!(stage.html.contains("Heads you wake"));
    tap(&mut stage, "KeyE");
    stage.press(&Msg::Continue);
    run(&mut stage, 40.0);
    tap(&mut stage, "KeyE");
    assert!(stage.html.contains("▸ What do I owe, exactly?"));
    tap(&mut stage, "ArrowDown");
    tap(&mut stage, "ArrowDown");
    assert!(stage.html.contains("▸ I&#39;ll find the keys.") || stage.html.contains("▸ I'll find the keys."));
    stage.press(&Msg::Choose("dealer:start".into()));
    stage.send(Msg::Choose("dealer:start".into()));
    assert!(!stage.html.contains("haw-ask") && stage.game.sim().world.active_dialogue.is_none());
    assert_eq!(stored(&stage, MAIN_KEY)["state"]["flags"]["talkedDealer"], true);
    assert!(!stage.sounds.is_empty());

    // A save point: kept on the device, stamped as nobody's, and not a request.
    run(&mut stage, 500.0);
    stand(&mut stage, 9.0, 12.0);
    tap(&mut stage, "KeyE");
    assert!(stage.html.contains("Progress saved."));
    assert_eq!(stored(&stage, MAIN_KEY)["state"]["checkpointId"], "lobbySave");
    assert_eq!(stored(&stage, STAMP_KEY)["owner"], Value::Null);
    assert!(stage.asked.is_empty(), "a visitor asks nothing");
    run(&mut stage, 2400.0);
    assert!(!stage.html.contains("Progress saved."), "a toast goes");

    // The pause menu, and back.
    stage.key("KeyM");
    assert!(stage.html.contains("Paused") && stage.html.contains("Abandon Run"));
    let x = stage.game.sim().world.time;
    run(&mut stage, 300.0);
    assert_eq!(stage.game.sim().world.time, x, "the world waits");
    stage.send(Msg::SoundVolume("0.2".into()));
    assert_eq!(stage.stored["haw-sfx-vol"], "0.2");
    stage.press(&Msg::Music);
    assert_eq!(stage.stored["haw-music-muted"], "1");
    stage.key("KeyM");
    assert!(!stage.html.contains("Abandon Run"));
    stage.key("KeyM");
    stage.press(&Msg::MainMenu);
    assert!(stage.html.contains(">Continue<") && stage.html.contains("Saved on this device"));
    stage.press(&Msg::Play);
    assert_eq!(stage.game.sim().scene, Some(Scene::World));
}

#[test]
fn a_member_and_the_account() {
    let mut stage = member(&[]);
    assert!(stage.html.contains("Loading") && stage.asked.len() == 1);
    stage.send(Msg::Play);
    assert!(stage.html.contains("Loading"), "not before the save is known");
    assert!(stage.answer(PATH, 200, json!({ "saveData": null, "updatedAt": null })));
    assert!(stage.html.contains(">Play<") && stage.html.contains(">Ada<"));

    stage.press(&Msg::Play);
    run(&mut stage, 1200.0);
    tap(&mut stage, "Space");
    run(&mut stage, 1400.0);
    tap(&mut stage, "Space");
    run(&mut stage, 1800.0);
    // The first room goes to the account, expecting no row.
    let sent = posts(&stage);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["expectedUpdatedAt"], Value::Null);
    assert_eq!(sent[0]["saveData"]["main"]["version"], 2);
    assert_eq!(sent[0]["saveData"]["resets"], 0);
    assert!(stage.answer(PATH, 200, json!({ "success": true, "updatedAt": "2026-01-02T03:04:05.000Z" })));
    assert_eq!(stage.game.status(), Status::Account);
    assert_eq!(stored(&stage, STAMP_KEY)["owner"], "u1");

    // Leaving sends what changed, once.
    stage.send(Msg::Away);
    stage.send(Msg::Away);
    assert_eq!(posts(&stage).len(), 0, "nothing changed");
    // Looking away paused it.
    stand_paused_save(&mut stage);
    let sent = posts(&stage);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["expectedUpdatedAt"], "2026-01-02T03:04:05.000Z");
    stage.send(Msg::Away);
    stage.send(Msg::Away);
    assert_eq!(posts(&stage).len(), 1, "the same run is not sent twice");

    // Another device saved: nothing more is written, and the menu reads both again.
    assert!(stage.answer(
        PATH,
        409,
        json!({ "error": "Save changed elsewhere", "updatedAt": "2026-02-01T00:00:00.000Z" })
    ));
    stage.press(&Msg::MainMenu);
    assert_eq!(stage.gone.as_deref(), Some(PAGE));
}

/// From the pause menu: back in, and a save point, which always writes.
fn stand_paused_save(stage: &mut Stage<Haw>) {
    stage.press(&Msg::Pause(false));
    stand(stage, 9.0, 12.0);
    tap(stage, "KeyE");
}

#[test]
fn two_runs_that_each_moved_on_are_asked_about() {
    let local = slot(json!({ "chips": 8, "visitedRooms": { "lobby": true, "vault": true } }));
    let mut stage = member(&[(MAIN_KEY, &local), (STAMP_KEY, r#"{"owner":"u1","at":5,"resets":0}"#)]);
    let theirs = json!({ "main": serde_json::from_str::<Value>(&slot(json!({ "keys": 2, "chips": 40 }))).unwrap(),
        "ngplus": null, "meta": null, "savedAt": 9, "resets": 0 });
    stage.answer(PATH, 200, json!({ "saveData": theirs, "updatedAt": "2026-01-02T03:04:05.000Z" }));
    assert!(stage.html.contains("You have two saves") && stage.html.contains("Rooms visited: 2"));
    // It cannot be dismissed.
    stage.key("Escape");
    assert!(stage.html.contains("You have two saves"));
    assert_eq!(stage.stored[MAIN_KEY], local, "nothing is written before the choice");
    assert!(posts(&stage).is_empty());

    stage.press(&Msg::Keep(true));
    stage.send(Msg::Keep(false));
    assert_eq!(stored(&stage, MAIN_KEY)["state"]["chips"], 40);
    assert_eq!(stage.game.run().keys, 2.0);
    let sent = posts(&stage);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["expectedUpdatedAt"], "2026-01-02T03:04:05.000Z");
}

#[test]
fn the_accounts_run_is_adopted_and_anothers_is_not_taken() {
    let theirs = json!({ "main": serde_json::from_str::<Value>(&slot(json!({ "keys": 1 }))).unwrap(),
        "meta": null, "savedAt": 9, "resets": 0 });
    // Another account's run on this browser is neither offered nor sent.
    let other = slot(json!({ "keys": 3, "chips": 999 }));
    let kept = [(MAIN_KEY, other.as_str()), (STAMP_KEY, r#"{"owner":"u2","at":5}"#)];
    let mut stage = member(&kept);
    stage.answer(PATH, 200, json!({ "saveData": theirs, "updatedAt": "2026-01-02T03:04:05.000Z" }));
    assert_eq!(stage.game.run().keys, 1.0);
    assert!(posts(&stage).is_empty());

    let mut stage = member(&kept);
    stage.answer(PATH, 200, json!({ "saveData": null, "updatedAt": null }));
    assert!(stage.game.run().chips == 0.0 && !stage.stored.contains_key(MAIN_KEY));

    // What the account holds and this build cannot read is left alone.
    let mine = slot(json!({ "keys": 2 }));
    let mut stage = member(&[(MAIN_KEY, &mine)]);
    stage.answer(PATH, 200, json!({ "saveData": { "main": { "state": 7 } }, "updatedAt": "2026-01-02T03:04:05.000Z" }));
    stage.send(Msg::Away);
    assert!(posts(&stage).is_empty());

    // The account was not reached: nothing is written over what was not seen.
    let mut stage = member(&[(MAIN_KEY, &mine)]);
    stage.answer(PATH, 500, json!({}));
    stage.answer(PATH, 500, json!({}));
    stage.send(Msg::Away);
    assert!(posts(&stage).is_empty());
}

#[test]
fn a_new_run_outranks_the_one_it_replaced() {
    let mine = slot(json!({ "keys": 2, "chips": 30 }));
    let mut stage = member(&[(MAIN_KEY, &mine), (STAMP_KEY, r#"{"owner":"u1","at":5,"resets":1}"#)]);
    stage.answer(PATH, 200, json!({ "saveData": null, "updatedAt": null }));
    // Brought up to the account.
    assert_eq!(posts(&stage).len(), 1);
    stage.answer(PATH, 200, json!({ "success": true, "updatedAt": "2026-01-02T03:04:05.000Z" }));
    stage.press(&Msg::NewRun);
    assert!(stage.html.contains("Abandon this run?") && stage.html.contains("on every device"));
    stage.key("Escape");
    assert!(!stage.html.contains("Abandon this run?") && stage.game.run().keys == 2.0);
    stage.press(&Msg::NewRun);
    stage.press(&Msg::Sure(true));
    stage.send(Msg::Sure(true));
    stage.send(Msg::Play);
    let sent = posts(&stage);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["saveData"]["resets"], 2);
    assert_eq!(sent[0]["saveData"]["main"]["state"]["keys"], 0);
    assert!(stage.gone.is_none(), "it waits for the account");
    stage.answer(PATH, 200, json!({ "success": true, "updatedAt": "2026-01-03T03:04:05.000Z" }));
    assert_eq!(stage.gone.as_deref(), Some(PAGE));
}

#[test]
fn a_hand_of_poker_is_settled_once() {
    let mine = slot(json!({ "debt": 30, "chips": 20, "checkpointRoom": "pokerHall", "checkpointId": "fromLobby" }));
    let mut stage = visitor(&[(MAIN_KEY, &mine)]);
    stage.press(&Msg::Play);
    let player = &mut stage.game.sim_mut().world.player;
    (player.x, player.y) = (16.0 * 16.0 + 3.0, 19.0 * 16.0 + 2.0);
    run(&mut stage, 500.0);
    tap(&mut stage, "KeyE");
    assert!(stage.html.contains("Marlow&#39;s Table") || stage.html.contains("Marlow's Table"));
    stage.send(Msg::Draw);
    stage.key("Digit3");
    let before = (stage.game.run().debt, stage.game.run().chips);
    assert!(stage.html.contains("Draw &amp; Show"));
    stage.press(&Msg::Hold(0));
    stage.key("Digit2");
    stage.send(Msg::Deal(0));
    stage.key("Enter");
    let after = (stage.game.run().debt, stage.game.run().chips);
    // What is owed less what is held moves by the stake, or not at all.
    let moved = (after.1 - after.0) - (before.1 - before.0);
    assert!(moved.abs() == 50.0 || moved == 0.0, "{before:?} {after:?}");
    stage.send(Msg::Draw);
    assert_eq!((stage.game.run().debt, stage.game.run().chips), after, "a second press settles nothing");
    assert_eq!(stored(&stage, MAIN_KEY)["state"]["chips"], after.1);
    stage.key("Enter");
    assert!(stage.html.contains("Stake 10"));
    stage.key("Escape");
    assert!(!stage.html.contains("Five-Card Draw"));
}

#[test]
fn the_house_is_faced_and_a_clear_offers_new_game_plus() {
    let mine = slot(json!({ "keys": 3, "chips": 50, "debt": 20, "flags": { "talkedDealer": true },
        "checkpointRoom": "vault", "checkpointId": "vaultSave" }));
    let mut stage = visitor(&[(MAIN_KEY, &mine)]);
    stage.press(&Msg::Play);
    stand(&mut stage, 16.0, 12.0);
    tap(&mut stage, "KeyE");
    tap(&mut stage, "KeyE");
    tap(&mut stage, "KeyE");
    assert!(stage.html.contains("Pay the debt in full (20 chips) and leave."));
    stage.press(&Msg::Choose("house:pay".into()));
    stage.send(Msg::Choose("house:gamble".into()));
    assert!(stage.html.contains("PAID IN FULL") && stage.html.contains("New Game+"));
    assert_eq!((stage.game.run().chips, stage.game.run().debt), (30.0, 0.0));
    assert_eq!(stored(&stage, META_KEY)["cleared"], true);
    stage.press(&Msg::NewGamePlus);
    assert_eq!(stored(&stage, META_KEY)["slot"], "ngplus");
    assert_eq!(stored(&stage, META_KEY)["cycles"], 1);
    assert_eq!(stage.gone.as_deref(), Some(PAGE));

    // The next page load plays the other slot, with its rule shown, and can go back.
    let meta = stage.stored[META_KEY].clone();
    let mut stage = visitor(&[(MAIN_KEY, &mine), (META_KEY, &meta)]);
    assert!(stage.html.contains(">Play<"), "the New Game+ slot is empty");
    stage.press(&Msg::Play);
    run(&mut stage, 1200.0);
    tap(&mut stage, "Space");
    run(&mut stage, 1400.0);
    tap(&mut stage, "Space");
    run(&mut stage, 1800.0);
    assert!(stage.html.contains("NEW GAME+ 1"));
    assert!(stored(&stage, NGPLUS_KEY)["state"]["visitedRooms"]["lobby"] == true);
    assert_eq!(stored(&stage, MAIN_KEY)["state"]["keys"], 3);
    stage.key("KeyM");
    stage.press(&Msg::SwitchSlot);
    assert_eq!(stored(&stage, META_KEY)["slot"], "main");

    // Spin again throws the run away.
    let mut stage = visitor(&[(MAIN_KEY, &mine)]);
    stage.press(&Msg::Play);
    stand(&mut stage, 16.0, 12.0);
    for _ in 0..3 {
        tap(&mut stage, "KeyE");
    }
    tap(&mut stage, "ArrowDown");
    tap(&mut stage, "ArrowDown");
    tap(&mut stage, "KeyE");
    assert!(stage.html.contains("WALK AWAY"));
    stage.press(&Msg::SpinAgain);
    assert_eq!(stored(&stage, MAIN_KEY)["state"]["keys"], 0);
    assert_eq!(stored(&stage, STAMP_KEY)["resets"], 1);
}

#[test]
fn a_slot_that_cannot_be_read_is_kept_aside() {
    let mut stage = visitor(&[(MAIN_KEY, "{\"not\":")]);
    stage.press(&Msg::Play);
    assert_eq!(stage.stored["haw-save-v2::unreadable"], "{\"not\":");
}

/// Presses anything in any order, and names each screen it must have seen.
#[test]
fn anything_pressed_in_any_order() {
    let mut seen = BTreeSet::new();
    let screens = [
        ("menu", "haw-menu"),
        ("help", "haw-panel"),
        ("world", "data-key=\"hud\""),
        ("dialogue", "data-key=\"dialog\""),
        ("pause", "Abandon Run"),
        ("ask", "haw-ask"),
        ("poker", "Five-Card Draw"),
        ("ending", "RUN COMPLETE"),
    ];
    for seed in 0..48 {
        let mut dice = seed;
        let mut pick = |n: usize| (mulberry32(&mut dice) * n as f64) as usize;
        let room = [("lobby", "spawn"), ("pokerHall", "fromLobby"), ("vault", "vaultSave"), ("slotVault", "fromLobby")]
            [seed as usize % 4];
        let mine = slot(json!({ "keys": 3, "chips": 60, "debt": 20, "checkpointRoom": room.0, "checkpointId": room.1,
            "flags": { "talkedDealer": seed % 3 == 0 } }));
        let mut stage = visitor(&[(MAIN_KEY, &mine)]);
        for _ in 0..500 {
            match pick(8) {
                0 => {
                    let presses = stage.presses();
                    if !presses.is_empty() {
                        let press = presses[pick(presses.len())].clone();
                        stage.press_text(&press);
                    }
                }
                1 => tap(&mut stage, ["KeyE", "Space", "ArrowUp", "ArrowDown", "Enter", "KeyJ"][pick(6)]),
                2 => stage.key(["KeyM", "Escape", "Digit1", "Digit2", "Enter", "Space"][pick(6)]),
                3 => {
                    let spots: Vec<(f64, f64)> = {
                        let world = &stage.game.sim().world;
                        let room = world.room();
                        let npcs = room.npcs.0.iter().map(|n| (n.col, n.row + 1.0));
                        npcs.chain(world.ents.iter().map(|e| (e.col, e.row))).collect()
                    };
                    if !spots.is_empty() {
                        let (col, row) = spots[pick(spots.len())];
                        let player = &mut stage.game.sim_mut().world.player;
                        (player.x, player.y, player.vy) = (col * 16.0 + 3.0, row * 16.0 + 2.0, 0.0);
                        run(&mut stage, 500.0);
                        tap(&mut stage, "KeyE");
                    }
                }
                4 => {
                    stage.hands.keys = vec![["KeyA", "KeyD", "Space"][pick(3)].into()];
                    run(&mut stage, 200.0);
                    stage.hands.keys.clear();
                }
                _ => run(&mut stage, 100.0),
            }
            for (name, mark) in screens {
                if stage.html.contains(mark) {
                    seen.insert(name);
                }
            }
            if stage.gone.take().is_some() {
                break;
            }
        }
    }
    let all: BTreeSet<&str> = screens.iter().map(|(name, _)| *name).collect();
    assert_eq!(seen, all);
    let _ = Haw::ID;
}
