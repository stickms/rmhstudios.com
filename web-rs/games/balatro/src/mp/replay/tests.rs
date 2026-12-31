//! Port of `__tests__/replay/{log-store,service}.test.ts`. `chk_vectors.json` holds what `canonical-hash.ts` makes of
//! awkward numbers, strings and keys.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::super::bridge_protocol::{J2L, L2J, MatchOutcome};
use super::super::rulesets::options::default_lobby_options;
use super::super::seams::{BridgeLike, Cancel, OnL2j};
use super::super::types::*;
use super::super::value::{Record, Value};
use super::canonical_hash::*;
use super::log::*;
use super::player_feed::{feed_chunks, feed_limits};
use super::service::*;
use super::store::*;
use super::tap::{LogBatch, ReplayTap};
use crate::p2p::fake_channel::{FakeNet, FakeSched};

fn obj(json: &str) -> Record<Value> {
    Value::parse(json).and_then(|v| v.as_object().cloned()).unwrap()
}

fn ev_d(i: u64, op: ReplayOp, d: &str) -> ReplayEvent {
    ReplayEvent { i, t: (i * 10) as f64, op, d: obj(d) }
}

fn ev(i: u64, op: ReplayOp) -> ReplayEvent {
    ev_d(i, op, "{}")
}

fn range(from: u64, to: u64) -> Vec<ReplayEvent> {
    (from..to).map(|i| ev(i, ReplayOp::Play)).collect()
}

fn values(text: &str) -> Vec<Value> {
    Value::parse(text).unwrap().as_array().unwrap().to_vec()
}

#[test]
fn the_hash_is_the_typescripts() {
    let v = Value::parse(include_str!("chk_vectors.json")).unwrap();
    let text = |k: &str| v.get(k).unwrap().as_str().unwrap().to_owned();
    let events: Vec<ReplayEvent> = values(&text("events")).iter().map(|e| event_from_value(e).unwrap()).collect();
    assert_eq!(chk_payload(&events), text("payload"));
    let chk = make_chk(&events);
    assert_eq!(chk.d.get("sha256").unwrap().as_str(), Some(text("sha").as_str()));
    assert_eq!(Some(chk.clone()), event_from_value(&Value::parse(&text("chk")).unwrap()));
    let sizes: Vec<f64> = v.get("sizes").unwrap().as_array().unwrap().iter().filter_map(Value::as_f64).collect();
    assert_eq!(events.iter().map(|e| event_size(e) as f64).collect::<Vec<_>>(), sizes);
    assert_eq!(sha256_hex(&chk_payload(&[])), text("empty"));
    let long = v.get("long").unwrap().as_array().unwrap();
    for (n, want) in [55, 56, 63, 64, 65, 1000].into_iter().zip(long) {
        assert_eq!(sha256_hex(&"é".repeat(n)), want.as_str().unwrap());
    }
}

