//! Keelsong's screens without a browser: the whole scene is built and moved, and nothing is drawn.

use std::path::Path;

use keelsong::engine::config::Upgrade;
use keelsong::engine::world::{Action, World};
use keelsong::ui::{Keelsong, Msg, Screen};
use kit::Live;
use kit::cx::Start;
use kit::headless::{Stage, cover};

fn loaded(start: Start) -> Stage<Keelsong> {
    let mut stage = Stage::<Keelsong>::new(start);
    assert!(stage.html.contains("Raising the dunes, 0%"));
    run(&mut stage, 33);
    assert_eq!(stage.game.screen, Screen::Title);
    stage
}

fn run(stage: &mut Stage<Keelsong>, frames: u32) {
    for _ in 0..frames {
        stage.wait(16.0);
        stage.frame();
    }
}

#[test]
fn the_cover_is_what_the_page_begins_with() {
    cover::<Keelsong>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn a_player_walks_shops_and_leaves() {
    let mut stage = loaded(Start::default());
    // Nothing about a crew where there is no hub.
    assert!(!stage.html.contains("Join open crew") && stage.html.contains("Play alone"));
    stage.press(&Msg::Alone);
    run(&mut stage, 20);
    for words in ["Health", "100", "Sand is quiet", "0 / 400", "0 / 60", "Workshop", "Felted cutter", "Bell buoys: 2"] {
        assert!(stage.html.contains(words), "{words} is not in {}", stage.html);
    }
    let before = stage.game.body;
    stage.hands.keys.push("KeyW".into());
    run(&mut stage, 60);
    let moved = (stage.game.body.x - before.x).hypot(stage.game.body.z - before.z);
    assert!((3.0..6.0).contains(&moved), "{moved}");
    stage.hands.keys.clear();
    stage.hands.turned.x = 100.0;
    stage.hands.turned.finger = true;
    run(&mut stage, 1);
    stage.hands.turned.x = 0.0;
    // The bank is empty: the button is off, and the key is refused.
    assert!(!stage.presses().contains(&kit::act(&Msg::Do(Action::Buy(Upgrade::Wings)))));
    stage.key("Digit3");
    run(&mut stage, 10);
    assert!(stage.html.contains("Not enough banked salt"));
    stage.press(&Msg::Menu);
    assert!(stage.html.contains("aria-modal=\"true\"") && stage.html.contains("Walk softly, or sink"));
    stage.press(&Msg::Resume);
    stage.press(&Msg::Menu);
    stage.press(&Msg::Quit);
    assert_eq!(stage.game.screen, Screen::Title);
    run(&mut stage, 10);
}

#[test]
fn a_moth_flies() {
    let mut stage = loaded(Start::default());
    stage.press(&Msg::Alone);
    run(&mut stage, 5);
    // The nearest pad is at (14, 27).
    stage.hands.keys.push("KeyW".into());
    let mut boarded = false;
    for _ in 0..600 {
        run(&mut stage, 1);
        if stage.html.contains("Board the mothwing") {
            boarded = true;
            break;
        }
        // Looks the way it wants to go.
        let body = stage.game.body;
        let want = (14.0 - body.x).atan2(27.0 - body.z);
        stage.hands.turned.x = (stage.game.looks() - want) / 0.0045;
    }
    assert!(boarded, "never came to a moth");
    // The world hears of a step a moment after it is taken.
    stage.hands.turned.x = 0.0;
    run(&mut stage, 8);
    stage.key("KeyE");
    run(&mut stage, 10);
    assert!(stage.html.contains("Wing charge") && stage.html.contains("Take off"), "{}", stage.html);
    stage.hands.keys.push("Space".into());
    run(&mut stage, 200);
    assert!(stage.game.body.y > 25.0 && !stage.game.body.ground, "{:?}", stage.game.body);
}

#[test]
fn every_model_is_shown() {
    let mut stage = loaded(Start::default());
    stage.press(&Msg::Show(Some(keelsong::ui::scene::Exhibit::Keelback)));
    for one in keelsong::ui::scene::Exhibit::ALL {
        stage.press(&Msg::Show(Some(one)));
        run(&mut stage, 3);
    }
    assert!(stage.html.contains("Rings for twenty-six seconds"));
    stage.press(&Msg::Show(None));
    run(&mut stage, 3);
    assert_eq!(stage.game.screen, Screen::Title);
}

#[test]
fn a_crew_on_the_hub() {
    let mut stage = loaded(Start::default().hubbed());
    stage.press(&Msg::Crew { hidden: true });
    assert_eq!(stage.joined.as_deref(), Some("/socket/"));
    stage.hear(Live::Connected { again: false });
    assert_eq!(stage.emitted.pop().unwrap(), ("ks:join".into(), r#"{"code":"","name":"","hidden":true}"#.into()));
    let mut world = World::new(3);
    world.join("s1", "Ada");
    world.join("s2", "Bo");
    let snap = |world: &mut World| serde_json::to_string(&world.snapshot()).unwrap();
    let first = snap(&mut world);
    stage.hear(Live::Event("ks:join".into(), format!(r#"{{"ok":true,"id":"s1","code":"QWER","snap":{first}}}"#)));
    run(&mut stage, 20);
    assert_eq!(stage.game.screen, Screen::Play);
    assert!(stage.html.contains("QWER") && stage.html.contains("Bo"), "{}", stage.html);
    assert!(stage.emitted.iter().any(|(name, _)| name == "ks:pose"));
    stage.key("KeyB");
    assert_eq!(stage.emitted.pop().unwrap(), ("ks:act".into(), r#"{"a":"buoy"}"#.into()));
    world.leave("s2");
    stage.hear(Live::Event("ks:snap".into(), snap(&mut world)));
    run(&mut stage, 5);
    assert!(stage.html.contains("Bo left"));
    // Away and back: the seat is taken again under the same code.
    stage.hear(Live::Lost);
    assert!(stage.html.contains("Connection lost"));
    stage.hear(Live::Connected { again: true });
    assert!(stage.emitted.pop().unwrap().1.contains("QWER"));
    stage.press(&Msg::Menu);
    stage.press(&Msg::Quit);
    assert!(stage.joined.is_none() && stage.emitted.pop().unwrap().0 == "ks:leave");
}

#[test]
fn a_crew_that_is_not_there() {
    let mut stage = loaded(Start::default().hubbed());
    stage.press(&Msg::Crew { hidden: false });
    stage.hear(Live::Connected { again: false });
    stage.hear(Live::Event("ks:join".into(), r#"{"ok":false,"why":"full"}"#.into()));
    assert!(stage.html.contains("That crew is full") && stage.joined.is_none());
    stage.press(&Msg::Crew { hidden: false });
    stage.wait(9100.0);
    assert!(stage.html.contains("did not answer"));
    stage.press(&Msg::Crew { hidden: false });
    stage.hear(Live::Event("protocol:outdated".into(), "{}".into()));
    assert!(stage.html.contains("A new version is out") && stage.joined.is_none());
}

#[test]
fn a_crew_whose_world_is_gone() {
    let mut stage = loaded(Start::default().hubbed());
    let mut world = World::new(5);
    world.join("me", "Ada");
    stage.press(&Msg::Crew { hidden: false });
    stage.hear(Live::Connected { again: false });
    let snap = kit::json::write(&world.snapshot()).unwrap();
    stage.hear(Live::Event("ks:join".into(), format!(r#"{{"ok":true,"id":"me","code":"QWER","snap":{snap}}}"#)));
    assert_eq!(stage.game.screen, Screen::Play);
    // The hub was started again: it does not know the code any more.
    stage.hear(Live::Lost);
    stage.hear(Live::Connected { again: true });
    stage.hear(Live::Event("ks:join".into(), r#"{"ok":false,"why":"missing"}"#.into()));
    assert_eq!(stage.game.screen, Screen::Title);
    assert!(stage.html.contains("world has closed") && stage.joined.is_none());
}
