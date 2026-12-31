//! Loading and measuring, against the TypeScript's (`compare/load.ts`), and what the hub's list and a map's files may
//! have wrong.

mod common;

use common::compare;
use serde_json::{Value, json};
use source_sim::Vec3;
use source_sim::game::testworld::{BoxWorld, box_brush, room_brushes};
use source_sim::net::lobby::RoomAdmin;
use tf2_net::hub::{Hub, Say, list_rooms, room_admin};
use tf2_net::load::{
    CAMERA_HALF, ClientError, Fetched, File, MapLoad, MapOut, Meter, Progress, STAGES, Stage, Trouble, body_trace,
    camera_trace, is_too_far,
};
use tf2_net::signal;

fn room() -> BoxWorld {
    let v = Vec3::new;
    let mut brushes = room_brushes(1024.0, 512.0, 32.0);
    brushes.push(box_brush(v(-200.0, -300.0, 0.0), v(-100.0, -200.0, 64.0)));
    brushes.push(box_brush(v(150.0, 100.0, 0.0), v(300.0, 260.0, 16.0)));
    brushes.push(box_brush(v(300.0, -500.0, 0.0), v(420.0, -380.0, 120.0)));
    BoxWorld::new(brushes)
}

fn answer(ask: &Value) -> Value {
    let skipped: Vec<Stage> = ask["skipped"].as_array().unwrap().iter().filter_map(Stage::read).collect();
    let mut progress = Progress::new(&skipped);
    let mut meter = Meter::default();
    let room = room();
    let step = |step: &Value| {
        let num = |at: usize| step[at].as_f64().unwrap();
        let at = |at: usize| {
            Vec3::new(step[at][0].as_f64().unwrap(), step[at][1].as_f64().unwrap(), step[at][2].as_f64().unwrap())
        };
        let stage = || Stage::read(&step[1]).unwrap();
        match step[0].as_str().unwrap() {
            "begin" => progress.begin(stage(), num(2)),
            "step" => progress.step(stage(), num(2), step[3].as_f64()),
            "finish" => progress.finish(stage()),
            "frame" => {
                (0..20).for_each(|_| meter.frame(num(1)));
                meter.phase("sim", num(2));
            }
            "camera" => {
                let (end, fraction) = camera_trace(&room, at(1), at(2), CAMERA_HALF);
                return json!([end.x, end.y, end.z, fraction]);
            }
            _ => {
                let t = body_trace(&room, at(1), at(2), 4.0);
                let (e, n) = (t.end_pos, t.plane.normal);
                return json!([t.fraction, e.x, e.y, e.z, n.x, n.y, n.z, t.start_solid || t.all_solid]);
            }
        }
        let stages: Vec<Value> =
            STAGES.iter().map(|s| progress.stage(*s)).map(|s| json!([s.state.word(), s.done, s.total])).collect();
        json!([progress.fraction(), stages, meter.fps, meter.phases.first().map(|(_, ms)| ms)])
    };
    ask["steps"].as_array().unwrap().iter().map(step).collect()
}

#[test]
fn load() {
    compare("load", answer);
}

fn hashed(ending: &str) -> String {
    format!("maps/{}{ending}", "0a".repeat(32))
}

fn index() -> Vec<u8> {
    let entry = json!({ "manifest": hashed(".json"), "title": "2Fort", "mode": "ctf", "bytes": 12 });
    json!({ "v": 1, "maps": { "ctf_2fort": entry } }).to_string().into_bytes()
}

fn manifest(hulls: Value) -> Vec<u8> {
    json!({ "v": 1, "game": "tf2", "bsp": hashed(".bsp"), "hulls": hulls }).to_string().into_bytes()
}

fn failed(out: &[MapOut]) -> &ClientError {
    let [MapOut::Failed(error)] = out else { panic!("{out:?}") };
    error
}

#[test]
fn a_map_comes_in_order() {
    let mut progress = Progress::new(&[]);
    let (mut load, out) = MapLoad::start("tf2", "ctf_2fort", &mut progress);
    assert_eq!(out, [MapOut::Fetch(File::Index, "maps/index.json".into())]);
    let out = load.fetched(File::Index, Fetched::Bytes(index()), &mut progress);
    assert_eq!(out, [MapOut::Fetch(File::Manifest, hashed(".json"))]);
    assert_eq!(progress.title, "2Fort");
    let bytes = manifest(hashed(".hulls.bin").into());
    let out = load.fetched(File::Manifest, Fetched::Bytes(bytes.clone()), &mut progress);
    let wanted = [
        MapOut::Manifest(bytes),
        MapOut::Fetch(File::Bsp, hashed(".bsp")),
        MapOut::Fetch(File::Hulls, hashed(".hulls.bin")),
    ];
    assert_eq!(out, wanted);
    load.arriving(50.0, 100.0, &mut progress);
    assert_eq!(progress.stage(Stage::Map).done, 2.5);
    assert_eq!(load.fetched(File::Hulls, Fetched::Bytes(vec![1]), &mut progress), []);
    let out = load.fetched(File::Bsp, Fetched::Bytes(vec![2]), &mut progress);
    assert_eq!(out, [MapOut::Ready { bsp: vec![2], hulls: Some(vec![1]) }]);
    // What was not asked for is nobody's.
    assert_eq!(load.fetched(File::Bsp, Fetched::Bytes(vec![3]), &mut progress), []);
}

