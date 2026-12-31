//! A match on the test map with bots, without a browser.

use source_play::client::Client;
use source_play::files::Memory;
use source_play::runtime::Runtime;
use tf2_client::settings::Settings;
use tf2_net::load::Phase;
use tf2_play::{Room, Tf2Client};

#[test]
fn a_match_runs_on_the_test_map() {
    let settings = Settings::read(None, tf2_client::Game::Tf2);
    let device = tf2_client::quality::Device { webgl2: true, pixel_ratio: 1.0, ..Default::default() };
    let runtime = Runtime::new(tf2_client::Game::Tf2, settings, &device);
    let room = Room {
        map: "koth_testmap".into(),
        players: 8,
        bots: 7,
        difficulty: 1,
        class: "soldier".into(),
        player: "Tester".into(),
    };
    let mut client = Tf2Client::over(room, runtime, Box::new(Memory::default()), None, 7);
    client.start();
    for i in 0..3600 {
        client.frame(f64::from(i) * 1000.0 / 60.0);
    }
    assert_eq!(client.phase(), Phase::Running, "{:?}", client.error());
    let hud = client.hud();
    let local = hud.local.as_ref().expect("a player");
    assert!(local.cls > 0 && local.health > 0.0 || local.respawn_in.is_some(), "{local:?}");
    assert!(hud.scoreboard.len() >= 8, "{}", hud.scoreboard.len());
}
