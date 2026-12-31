//! The screens, pressed without a browser: a visitor, a town that is kept, a save that cannot be read, and one that
//! presses anything in any order.

use hearthworks::engine::ids::*;
use hearthworks::engine::save::{decode_world, encode_world};
use hearthworks::engine::types::Tile;
use hearthworks::play::store::Tool;
use hearthworks::ui::{DB, Dock, KEY, META_KEY, Msg, Panel, Town, UNREAD_KEY};
use kit::cx::User;
use kit::headless::Stage;
use kit::{Game, Kept, Pointer, PointerKind, Start};

fn key(name: &str) -> (&'static str, &'static str, String) {
    (DB.database, DB.store, name.to_owned())
}

fn visitor() -> Stage<Town> {
    let mut stage = Stage::new(Start::default());
    stage.wait(0.0);
    stage
}

fn member(id: &str) -> Start {
    Start::with(Some(User { id: id.into(), ..User::default() }), &[])
}

/// Plays for so long, a frame each 50 ms.
fn play(stage: &mut Stage<Town>, ms: u32) {
    for _ in 0..=ms / 50 {
        stage.frame();
        stage.wait(50.0);
    }
}

fn kept(stage: &Stage<Town>, name: &str) -> Option<Kept> {
    stage.kept.get(&key(name)).cloned()
}

fn saved_world(stage: &Stage<Town>) -> hearthworks::engine::World {
    let Some(Kept::Bytes(bytes)) = kept(stage, KEY) else { panic!("no town is kept") };
    decode_world(&bytes).unwrap_or_else(|_| panic!("the town kept cannot be read"))
}

#[test]
fn a_visitor_starts_a_town_and_it_is_kept() {
    let mut stage = Stage::<Town>::new(Start::default());
    assert!(stage.html.contains("Checking your account"));
    // Nothing starts before the device has been asked.
    stage.send(Msg::Play);
    assert!(stage.html.contains("hw-menu"));
    stage.wait(0.0);
    assert!(stage.html.contains("Start building") && stage.html.contains("Sign in to keep this town"));
    stage.press(&Msg::Play);
    assert!(!stage.html.contains("hw-menu"));
    play(&mut stage, 100);
    stage.press(&Msg::Tool(Tool::Build { building: BuildingId::Plot }));
    stage.press(&Msg::Panel(Panel::Pantry));
    assert!(stage.html.contains("Nothing yet"));
    play(&mut stage, 21_000);
    assert_eq!(saved_world(&stage).players["local"].money, 300);
    let Some(Kept::Json(meta)) = kept(&stage, META_KEY) else { panic!("no stamp") };
    let meta: serde_json::Value = serde_json::from_str(&meta).unwrap();
    assert!(meta["owner"].is_null() && meta["at"].as_f64().unwrap() > 0.0, "{meta}");
}

