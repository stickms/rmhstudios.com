//! The console's server half against `traces/console.ts`, and the test of `console/sp-server.test.ts`.

mod support;

use serde_json::{Value, json};
use source_formats::math::{Vec3, vec3};
use source_sim::constants::{FL_NOTARGET, MOVETYPE_NOCLIP, MOVETYPE_WALK};
use source_sim::game::entity::{DAMAGE_NO, DAMAGE_YES};
use source_sp::assets::EmptyAssets;
use source_sp::console::{PrintLevel, RawArg, SpConsoleHooks, SpServerConsole};
use source_sp::constants::SpGame;
use source_sp::math::js_number_to_string;
use source_sp::player::Portalgun;
use source_sp::world::{SpWorld, SpWorldInit};
use std::rc::Rc;
use std::sync::Arc;
use support::game::FakeAssets;
use support::state::{canonical, hash_text, state_text};
use support::*;

#[derive(Default)]
struct Host(Vec<String>);

impl SpConsoleHooks for Host {
    fn print(&mut self, text: &str, level: PrintLevel) {
        self.0.push(format!("{}: {text}", format!("{level:?}").to_lowercase()));
    }
    fn cvar(&mut self, name: &str, value: &str) {
        self.0.push(format!("{name}={value}"));
    }
    fn change_level(&mut self, map: &str) -> bool {
        self.0.push(format!("load {map}"));
        map != "two"
    }
    fn maps(&self) -> Vec<String> {
        vec!["one".into(), "two".into()]
    }
    fn set_view_angles(&mut self, a: Vec3) {
        self.0.push(format!("angles {}", canonical(&json!({ "x": a.x, "y": a.y, "z": a.z }))));
    }
}

fn raw(v: &Value) -> RawArg {
    match v {
        Value::String(s) => RawArg::Text(s.clone()),
        Value::Bool(b) => RawArg::Bool(*b),
        _ => RawArg::Number(num(v)),
    }
}

#[test]
fn commands_do_and_say_what_the_typescript_does() {
    let f = fixture("console");
    let mut lines = 0;
    for r in list(&f["runs"]) {
        let game = SpGame::from_id(text(&r["game"])).unwrap();
        let bsp = Arc::new(build_bsp(&r["map"]));
        let make = || {
            let assets = Rc::new(FakeAssets::new(game, &f["game"]));
            SpWorld::new(SpWorldInit { seed: 5, ..SpWorldInit::new(game, "made", bsp.clone(), assets) })
        };
        let mut console = SpServerConsole::new(game);
        let mut w = make();
        console.bind(&mut w);
        for (i, l) in list(&r["lines"]).iter().enumerate() {
            if l[2] == json!(true) {
                w = make();
                console.bind(&mut w);
            }
            let mut host = Host::default();
            let args: Vec<RawArg> = list(&l[1]).iter().map(raw).collect();
            let known = console.execute(Some(&mut w), &mut host, text(&l[0]), &args);
            if l[3] == json!(true) {
                console.replicate_all(&mut host);
            }
            for _ in 0..4 {
                w.step(None);
            }
            let events = w.drain_events();
            let mut out = vec![format!(
                "{known} {} {} {}",
                js_number_to_string(console.timescale()),
                console.cheats(),
                console.value("sv_portal_placement_never_fail").unwrap_or("null")
            )];
            out.append(&mut host.0);
            out.push(state_text(&w, &events));
            let ours = out.join("\n");
            let theirs = r["texts"][i].as_str().unwrap_or("");
            let differs = ours.lines().zip(theirs.lines()).find(|(a, b)| a != b);
            assert_eq!(f64::from(hash_text(&ours)), num(&r["hashes"][i]), "line {i} {l}: {differs:#?}");
            lines += 1;
        }
    }
    println!("{lines} commands equal");
}

fn empty_world() -> SpWorld {
    let bsp = json!({ "materials": [["a", 0]], "models": [[]], "entities": [] });
    SpWorld::new(SpWorldInit::new(
        SpGame::Portal,
        "testchmb_a_00",
        Arc::new(build_bsp(&bsp)),
        Rc::new(EmptyAssets::new(SpGame::Portal)),
    ))
}

#[test]
fn the_player_is_the_host() {
    let mut host = Host::default();
    let mut c = SpServerConsole::new(SpGame::Portal);
    let mut w = empty_world();
    let word = |s: &str| RawArg::Text(s.into());
    c.bind(&mut w);
    c.execute(Some(&mut w), &mut host, "noclip", &[]);
    assert!(host.0.last().unwrap().contains("Can't use cheat command noclip"));
    c.execute(Some(&mut w), &mut host, "sv_cheats", &[word("1")]);
    assert!(host.0.contains(&"sv_cheats=1".into()));
    for toggle in ["noclip", "god", "notarget"] {
        c.execute(Some(&mut w), &mut host, toggle, &[]);
    }
    assert_eq!(w.p().mv.move_type, MOVETYPE_NOCLIP);
    assert_eq!(w[w.player].take_damage, DAMAGE_NO);
    assert_ne!(w[w.player].flags & FL_NOTARGET, 0);
    c.execute(Some(&mut w), &mut host, "impulse", &[RawArg::Number(101.0)]);
    assert_eq!(w.p().portalgun, Some(Portalgun { can_fire1: true, can_fire2: true, next_fire: 0.0 }));
    c.execute(Some(&mut w), &mut host, "setpos", &["10", "20", "30"].map(word));
    assert_eq!(w[w.player].origin, vec3(10.0, 20.0, 30.0));
    c.execute(Some(&mut w), &mut host, "host_timescale", &[word("0.5")]);
    assert_eq!(c.timescale(), 0.5);
    host.0.clear();
    c.execute(Some(&mut w), &mut host, "changelevel", &[word("one")]);
    c.execute(Some(&mut w), &mut host, "changelevel", &[word("d1_trainstation_01")]);
    assert_eq!(host.0.iter().filter(|s| s.starts_with("load")).count(), 1);
    assert!(w.checkpoint.is_none());
    c.execute(Some(&mut w), &mut host, "save", &[]);
    assert!(w.checkpoint.is_some());
    // The next level's player gets the toggles.
    let mut w = empty_world();
    c.bind(&mut w);
    assert_eq!(w.p().mv.move_type, MOVETYPE_NOCLIP);
    assert_eq!(w[w.player].take_damage, DAMAGE_NO);
    // sv_cheats 0 ends them, and the cheats' cvars go back.
    c.execute(Some(&mut w), &mut host, "sv_cheats", &[word("0")]);
    assert_eq!(w.p().mv.move_type, MOVETYPE_WALK);
    assert_eq!(w[w.player].take_damage, DAMAGE_YES);
    assert_eq!(c.timescale(), 1.0);
    assert!(!c.execute(Some(&mut w), &mut host, "not_a_command", &[]));
    assert!(c.execute(Some(&mut w), &mut host, "setpos", &[word("\0")]));
}
