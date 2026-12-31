//! The client from the first file to the next map, on a map made up here.

mod common;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use source_play::files::{Memory, find_map};
use source_play::{Action, Client, ClientEvent, Game, HudCommand, Phase, Settings, Trouble};
use source_sim::net::lobby::Arg;
use sp_client::{Options, SaveStorage, SpClient, SpGame};
use tf2_client::input::Source;

const MAPS: [&str; 2] = ["testchmb_a_00", "testchmb_a_01"];

#[derive(Clone, Default)]
struct Kept(Rc<RefCell<HashMap<String, String>>>);

impl SaveStorage for Kept {
    fn get_item(&self, key: &str) -> Option<String> {
        self.0.borrow().get(key).cloned()
    }
    fn set_item(&mut self, key: &str, value: &str) -> bool {
        self.0.borrow_mut().insert(key.into(), value.into());
        true
    }
    fn remove_item(&mut self, key: &str) {
        self.0.borrow_mut().remove(key);
    }
}

struct Play {
    client: SpClient,
    now: f64,
    kept: Kept,
}

impl Play {
    fn new(files: HashMap<String, Vec<u8>>) -> Self {
        let kept = Kept::default();
        let mut options = Options::new(SpGame::Portal, MAPS[0], Settings::usual(Game::Portal));
        options.fetch = Box::new(Memory::new(files));
        options.storage = Some(Box::new(kept.clone()));
        let mut client = SpClient::new(options);
        client.start();
        Self { client, now: 0.0, kept }
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.now += 15.0;
            self.client.frame(self.now);
        }
    }

    fn hold(&mut self, action: Action, down: bool) {
        self.client.input().hold(Source::Key, action, down);
    }

    fn at(&self) -> source_formats::math::Vec3 {
        self.client.position().unwrap().0
    }

    fn console(&mut self, command: &str, args: &[&str]) {
        let args = args.iter().map(|arg| Arg::Str((*arg).to_owned())).collect();
        self.client.command(HudCommand::Extra { command: command.into(), args });
    }
}

#[test]
fn a_map_is_loaded_walked_through_and_left_for_the_next() {
    let mut play = Play::new(common::package("portal", MAPS, None));
    play.frames(12);
    assert_eq!(play.client.error(), None);
    assert_eq!((play.client.phase(), play.client.map()), (Phase::Running, MAPS[0]));
    assert_eq!(play.client.progress().title, find_map(Game::Portal, MAPS[0]).unwrap().title);
    assert!(play.kept.get_item("rmh:sp-game:save:portal").unwrap().contains(MAPS[0]));

    // On the floor, looking along the room, no gun yet.
    play.frames(40);
    let start = play.at();
    assert!((start.y + 300.0).abs() < 1.0 && start.z.abs() < 1.0, "{start:?}");
    assert!(!play.client.hud().portal.as_ref().unwrap().has_gun);

    // Forward, over the gun and on to the door, which is shut.
    play.hold(Action::Forward, true);
    play.frames(260);
    let door = play.at();
    assert!((door.y - 184.0).abs() < 1.0, "{door:?}");
    assert!(play.client.hud().portal.as_ref().unwrap().has_gun);

    // Paused, the world stands still.
    play.client.command(HudCommand::Pause(true));
    play.console("sv_cheats", &["1"]);
    play.frames(20);
    assert_eq!(play.at(), door);
    play.client.command(HudCommand::Pause(false));

    // The door goes up, and behind it is the next map.
    play.console("ent_fire", &["door", "Open"]);
    play.frames(420);
    assert_eq!((play.client.phase(), play.client.map()), (Phase::Running, MAPS[1]));
    assert!(play.client.events().contains(&ClientEvent::Map(MAPS[1].into())));
    let kept = play.kept.get_item("rmh:sp-game:save:portal").unwrap();
    assert!(kept.contains(MAPS[1]) && kept.contains("\"landmark\":\"way\""));
    // With what it was carried over with: the place in the room, and the gun.
    assert!(play.at().y > 400.0 && play.client.hud().portal.as_ref().unwrap().has_gun);
}

#[test]
fn a_portal_is_walked_through() {
    let mut play = Play::new(common::package("portal", MAPS, None));
    play.frames(20);
    play.console("sv_cheats", &["1"]);
    play.console("setpos", &["100", "0", "2"]);
    play.console("setang", &["0", "0"]);
    play.hold(Action::Forward, true);
    play.frames(75);
    // In at +x, out at -x and on.
    assert!(play.at().x < 0.0, "{:?}", play.at());
}

#[test]
fn what_is_not_there_is_said() {
    let mut files = common::package("portal", MAPS, None);
    files.remove("maps/index.json");
    let mut play = Play::new(files);
    play.frames(3);
    assert_eq!((play.client.phase(), play.client.error().unwrap().code), (Phase::Error, Trouble::MapMissing));
}

/// `SP_ROOM=<folder> SP_PICTURE=<file.webp>` writes the package there, for a look at it in a browser.
#[test]
fn the_room_is_written_when_it_is_asked_for() {
    let Ok(to) = std::env::var("SP_ROOM") else { return };
    let picture = std::env::var("SP_PICTURE").ok().map(|path| std::fs::read(path).unwrap());
    for (game, maps) in [("portal", MAPS), ("hl2", ["d1_trainstation_01", "d1_trainstation_02"])] {
        for (path, bytes) in common::package(game, maps, picture.clone()) {
            let path = std::path::Path::new(&to).join(format!("{game}-game")).join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
    }
}
