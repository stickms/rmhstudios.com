//! The page as a player has it, without a browser and without the game's files.

use std::path::Path;

use cs_client::client::{Look, Session};
use cs_client::hud::{CsHud, Phase};
use csgo::menu::{How, Mode, Panel};
use csgo::wheel::{Act, Open, slices};
use csgo::{Csgo, Msg, hud};
use kit::Start;
use kit::cx::{Live, User};
use kit::headless::{Stage, cover};
use serde_json::json;
use source_cs::constants::CS_TEAM_CT;
use source_cs::data::WeaponTable;
use source_shell::Msg as Shell;
use std::sync::Arc;

fn member() -> Option<User> {
    Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() })
}

fn can_press(stage: &Stage<Csgo>, msg: &Msg) -> bool {
    stage.presses().contains(&kit::act(msg))
}

#[test]
fn the_cover_is_the_empty_page() {
    cover::<Csgo>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn a_match_against_bots_is_chosen_and_begins() {
    let mut stage: Stage<Csgo> = Stage::new(Start::default());
    assert!(stage.html.contains("pano-play") && stage.html.contains("Dust II"));
    stage.press(&Msg::Panel(Panel::Settings));
    assert!(stage.html.contains("pano-settings"));
    stage.press(&Msg::Panel(Panel::Play));
    stage.press(&Msg::Mode(Mode::Dm));
    stage.send(Msg::Level("hard".into()));
    stage.press(&Msg::Go);
    assert!(stage.html.contains("tf2g-play-layer") && stage.html.contains("pano-load-bar"));
    let Some(Session::Offline(room)) = &stage.game.session else { panic!("no match of one's own") };
    assert_eq!((room.mode.as_str(), room.bots, room.players, room.difficulty), ("dm", 9, 10, 2));
    stage.press(&Msg::Shell(Shell::Leave));
    assert!(!stage.html.contains("pano-load-bar"));
}

#[test]
fn hosting_and_joining_are_a_members() {
    let mut stage: Stage<Csgo> = Stage::new(Start::default());
    stage.press(&Msg::How(How::Host));
    assert!(!can_press(&stage, &Msg::Go));
    // Nor by saying it without the button.
    stage.send(Msg::Go);
    stage.send(Msg::Join("ABC234".into()));
    assert!(stage.game.session.is_none());
    stage.press(&Msg::How(How::Browse));
    stage.send(Msg::Code("abc234".into()));
    stage.send(Msg::Enter);
    assert!(stage.game.session.is_none());
}

#[test]
fn the_rooms_of_this_game_are_listed() {
    let mut stage: Stage<Csgo> = Stage::new(Start::with(member(), &[]));
    stage.press(&Msg::How(How::Browse));
    assert!(stage.html.contains("Connecting"));
    stage.hear(Live::Connected { again: false });
    let room = |code: &str, game: &str, players: i32| {
        json!({
            "code": code, "name": "Ada’s server", "game": game, "map": "de_dust2", "mode": "de", "players": players,
            "bots": 8, "maxPlayers": 10, "state": "running", "host": "Ada", "locked": false, "passworded": false
        })
    };
    let rooms = json!({ "rooms": [room("ABC234", "csgo", 2), room("XYZ567", "tf2", 2), room("FGH678", "csgo", 10)] });
    stage.hear(Live::Event("tf2:rooms".into(), rooms.to_string()));
    assert!(stage.html.contains("Hosted by Ada") && !stage.html.contains("XYZ567"));
    assert!(can_press(&stage, &Msg::Join("ABC234".into())) && !can_press(&stage, &Msg::Join("FGH678".into())));
    stage.press(&Msg::Join("ABC234".into()));
    assert!(matches!(&stage.game.session, Some(Session::Join { code, .. }) if code == "ABC234"));
    // The hub is asked for the room, and heard for it.
    assert!(stage.emitted.iter().any(|(name, data)| name == "tf2:p2p:join" && data.contains("ABC234")));
    let kicked = json!({ "code": "ABC234", "reason": "kicked" });
    stage.hear(Live::Event("tf2:p2p:closed".into(), kicked.to_string()));
    stage.frame();
    assert!(stage.html.contains("tf2g-play-layer") && !stage.html.contains("pano-load-bar"));
}

fn look(money: f64) -> Look {
    let items = concat!(env!("CARGO_MANIFEST_DIR"), "/../../crates/source-cs/tests/fixtures/weapons.json");
    let items = WeaponTable::from_json(&std::fs::read_to_string(items).unwrap()).unwrap();
    let hud = CsHud { phase: Phase::Freeze, can_buy: true, money, ..CsHud::default() };
    Look { hud: Some(hud), items: Some(Arc::new(items)), ..Look::default() }
}

#[test]
fn the_wheel_has_what_a_side_may_buy_and_dims_what_is_too_dear() {
    let mut look = look(3500.0);
    let groups = slices(&look, CS_TEAM_CT, None);
    assert_eq!(groups.len(), 6);
    let rifles = groups.iter().find(|slice| slice.name == "Rifles").unwrap().group;
    let rifles = slices(&look, CS_TEAM_CT, rifles);
    let one = |name: &str| rifles.iter().find(|slice| slice.command == name);
    assert!(one("ak47").is_none());
    assert!(!one("m4a1").unwrap().off);
    assert!(one("awp").unwrap().off);
    look.state.local = Some(Default::default());
    let html = hud::view(&Open { buy: true, ..Open::default() }, &look).into_string();
    let html = html.replace("&quot;", "\"");
    assert!(html.contains(&kit::act(&Msg::Hud(Act::Pick(1)))) && html.contains("$3,500"), "{html}");
}