#[test]
fn a_map_that_is_not_there() {
    let start = |map| {
        let mut progress = Progress::new(&[]);
        let (load, _) = MapLoad::start("tf2", map, &mut progress);
        (load, progress)
    };
    let (mut load, mut p) = start("cp_nowhere");
    let out = load.fetched(File::Index, Fetched::Bytes(index()), &mut p);
    assert_eq!((failed(&out).code, failed(&out).retryable), (Trouble::MapMissing, false));
    let (mut load, mut p) = start("ctf_2fort");
    let out = load.fetched(File::Index, Fetched::Status(503), &mut p);
    assert_eq!((failed(&out).code, failed(&out).retryable), (Trouble::Network, true));
    let (mut load, mut p) = start("ctf_2fort");
    let out = load.fetched(File::Index, Fetched::Status(404), &mut p);
    assert_eq!(failed(&out).code, Trouble::MapMissing);
    let bad = String::from_utf8(index()).unwrap().replace("maps/0a", "../../0a");
    let (mut load, mut p) = start("ctf_2fort");
    let out = load.fetched(File::Index, Fetched::Bytes(bad.into_bytes()), &mut p);
    assert_eq!(failed(&out).code, Trouble::MapFailed);
    let (mut load, mut p) = start("ctf_2fort");
    load.fetched(File::Index, Fetched::Bytes(index()), &mut p);
    let out = load.fetched(File::Manifest, Fetched::Bytes(manifest(json!("https://x"))), &mut p);
    assert_eq!(failed(&out).code, Trouble::MapFailed);
    assert!(is_too_far(Vec3::new(100.0, 0.0, 0.0), 10.0, Vec3::ZERO, 80.0));
    assert!(!is_too_far(Vec3::new(100.0, 0.0, 0.0), 10.0, Vec3::ZERO, 0.0));
}

fn entry(code: &str) -> Value {
    json!({
        "code": code, "name": "Ada's", "map": "ctf_2fort", "mode": "ctf", "players": 3, "bots": 2, "maxPlayers": 12,
        "state": "running", "kind": "p2p", "host": "Ada", "passworded": true, "teamScores": [1, 2],
        "round": { "state": "running", "timeLeft": null }
    })
}

#[test]
fn the_list_of_rooms() {
    let mut hub = Hub::default();
    let page = json!({ "rooms": [entry("ABC234"), entry("nope"), 7], "total": 40, "offset": 0 });
    let Some(Say::Rooms(rooms)) = hub.on_hub("tf2:rooms", &page, 0.0) else { panic!() };
    // One that is wrong does not take the others with it.
    assert_eq!((rooms.rooms.len(), rooms.total), (1, 40.0));
    assert_eq!((rooms.rooms[0].game, rooms.rooms[0].passworded, rooms.rooms[0].locked), ("tf2", true, false));
    // An older hub answers with the rooms alone.
    let Some(Say::Rooms(rooms)) = hub.on_hub("tf2:rooms", &json!([entry("ABC234")]), 0.0) else { panic!() };
    assert_eq!((rooms.rooms.len(), rooms.total, rooms.offset), (1, 1.0, 0.0));
    assert_eq!(hub.on_hub("tf2:rooms", &json!({ "rooms": 7 }), 0.0), None);
    let many: Vec<Value> = (0..500).map(|_| entry("ABC234")).collect();
    let Some(Say::Rooms(rooms)) = hub.on_hub("tf2:rooms", &json!(many), 0.0) else { panic!() };
    assert_eq!(rooms.rooms.len(), 100);

    let mut room = entry("ABC234");
    room["roster"] = json!([{ "name": "Ada", "team": 2, "cls": 1, "score": 5, "bot": false }, null]);
    let details = json!({ "code": "ABC234", "room": room });
    let Some(Say::Details { room: Some((_, roster)), .. }) = hub.on_hub("tf2:room:details", &details, 0.0) else {
        panic!()
    };
    assert_eq!(roster.len(), 1);
    let gone = hub.on_hub("tf2:room:details", &json!({ "code": "ABC234", "room": null }), 0.0);
    assert_eq!(gone, Some(Say::Details { code: "ABC234".into(), room: None }));
}

#[test]
fn a_connection_that_comes_and_goes() {
    let mut hub = Hub::default();
    assert_eq!(hub.emit(list_rooms(0, "csgo")), None);
    let lock = |locked| room_admin(&RoomAdmin::Lock { locked });
    assert_eq!(hub.emit(lock(true)), None);
    // What is kept goes out in order, the list is asked for again by whoever wants it.
    assert_eq!(hub.connected(false), [lock(true)]);
    assert_eq!(hub.emit(signal::leave()), Some(signal::leave()));
    assert!(hub.should_reconnect());
    assert!(hub.may_relay(false, 16) && !hub.may_relay(false, 17) && hub.may_relay(true, 99));

    let ping = hub.ping(100.5, 3000.0).unwrap();
    assert_eq!(ping.data, r#"{"t":100.5}"#);
    assert_eq!(hub.on_hub("tf2:pong", &json!({ "t": 7 }), 130.0), None);
    assert_eq!(hub.on_hub("tf2:pong", &json!({ "t": 100.5, "serverTime": 1 }), 130.0), Some(Say::Trip(Some(29.5))));
    hub.ping(200.0, 3000.0).unwrap();
    assert_eq!((hub.wake_at(), hub.wake(3199.0), hub.wake(3200.0)), (Some(3200.0), vec![], vec![Say::Trip(None)]));

    hub.lost();
    assert!(hub.ping(1.0, 1.0).is_none() && !hub.may_relay(true, 0));
    for n in 0..40 {
        hub.emit(lock(n % 2 == 0));
    }
    assert_eq!(hub.connected(true).len(), 32);
    assert!(!hub.should_reconnect());
}