#[test]
fn canonical_json_and_verification() {
    assert_eq!(
        canonical_json(&Value::parse(r#"{"b":1,"a":{"d":[3,{"y":1,"x":2}],"c":null}}"#).unwrap()),
        r#"{"a":{"c":null,"d":[3,{"x":2,"y":1}]},"b":1}"#
    );
    assert_eq!(sha256_hex("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_eq!(sha256_hex(""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    let mut events = range(0, 5);
    events.push(ev_d(5, ReplayOp::End, r#"{"result":"win"}"#));
    let chk = make_chk(&events);
    assert_eq!((chk.i, chk.d.get("n").and_then(Value::as_f64)), (6, Some(6.0)));
    let mut all = events.clone();
    all.push(chk.clone());
    assert_eq!(verify_chk(&all), ChkVerdict::Ok);
    let mut tampered = all.clone();
    tampered[2].d = obj(r#"{"cards":[]}"#);
    assert_eq!(verify_chk(&tampered), ChkVerdict::Mismatch);
    assert_eq!(verify_chk(&events), ChkVerdict::Missing);
    assert_eq!(verify_chk(&all[1..]), ChkVerdict::Mismatch);
}

#[test]
fn a_log_files_by_index() {
    let mut log = PlayerLog::new("a");
    let r = log.add(&[ev(2, ReplayOp::Play), ev(0, ReplayOp::Play)]);
    assert_eq!((r.added, r.duplicate, r.dropped), (2, 0, 0));
    assert_eq!(log.contiguous, 1);
    let r = log.add(&[ev(1, ReplayOp::Play), ev(2, ReplayOp::Play), ev(0, ReplayOp::Play)]);
    assert_eq!((r.added, r.duplicate), (1, 2));
    assert_eq!((log.contiguous, log.count), (3, 3));
    assert_eq!(log.events_from(1).iter().map(|e| e.i).collect::<Vec<_>>(), [1, 2]);

    let bad = values(
        r#"[null,1,"x",{"i":-1,"t":0,"op":"play","d":{}},{"i":0.5,"t":0,"op":"play","d":{}},
        {"i":0,"t":0,"op":"nope","d":{}},{"i":0,"t":-1,"op":"play","d":{}},{"i":0,"t":0,"op":"play","d":[]},
        {"i":0,"t":1e999,"op":"play","d":{}}]"#,
    );
    let mut log = PlayerLog::new("a");
    assert_eq!(log.add_values(&bad).dropped as usize, bad.len());
    assert_eq!(log.contiguous, 0);
}

#[test]
fn caps() {
    let mut log = PlayerLog::new("a");
    let batch: Vec<_> = (0..20_005).map(|i| ev(i, ReplayOp::MoneyDelta)).collect();
    let r = log.add(&batch);
    assert_eq!((r.added, r.dropped, log.truncated, log.contiguous), (20_000, 5, true, 20_000));

    let pad = format!(r#"{{"pad":"{}"}}"#, "x".repeat(10_000));
    let batch: Vec<_> = (0..200).map(|i| ev_d(i, ReplayOp::MoneyDelta, &pad)).collect();
    let mut log = PlayerLog::new("a");
    let r = log.add(&batch);
    assert!(log.bytes <= replay_limits::MAX_BYTES && r.added < 200 && r.added > 90 && log.truncated);
}

#[test]
fn a_rejoin_marker_rewinds() {
    let mount = ev_d(30, ReplayOp::Manifest, r#"{"rejoin":true,"v":2,"mount":true,"seg":30}"#);
    let mut log = PlayerLog::new("b");
    log.add(&range(0, 35));
    log.add(&[ev(50, ReplayOp::Play)]);
    let before = log.bytes;
    let r = log.add(&[mount.clone(), ev(31, ReplayOp::RunInfo)]);
    assert_eq!((r.rewound, r.added, log.contiguous, log.count), (Some(30), 2, 32, 32));
    assert!(log.get(50).is_none() && log.bytes < before);
    assert_eq!(log.bytes, log.events().iter().map(event_size).sum::<usize>());
    assert_eq!(log.add(&[ev(32, ReplayOp::Play), ev(31, ReplayOp::Play)]).duplicate, 1);
    let r = log.add(std::slice::from_ref(&mount));
    assert_eq!((r.duplicate, r.rewound), (1, None));
    assert_eq!(log.add(&[ev_d(3, ReplayOp::Manifest, r#"{"rejoin":false}"#)]).duplicate, 1);
}

#[test]
fn chunks_and_results() {
    let events: Vec<_> = (0..333)
        .map(|i| {
            let pad = "y".repeat(if i % 7 == 0 { 900 } else { 50 });
            ev_d(i, ReplayOp::MoneyDelta, &format!(r#"{{"pad":"{pad}"}}"#))
        })
        .collect();
    let chunks = chunk_events(&events);
    assert_eq!(chunks.iter().flatten().count(), 333);
    for c in &chunks {
        assert!(c.len() <= replay_limits::BATCH_EVENTS);
        assert!(c.iter().map(event_size).sum::<usize>() <= replay_limits::BATCH_BYTES);
    }
    let big = ev_d(1, ReplayOp::LobbyInfo, &format!(r#"{{"pad":"{}"}}"#, "z".repeat(20_000)));
    let chunks = chunk_events(&[ev(0, ReplayOp::Play), big, ev(2, ReplayOp::Play)]);
    assert_eq!(chunks.iter().map(Vec::len).collect::<Vec<_>>(), [1, 1, 1]);
    let feed = feed_chunks(&range(0, 3000));
    assert!(feed.iter().all(|c| c.len() <= feed_limits::EVENTS && chk_payload(c).len() < 64 * 1024));

    let end = |r: &str| result_of(Some(&ev_d(0, ReplayOp::End, &format!(r#"{{"result":"{r}"}}"#))));
    assert_eq!(end("eliminated"), Some(MatchOutcome::Lose));
    assert_eq!(end("draw"), Some(MatchOutcome::Draw));
    assert_eq!(end("cap"), None);
}

fn record(id: &str, at: f64) -> ReplayRecord {
    let logs: Record<Vec<ReplayEvent>> = [("alice", range(0, 3)), ("bob", range(0, 2))].into_iter().collect();
    ReplayRecord {
        id: id.to_owned(),
        at,
        saved_at: at + 1.0,
        kind: "match".to_owned(),
        me: "alice".to_owned(),
        queue_mode: "pvp_nemesis".to_owned(),
        ruleset: "ruleset_mp_balanced".to_owned(),
        players: vec![
            ReplayPlayer { id: "alice".into(), name: "Alice".into() },
            ReplayPlayer { id: "bob".into(), name: "Bob".into() },
        ],
        result: Some(MatchOutcome::Win),
        logs,
        truncated: None,
    }
}

fn get(store: &MemoryReplayStore, id: &str) -> Option<ReplayRecord> {
    let out = Rc::new(RefCell::new(None));
    let into = out.clone();
    store.get(id, Box::new(move |r| *into.borrow_mut() = r));
    out.take()
}

fn list(store: &MemoryReplayStore) -> Vec<ReplayListEntry> {
    let out = Rc::new(RefCell::new(Vec::new()));
    let into = out.clone();
    store.list(Box::new(move |l| *into.borrow_mut() = l));
    out.take()
}

#[test]
fn records_and_the_store() {
    let all: Vec<_> = (0..35).map(|i| record(&format!("r{i}"), 1000.0 + f64::from(i))).collect();
    assert_eq!(over_retention(&all, 30), ["r4", "r3", "r2", "r1", "r0"]);
    let value = record_to_value(&record("a", 1.0));
    assert_eq!(record_from_value(&value), Some(record("a", 1.0)));
    let keys: Vec<_> = value.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["id", "at", "savedAt", "kind", "me", "queueMode", "ruleset", "players", "result", "logs"]);
    let damaged = value.to_json().replace(r#""i":0"#, r#""i":"x""#);
    assert_eq!(record_from_value(&Value::parse(&damaged).unwrap()), None);
    assert_eq!(record_from_value(&Value::parse(r#"{"id":"a"}"#).unwrap()), None);
    assert_eq!(record_from_value(&Value::Null), None);

    let s = MemoryReplayStore::default();
    for i in 0..33 {
        s.put(record(&format!("r{i}"), 1000.0 + f64::from(i)));
    }
    assert_eq!(s.size(), 30);
    let l = list(&s);
    assert_eq!((l[0].id.as_str(), l[0].players.join(",")), ("r32", "Alice,Bob".to_owned()));
    assert!(l.iter().all(|e| e.id != "r2"));
    s.delete("r10");
    assert_eq!(get(&s, "r10"), None);
}

/* ─── The service ────────────────────────────────────────────────────────── */

#[derive(Default)]
struct Lua {
    sent: RefCell<Vec<J2L>>,
    on: RefCell<Vec<(String, OnL2j)>>,
}

impl BridgeLike for Lua {
    fn send(&self, msg: &J2L) -> i64 {
        self.sent.borrow_mut().push(msg.clone());
        1
    }
    fn on(&self, t: &str, f: OnL2j) -> Cancel {
        self.on.borrow_mut().push((t.to_owned(), f));
        Box::new(|| {})
    }
}

impl Lua {
    fn emit(&self, t: &str, m: L2J) {
        let all: Vec<OnL2j> = self.on.borrow().iter().filter(|(k, _)| k == t).map(|(_, f)| f.clone()).collect();
        for f in all {
            f(&m, 1);
        }
    }
}

#[derive(Default)]
struct NoFeed;
impl SpectateFeedLike for NoFeed {
    fn watched(&self) -> Option<&StartedMatch> {
        None
    }
    fn start(&mut self, _: &StartedMatch) {}
    fn add(&mut self, _: &str, _: &str, _: &[ReplayEvent]) {}
    fn set_pov(&mut self, _: &str) {}
    fn finished(&self) -> bool {
        false
    }
    fn logs(&self) -> Vec<(Id, Vec<ReplayEvent>)> {
        Vec::new()
    }
    fn stop(&mut self) {}
}
impl SpectateDirectoryLike for NoFeed {
    fn request(&self) {}
    fn stop(&self) {}
}

pub(crate) fn started(run_id: &str) -> StartedMatch {
    let roster = [("alice", "Alice"), ("bob", "Bob"), ("carol", "Carol")]
        .into_iter()
        .map(|(id, name)| RosterEntry {
            id: id.into(),
            name: name.into(),
            team: None,
            blind_col: 1,
            avatar_joker: "j_joker".into(),
        })
        .collect();
    StartedMatch {
        run_id: run_id.into(),
        seed: "SEEDABCD".into(),
        stake: 1,
        mp_stake: None,
        deck: "b_red".into(),
        challenge: None,
        per_player: None,
        queue_mode: QueueMode::PvpNemesis,
        shape: Shape::default(),
        ruleset: "ruleset_mp_balanced".into(),
        layers: Vec::new(),
        options: default_lobby_options(),
        resolved: ResolvedRuleset {
            key: "ruleset_mp_balanced".into(),
            layers: Vec::new(),
            multiplayer_content: true,
            banned: Vec::new(),
            banned_silent: Vec::new(),
            included: Vec::new(),
            reworked: Vec::new(),
            spectral_banned_enhancements: Vec::new(),
            stickers: Vec::new(),
            game_modifiers: Record::new(),
            starting_params: Record::new(),
            setup_hooks: Vec::new(),
            flags: ResolvedFlags {
                the_order: false,
                enemy_location_disabled: false,
                timer_display_threshold: None,
                comeback: Comeback::Default,
            },
            timer: ResolvedTimer {
                enabled: false,
                base: 0.0,
                increment: 0.0,
                forgiveness: 0,
                pvp_base: None,
                pvp_hand_increment: 0.0,
                mode: RulesetTimerMode::Default,
                pressure_plus_hand: 0.0,
                countdown: 0.0,
                mult: 1.0,
            },
        },
        roster,
        started_at: 1_762_000_000_000.0,
        host_id: "alice".into(),
        content_hash: String::new(),
    }
}

struct World {
    net: Rc<FakeNet>,
    lua: Rc<Lua>,
    store: Rc<MemoryReplayStore>,
    svc: Rc<ReplayService>,
    own: Rc<RefCell<Vec<LogBatch>>>,
    run: Rc<RefCell<Option<String>>>,
}

fn world(run: Option<&str>) -> World {
    let net = FakeNet::new();
    let lua = Rc::new(Lua::default());
    let store = Rc::new(MemoryReplayStore::default());
    let own = Rc::new(RefCell::new(Vec::new()));
    let run = Rc::new(RefCell::new(run.map(str::to_owned)));
    let (sent, current) = (own.clone(), run.clone());
    let svc = ReplayService::new(ReplayServiceDeps {
        bridge: lua.clone(),
        sched: Rc::new(FakeSched(net.clone())),
        store: store.clone(),
        me: Box::new(|| Some("alice".into())),
        current: Box::new(move || {
            current.borrow().as_deref().map(|r| CurrentMatch { started: started(r), practice: false })
        }),
        send_own: Box::new(move |d| sent.borrow_mut().push(d)),
        feed: Box::new(NoFeed),
        directory: Box::new(NoFeed),
    });
    World { net, lua, store, svc, own, run }
}

#[test]
fn catch_up_is_paced() {
    let w = world(Some("run1"));
    let bare = |n: u64| (0..n).map(|i| ev(i, ReplayOp::Play)).collect::<Vec<_>>();
    w.svc.own_batch(&bare(20_000));
    w.svc.peer_log("bob", &LogBatch { run_id: "run1".into(), batch: bare(20_000) });
    w.svc.peer_log("carol", &LogBatch { run_id: "run1".into(), batch: bare(2_000) });
    let sent = Rc::new(RefCell::new(Vec::new()));
    let into = sent.clone();
    w.svc.catch_up(
        "run1",
        Box::new(move |from, d| {
            into.borrow_mut().push((from.to_owned(), d.batch[0].i));
            assert!(d.batch.len() <= 50);
            true
        }),
    );
    assert_eq!(sent.borrow().len(), CATCHUP_BURST as usize);
    let start = w.net.now();
    w.net.advance(start + 1_000.0);
    let n = sent.borrow().len();
    assert!(n > 800 && n <= 800 + CATCHUP_PER_SEC as usize + 1);
    w.net.advance(start + 61_000.0);
    assert_eq!(sent.borrow().len(), 840);
    let alice: Vec<u64> = sent.borrow().iter().filter(|s| s.0 == "alice").map(|s| s.1).collect();
    assert!(alice.windows(2).all(|p| p[0] < p[1]));
}

#[test]
fn catch_up_stops_when_refused() {
    let w = world(Some("run1"));
    w.svc.own_batch(&range(0, 500));
    let n = Rc::new(Cell::new(0));
    let count = n.clone();
    w.svc.catch_up(
        "run1",
        Box::new(move |_, _| {
            count.set(count.get() + 1);
            count.get() < 3
        }),
    );
    assert_eq!(n.get(), 3);
    w.svc.catch_up("other", Box::new(|_, _| panic!("another run")));
    assert_eq!(w.svc.log_length("run1", "alice"), Some(500));
    assert_eq!(w.svc.log_length("other", "alice"), None);
}

#[test]
fn records_saves_and_plays_back() {
    let w = world(Some("run1"));
    let mut batch = range(0, 5);
    batch.push(ev_d(5, ReplayOp::End, r#"{"result":"win"}"#));
    w.lua.emit("log", L2J::Log { batch });
    assert_eq!(w.own.borrow().len(), 1);
    assert_eq!(get(&w.store, "run1").unwrap().logs.get("alice").unwrap().len(), 7);
    w.svc.peer_log("mallory", &LogBatch { run_id: "run1".into(), batch: range(0, 3) });
    w.svc.peer_log("bob", &LogBatch { run_id: "other".into(), batch: range(0, 3) });
    w.svc.peer_log("bob", &LogBatch { run_id: "run1".into(), batch: range(0, 4) });
    assert!(get(&w.store, "run1").unwrap().logs.get("bob").is_none());
    let now = w.net.now();
    w.net.advance(now + RESAVE_MS);
    let rec = get(&w.store, "run1").unwrap();
    assert_eq!(rec.logs.get("bob").unwrap().len(), 4);
    assert!(rec.logs.get("mallory").is_none());
    assert_eq!(rec.result, Some(MatchOutcome::Win));

    let ui = |op, id: Option<&str>| L2J::UiReplay { op, id: id.map(str::to_owned), value: None };
    w.lua.emit("ui_replay", ui(super::super::bridge_protocol::ReplayViewOp::Open, Some("run1")));
    let sent = w.lua.sent.borrow();
    assert!(matches!(sent[0], J2L::ReplayView { playing: Some(Some(ref p)), .. } if p.len == 7.0 && p.pov == "alice"));
    assert!(matches!(sent[1], J2L::ReplayFeed { ref events, .. } if events.len() == 7));
    assert_eq!(sent.len(), 2);
}

#[test]
fn a_new_match_saves_the_old_one() {
    let w = world(Some("run1"));
    w.svc.own_batch(&range(0, 3));
    *w.run.borrow_mut() = Some("run2".into());
    w.svc.own_batch(&range(0, 2));
    assert_eq!(get(&w.store, "run1").unwrap().result, None);
    w.svc.stop();
    assert_eq!(get(&w.store, "run2").unwrap().logs.get("alice").unwrap().len(), 2);

    let w = world(None);
    w.svc.own_batch(&range(0, 3));
    assert!(list(&w.store).is_empty());
}