#[test]
fn a_kept_town_opens_and_another_members_does_not() {
    let mut rich = hearthworks::play::store::Store::default().world;
    rich.players.get_mut("local").unwrap().money = 4321;
    let bytes = encode_world(&rich).unwrap();
    let open = |start: Start, meta: Option<&str>| {
        let mut stage = Stage::<Town>::new(start);
        stage.kept.insert(key(KEY), Kept::Bytes(bytes.clone()));
        if let Some(meta) = meta {
            stage.kept.insert(key(META_KEY), Kept::Json(meta.into()));
        }
        stage.wait(0.0);
        stage
    };
    for (start, meta, mine) in [
        (Start::default(), None, true),
        (Start::default(), Some(r#"{"owner":"a","at":1}"#), true),
        (member("a"), Some(r#"{"owner":"a","at":1}"#), true),
        (member("a"), Some(r#"{"owner":null,"at":1}"#), true),
        (member("b"), Some(r#"{"owner":"a","at":1}"#), false),
    ] {
        let mut stage = open(start, meta);
        assert_eq!(stage.html.contains("Continue"), mine, "{meta:?}");
        stage.press(&Msg::Play);
        assert_eq!(stage.html.contains("4,321"), mine, "{meta:?}");
    }
    // Saved again, it is still the same town.
    let mut stage = open(member("a"), None);
    stage.press(&Msg::Play);
    stage.send(Msg::Away);
    stage.wait(0.0);
    assert_eq!(saved_world(&stage).players["local"].money, 4321);
    let Some(Kept::Json(meta)) = kept(&stage, META_KEY) else { panic!("no stamp") };
    assert!(meta.contains("\"owner\":\"a\""), "{meta}");
}

#[test]
fn a_save_that_cannot_be_read_is_put_aside_and_not_lost() {
    let mut stage = Stage::<Town>::new(Start::default());
    stage.kept.insert(key(KEY), Kept::Bytes(b"HWLD\x09{}".to_vec()));
    stage.wait(0.0);
    assert!(stage.html.contains("Start building"));
    stage.press(&Msg::Play);
    play(&mut stage, 21_000);
    assert_eq!(kept(&stage, UNREAD_KEY), Some(Kept::Bytes(b"HWLD\x09{}".to_vec())));
    saved_world(&stage);
}

#[test]
fn a_device_that_keeps_nothing_still_plays_and_can_be_left() {
    let mut stage = Stage::<Town>::new(Start::default());
    stage.no_database = true;
    stage.wait(0.0);
    stage.press(&Msg::Play);
    play(&mut stage, 21_000);
    stage.press(&Msg::MainMenu);
    stage.press(&Msg::Quit);
    stage.wait(0.0);
    assert_eq!(stage.gone.as_deref(), Some("/games"));
    assert!(stage.kept.is_empty());
}

#[test]
fn quitting_writes_the_town_before_it_leaves() {
    let mut stage = visitor();
    stage.press(&Msg::Quit);
    assert_eq!(stage.gone, None);
    stage.wait(0.0);
    assert_eq!(stage.gone.as_deref(), Some("/games"));
    saved_world(&stage);
}

#[test]
fn refusals_are_said_and_the_menu_stops_the_town() {
    let mut stage = visitor();
    stage.press(&Msg::Play);
    stage.press(&Msg::Panel(Panel::Pantry));
    stage.press(&Msg::Cook("flour".into()));
    play(&mut stage, 100);
    assert!(stage.html.contains("Build a kitchen first."), "{}", stage.html);
    play(&mut stage, 5_000);
    assert!(!stage.html.contains("Build a kitchen first."));
    stage.press(&Msg::MainMenu);
    let before = stage.game.view().into_string();
    stage.wait(30_000.0);
    stage.frame();
    assert_eq!(stage.game.view().into_string(), before);
    assert!(before.contains("Continue") && before.contains("inert"));
}

#[test]
fn keys_turn_the_view_and_walk() {
    let mut stage = visitor();
    stage.key("Enter");
    stage.key("v");
    assert!(stage.html.contains("hw-stick"));
    play(&mut stage, 2_000);
    stage.hands.keys.push("KeyW".into());
    play(&mut stage, 500);
    stage.hands.keys.clear();
    stage.send(Msg::Away);
    stage.wait(0.0);
    let me = saved_world(&stage).players["local"].clone();
    assert!(me.x != 16.0 || me.z != 16.0, "the walk was not told to the town");
    stage.key("v");
    assert!(!stage.html.contains("hw-stick"));
}

#[test]
fn anything_pressed_in_any_order_draws() {
    let mut rich = hearthworks::play::store::Store::default().world;
    let me = rich.players.get_mut("local").unwrap();
    me.money = 2_000_000;
    me.heat = 70;
    me.inventory = ItemId::ALL.iter().map(|&item| (item, 20)).collect();
    let mut stage = Stage::<Town>::new(Start::default());
    stage.kept.insert(key(KEY), Kept::Bytes(encode_world(&rich).unwrap()));
    stage.wait(0.0);
    let mut seen = std::collections::BTreeSet::new();
    let mut n: u64 = 1;
    let mut next = |most: usize| {
        n = n.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (n >> 33) as usize % most
    };
    for turn in 0..2500 {
        let mut presses = stage.presses();
        // Leaving is its own test, and the menu is not stayed on.
        presses.retain(|msg| msg != "\"Quit\"" && !msg.starts_with("{\"Hot\""));
        if presses.contains(&"\"Play\"".to_owned()) {
            stage.press(&Msg::Play);
        } else if !presses.is_empty() {
            stage.press_text(&presses[next(presses.len())]);
        }
        stage.frame();
        stage.wait(if turn % 100 == 0 { 2_000.0 } else { 50.0 });
        for mark in [
            "aria-label=\"Town\"",
            "aria-label=\"Wardrobe\"",
            "aria-label=\"Back alley\"",
            "aria-label=\"Customers\"",
            "aria-label=\"Pantry\"",
            "hw-vitals",
            "hw-stick",
            "hw-city-readout",
            "hw-toast ",
            "class=\"hw-toast\"",
            "Holster",
            "Wearing",
        ] {
            if stage.html.contains(mark) {
                seen.insert(mark);
            }
        }
    }
    assert_eq!(seen.len(), 11, "{seen:?}");
}

#[test]
fn the_dock_follows_the_tool() {
    let mut stage = visitor();
    stage.press(&Msg::Play);
    stage.press(&Msg::Dock(Dock::City));
    assert!(stage.html.contains("data-mode=\"city\""));
    stage.press(&Msg::Tool(Tool::Road));
    stage.press(&Msg::Dock(Dock::Farm));
    stage.send(Msg::Tool(Tool::Road));
    assert!(stage.html.contains("data-mode=\"city\""));
}

fn pointer(kind: PointerKind, (x, y): (f64, f64)) -> Pointer {
    let buttons = u16::from(matches!(kind, PointerKind::Down | PointerKind::Move));
    Pointer { kind, id: 1, x, y, width: 1280.0, height: 800.0, button: 0, buttons, delta: 0.0, on: true }
}

/// Where a tile is on the screen, now.
fn at(stage: &Stage<Town>, x: i64, z: i64) -> (f64, f64) {
    stage.game.on_screen(Tile { x, z }, 1280.0, 800.0).expect("the tile is in view")
}

fn click(stage: &mut Stage<Town>, x: i64, z: i64) {
    let on = at(stage, x, z);
    stage.point(pointer(PointerKind::Down, on));
    stage.point(pointer(PointerKind::Up, on));
    play(stage, 100);
}

#[test]
fn the_town_is_built_by_pressing_on_it() {
    let mut stage = visitor();
    stage.press(&Msg::Play);
    play(&mut stage, 100);
    let (trees, lots, figures) = stage.game.standing();
    assert!(trees > 0 && lots > 0 && figures == 1, "{trees} {lots} {figures}");
    stage.press(&Msg::Tool(Tool::Build { building: BuildingId::Plot }));
    click(&mut stage, 17, 17);
    assert!(stage.html.contains(">280<"), "a plot costs 20: {}", stage.html);
    assert!(stage.game.standing().1 > lots);
    stage.press(&Msg::Tool(Tool::Plant { crop: CropId::Wheat }));
    click(&mut stage, 17, 17);
    play(&mut stage, 60_000);
    stage.press(&Msg::Tool(Tool::Harvest));
    click(&mut stage, 17, 17);
    stage.press(&Msg::Panel(Panel::Pantry));
    assert!(stage.html.contains("Sell all"), "{}", stage.html);
    stage.send(Msg::Away);
    stage.wait(0.0);
    let world = saved_world(&stage);
    assert_eq!(world.buildings.len(), 1);
    assert_eq!((world.buildings[0].x, world.buildings[0].z), (17, 17));
}

#[test]
fn a_road_is_dragged_and_escape_lets_it_go() {
    let mut stage = visitor();
    stage.press(&Msg::Play);
    play(&mut stage, 100);
    stage.press(&Msg::Dock(Dock::City));
    stage.press(&Msg::Tool(Tool::Road));
    let drag = |stage: &mut Stage<Town>, escape: bool| {
        let (from, to) = (at(stage, 16, 18), at(stage, 19, 18));
        stage.point(pointer(PointerKind::Down, from));
        stage.point(pointer(PointerKind::Move, to));
        if escape {
            stage.key("Escape");
        }
        stage.point(pointer(PointerKind::Up, to));
        play(stage, 100);
        stage.send(Msg::Away);
        stage.wait(0.0);
        saved_world(stage).city.road_count
    };
    assert_eq!(drag(&mut stage, true), 0);
    assert_eq!(drag(&mut stage, false), 4);
}

#[test]
fn a_drag_pans_and_the_wheel_zooms() {
    let mut stage = visitor();
    stage.press(&Msg::Play);
    play(&mut stage, 100);
    let before = at(&stage, 16, 16);
    stage.point(pointer(PointerKind::Down, (640.0, 400.0)));
    stage.point(pointer(PointerKind::Move, (740.0, 400.0)));
    stage.point(pointer(PointerKind::Up, (740.0, 400.0)));
    play(&mut stage, 100);
    let panned = at(&stage, 16, 16);
    assert!((panned.0 - before.0 - 100.0).abs() < 2.0 && (panned.1 - before.1).abs() < 2.0, "{before:?} {panned:?}");
    let span = |stage: &Stage<Town>| at(stage, 17, 16).0 - at(stage, 16, 16).0;
    let wide = span(&stage);
    stage.point(Pointer { delta: -500.0, ..pointer(PointerKind::Wheel, (640.0, 400.0)) });
    play(&mut stage, 100);
    assert!(span(&stage) > wide * 1.5);
}
