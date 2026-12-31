//! The frozen contracts, over the fixtures the TypeScript and Lua tests read (`engine/mp/__fixtures__`): what
//! `contracts.test.ts`, `wire-codec.test.ts`, `bridge-codec.test.ts` and `bridge.test.ts` hold the other client to.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use balatro::mp::bridge::{Mailbox, MailboxDrop, MailboxFs, MailboxHooks, MailboxOptions};
use balatro::mp::bridge_codec::{encode_js_line, encode_js_value, parse_j2l, parse_l2j, parse_lua_batch};
use balatro::mp::bridge_protocol::{J2L, L2J, limits, paths};
use balatro::mp::rng::Rng;
use balatro::mp::schema::{self, check};
use balatro::mp::seams::{Cancel, Scheduler};
use balatro::mp::types::*;
use balatro::mp::value::{Record, Value, from_value, to_value};
use balatro::mp::wire::{self, encode_envelope};
use balatro::mp::wire_codec::{self, decode_envelope, validate_envelope};
use balatro::net::events::{self, parse_s2c};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../features/balatro/engine/mp/__fixtures__/");

fn read(name: &str) -> Value {
    Value::parse(&std::fs::read_to_string([DIR, name].concat()).unwrap()).unwrap()
}

/// `{ "$ref": name }` is `types.json`'s `objects.name`.
fn resolve(v: &Value, objects: &Value) -> Value {
    match v {
        Value::Arr(items) => Value::Arr(items.iter().map(|v| resolve(v, objects)).collect()),
        Value::Obj(o) => match o.get("$ref").and_then(Value::as_str) {
            Some(name) if o.len() == 1 => resolve(objects.get(name).expect(name), objects),
            _ => Value::Obj(o.iter().map(|(k, v)| (k.clone(), resolve(v, objects))).collect()),
        },
        _ => v.clone(),
    }
}

fn fixture(name: &str) -> Value {
    let types = read("types.json");
    resolve(&read(name), types.get("objects").unwrap())
}

fn entries(v: &Value) -> impl Iterator<Item = (&String, &Value)> {
    v.as_object().unwrap().iter()
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).unwrap_or_else(|| panic!("no {key}"))
}

fn why(bad: &Value) -> &str {
    bad.get("why").and_then(Value::as_str).unwrap_or("")
}

fn obj<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    Value::Obj(pairs.into_iter().collect())
}

fn text(s: &str) -> Value {
    Value::Str(s.to_owned())
}

/// Small changes of a valid value: each field dropped, nulled, retyped or pushed to an edge.
fn mutations(v: &Value, depth: u32) -> Vec<Value> {
    let mut out = Vec::new();
    if depth > 3 {
        return out;
    }
    match v {
        Value::Arr(items) => {
            out.push(Value::Arr(vec![]));
            out.push(Value::Arr([items.clone(), items.clone()].concat()));
            if let Some(first) = items.first() {
                for m in mutations(first, depth + 1) {
                    out.push(Value::Arr([vec![m], items[1..].to_vec()].concat()));
                }
            }
        }
        Value::Obj(o) => {
            let with = |key: &str, value: Value| {
                let mut o = o.clone();
                o.insert(key, value);
                Value::Obj(o)
            };
            out.push(Value::Arr(vec![v.clone()]));
            out.push(with("__extra", Value::Num(1.0)));
            for (key, value) in o.iter() {
                let mut less = o.clone();
                less.remove(key);
                out.push(Value::Obj(less));
                for put in [
                    Value::Null,
                    text(&"x".repeat(600)),
                    text("x"),
                    Value::Num(-1.5),
                    Value::Num(-1.0),
                    Value::Num(0.0),
                    Value::Num(9_007_199_254_740_991.0),
                    Value::Num(1e300),
                    Value::Bool(true),
                    Value::Obj(Record::new()),
                ] {
                    out.push(with(key, put));
                }
                out.extend(mutations(value, depth + 1).into_iter().map(|m| with(key, m)));
            }
        }
        _ => {}
    }
    out
}

/// Lua has no `nil`, so for these `null` and absent are one.
fn without_nullish(v: &Value) -> Value {
    match v {
        Value::Obj(o) => Value::Obj(
            o.iter()
                .filter(|(k, v)| {
                    !(**v == Value::Null && ["blindKey", "mpStake", "challenge", "seed"].contains(&k.as_str()))
                })
                .map(|(k, v)| (k.clone(), without_nullish(v)))
                .collect(),
        ),
        _ => v.clone(),
    }
}

/* ─── Domain types ───────────────────────────────────────────────────────── */

fn typed<T: serde::Serialize + serde::de::DeserializeOwned>(v: &Value) -> Option<Value> {
    from_value::<T>(v).map(|t| to_value(&t))
}

type Typed = fn(&Value) -> Option<Value>;

#[test]
fn domain_types() {
    let types = fixture("types.json");
    let all: [(&str, u16, Typed); 12] = [
        ("gameEvent", schema::GAME_EVENT, typed::<GameEvent>),
        ("refMsg", schema::REF_MSG, typed::<RefMsg>),
        ("startedMatch", schema::STARTED_MATCH, typed::<StartedMatch>),
        ("lobbyState", schema::LOBBY_STATE, typed::<LobbyState>),
        ("lobbyOptions", schema::LOBBY_OPTIONS, typed::<LobbyOptions>),
        ("resolvedRuleset", schema::RESOLVED_RULESET, typed::<ResolvedRuleset>),
        ("checkpoint", schema::REF_CHECKPOINT, typed::<RefCheckpoint>),
        ("setupView", schema::SETUP_VIEW, typed::<SetupView>),
        ("safeCard", schema::SAFE_CARD, typed::<SafeCard>),
        ("replayEvent", schema::REPLAY_EVENT, typed::<ReplayEvent>),
        ("handResult", schema::HAND_RESULT, typed::<HandResult>),
        ("playerResult", schema::PLAYER_RESULT, typed::<PlayerResult>),
    ];
    for (name, index, to_type) in all {
        let set = types.get(name).expect(name);
        for valid in list(set, "valid") {
            let parsed = check(index, valid, name).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(to_type(&parsed), Some(parsed.clone()), "{name}");
            for m in mutations(valid, 1) {
                if let Ok(parsed) = check(index, &m, name) {
                    assert_eq!(to_type(&parsed), Some(parsed.clone()), "{name}: {}", m.to_json());
                }
            }
        }
        for bad in list(set, "invalid") {
            assert!(check(index, bad.get("d").unwrap(), name).is_err(), "{name}: {}", why(bad));
        }
    }
    // The referee's inputs are made here, never received: only their shape is held to.
    for valid in list(types.get("refInput").unwrap(), "valid") {
        assert_eq!(typed::<RefInput>(valid).as_ref(), Some(valid), "{}", valid.to_json());
    }
    let options = &list(types.get("lobbyOptions").unwrap(), "valid")[0];
    let keys: Vec<&str> = options.as_object().unwrap().keys().map(String::as_str).collect();
    for key in LOBBY_OPTION_KEYS {
        assert!(keys.contains(&key), "{key}");
        assert!(wire_codec::check_lobby_option(key, options.get(key).unwrap()).is_some(), "{key}");
    }
    let balatro::mp::schema::Kind::Object { p, .. } = &schema::D[usize::from(schema::LOBBY_OPTIONS)].k else {
        panic!()
    };
    assert_eq!(p.iter().map(|(k, _)| *k).collect::<Vec<_>>(), LOBBY_OPTION_KEYS);
    assert!(wire_codec::check_lobby_option("startingLives", &Value::Num(21.0)).is_none());
    assert!(wire_codec::check_lobby_option("customSeed", &text("abc")).is_none());
    assert!(wire_codec::check_lobby_option("nope", &Value::Null).is_none());
}

/* ─── Hub events ─────────────────────────────────────────────────────────── */

#[test]
fn hub_events() {
    let events = fixture("events.json");
    let s2c = events.get("s2c").unwrap();
    for name in events::S2C_EVENTS.iter().filter(|n| **n != "balatro:p2p:relay") {
        assert!(!list(s2c.get(name).expect(name), "valid").is_empty(), "{name}");
    }
    for (name, set) in entries(s2c) {
        if name == "balatro:p2p:relay" {
            continue;
        }
        let index = schema::find(schema::S2C, name).expect(name);
        for valid in list(set, "valid") {
            let parsed = check(index, valid, name).unwrap_or_else(|e| panic!("{name}: {e}"));
            for v in std::iter::once(valid.clone()).chain(mutations(valid, 0)) {
                if let Ok(checked) = check(index, &v, name) {
                    let got = parse_s2c(name, &v).unwrap_or_else(|| panic!("{name} does not fit: {}", v.to_json()));
                    assert_eq!(got.data(), Some(checked), "{name}: {}", v.to_json());
                }
            }
            assert_eq!(parse_s2c(name, valid).and_then(|e| e.data()), Some(parsed));
        }
        for bad in list(set, "invalid") {
            assert!(parse_s2c(name, bad.get("d").unwrap()).is_none(), "{name}: {}", why(bad));
        }
    }
    assert!(events::parse_relay(vec![0; 16 * 1024 + 64]).is_some());
    assert!(events::parse_relay(vec![0; 16 * 1024 + 65]).is_none());

    // What goes up is checked by the hub; here only that each payload has its type.
    fn up<T: serde::Serialize + serde::de::DeserializeOwned>(c2s: &Value, name: &str) {
        for valid in list(c2s.get(name).expect(name), "valid") {
            let mut want = valid.clone();
            if let Value::Obj(o) = &mut want
                && name == "balatro:p2p:join"
                && !o.contains_key("role")
            {
                o.insert("role", text("player"));
            }
            assert_eq!(typed::<T>(valid), Some(want), "{name}");
        }
    }
    let c2s = events.get("c2s").unwrap();
    up::<events::Host>(c2s, "balatro:p2p:host");
    up::<events::Join>(c2s, "balatro:p2p:join");
    up::<events::Admit>(c2s, "balatro:p2p:admit");
    up::<events::SignalUp>(c2s, "balatro:p2p:signal");
    up::<events::RoomState>(c2s, "balatro:p2p:state");
    up::<events::Kick>(c2s, "balatro:p2p:kick");
    up::<events::ForfeitSeat>(c2s, "balatro:p2p:forfeit-seat");
    up::<events::QueueJoin>(c2s, "balatro:queue:join");
    up::<events::PartyQueue>(c2s, "balatro:party:queue");
    up::<events::Invite>(c2s, "balatro:invite");
    up::<events::MatchResult>(c2s, "balatro:match:result");
}

/* ─── Wire ───────────────────────────────────────────────────────────────── */

fn envelope(k: &str, d: &Value) -> Value {
    obj([("v", Value::Num(1.0)), ("k", text(k)), ("s", Value::Num(1.0)), ("d", d.clone())])
}

/// An accepted value must fit its type, and be written as it was read.
fn accepted_fits(raw: &Value) {
    match validate_envelope(raw) {
        Ok(env) => {
            let back = decode_envelope(&encode_envelope(&env)).unwrap_or_else(|e| panic!("{e:?} {}", raw.to_json()));
            assert_eq!(back, env);
            let index = schema::find(schema::WIRE, env.msg.kind()).unwrap();
            let d = check(index, raw.get("d").unwrap(), "d").unwrap();
            assert_eq!(env.to_value().get("d"), Some(&d), "{}", raw.to_json());
        }
        Err(e) => assert_ne!(e.detail.as_deref(), Some("does not fit its type"), "{}", raw.to_json()),
    }
}

#[test]
fn wire_catalogue() {
    let fx = fixture("wire.json");
    let kinds = fx.get("kinds").unwrap();
    let names: Vec<&str> = wire::WIRE_META.iter().map(|m| m.kind).collect();
    let mut in_tables: Vec<&str> = schema::WIRE.iter().map(|(k, _)| *k).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    in_tables.sort_unstable();
    assert_eq!(sorted, in_tables);
    for kind in &names {
        assert!(!list(kinds.get(kind).expect(kind), "valid").is_empty(), "{kind}");
    }
    for (k, set) in entries(kinds) {
        for d in list(set, "valid") {
            let env = validate_envelope(&envelope(k, d)).unwrap_or_else(|e| panic!("{k}: {e:?}"));
            assert_eq!(env.msg.kind(), k);
            assert_eq!(wire::is_peer_kind(k), env.msg.clone().into_peer().is_some(), "{k}");
            accepted_fits(&envelope(k, d));
            for m in mutations(d, 0) {
                accepted_fits(&envelope(k, &m));
            }
        }
        for bad in list(set, "invalid") {
            let got = validate_envelope(&envelope(k, bad.get("d").unwrap()));
            assert_eq!(got.err().map(|e| e.error), Some("data"), "{k}: {}", why(bad));
        }
    }
    let envelopes = fx.get("envelopes").unwrap();
    for e in list(envelopes, "valid") {
        assert!(validate_envelope(e).is_ok(), "{}", e.to_json());
        for m in mutations(e, 2) {
            accepted_fits(&m);
        }
    }
    for bad in list(envelopes, "invalid") {
        assert!(validate_envelope(bad.get("d").unwrap()).is_err(), "{}", why(bad));
    }
    let error = |s: &str| decode_envelope(s).unwrap_err().error;
    assert_eq!(error("{nope"), "json");
    assert_eq!(error(&"x".repeat(wire::limits::MAX_MESSAGE_BYTES + 1)), "too-large");
    let host_only: Vec<&str> = names.iter().copied().filter(|k| wire::is_host_only(k)).collect();
    assert_eq!(
        host_only,
        ["welcome", "lobby", "setup", "start_game", "reseed", "outcome", "checkpoint", "presence", "host_changed"]
    );
}

#[test]
fn ice_and_ruleset_checks() {
    let ice = |s: &str| wire_codec::parse_ice_servers(&Value::parse(s).unwrap());
    assert!(ice(r#"[{"urls":["turn:t.example.com:3478?transport=udp"],"username":"u","credential":"c"}]"#).is_some());
    assert!(ice(r#"[{"urls":"http://nope"}]"#).is_none());
    assert!(ice(r#"[{"urls":[]}]"#).is_none());
    assert!(ice(r#""stun:a""#).is_none());
    assert!(!wire_codec::resolve_hub_ice(Some(&Value::Arr(vec![]))).is_empty());
    let types = fixture("types.json");
    let resolved = &list(types.get("resolvedRuleset").unwrap(), "valid")[0];
    let resolved = wire_codec::parse_resolved_ruleset(resolved).unwrap();
    assert!(wire_codec::require_resolved_ruleset(&resolved).is_ok());
}

/* ─── Bridge ─────────────────────────────────────────────────────────────── */

fn line(s: usize, t: &str, d: &Value) -> Value {
    obj([("s", Value::Num(s as f64)), ("t", text(t)), ("d", d.clone())])
}

fn round_trip(l2j: bool, t: &str, d: &Value) {
    let raw = line(1, t, d);
    let index = schema::find(if l2j { schema::L2J } else { schema::J2L }, t).unwrap();
    let got = if l2j { parse_l2j(&raw).map(|m| to_value(&m.msg)) } else { parse_j2l(&raw).map(|m| to_value(&m.msg)) };
    match (check(index, d, t), got) {
        (Ok(d), got) => {
            let got = got.unwrap_or_else(|e| panic!("{t}: {e:?} {}", raw.to_json()));
            let got_d = got.get("d").unwrap();
            assert_eq!(without_nullish(got_d), without_nullish(&d), "{t}: {}", raw.to_json());
        }
        (Err(_), got) => assert!(got.is_err() || d.as_array().is_some_and(<[Value]>::is_empty), "{t}"),
    }
}

#[test]
fn bridge_messages() {
    let fx = fixture("bridge.json");
    for (l2j, dir, table) in [(true, "l2j", schema::L2J), (false, "j2l", schema::J2L)] {
        let cases = fx.get(dir).unwrap();
        for (t, _) in table {
            assert!(!list(cases.get(t).expect(t), "valid").is_empty(), "{t}");
        }
        for (t, set) in entries(cases) {
            let parse = |d: &Value| {
                let raw = line(1, t, d);
                if l2j { parse_l2j(&raw).map(drop) } else { parse_j2l(&raw).map(drop) }
            };
            for d in list(set, "valid") {
                assert_eq!(parse(d), Ok(()), "{dir} {t}");
                round_trip(l2j, t, d);
                for m in mutations(d, 0) {
                    round_trip(l2j, t, &m);
                }
                if !l2j {
                    let msg = parse_j2l(&line(3, t, d)).unwrap().msg;
                    let wrote = encode_js_line(3, &msg).unwrap();
                    let back = parse_j2l(&Value::parse(&wrote).unwrap()).unwrap();
                    assert_eq!((back.s, back.msg), (3, msg), "{t}");
                }
            }
            for bad in list(set, "invalid") {
                let d = bad.get("d").unwrap();
                assert!(parse(d).is_err(), "{dir} {t}: {}", why(bad));
                if !l2j {
                    assert!(encode_js_value(3, t, d).is_err(), "{t}: {}", why(bad));
                }
            }
        }
    }
    assert_eq!(parse_l2j(&line(1, "no_such_type", &obj([]))).unwrap_err().error, "unknown-type");
}

#[test]
fn lua_batches() {
    let fx = fixture("bridge.json");
    let mut lines = vec![r#"{"h":1,"ack":7,"fr":120}"#.to_owned()];
    let mut s = 1;
    for (t, set) in entries(fx.get("l2j").unwrap()) {
        lines.push(line(s, t, &list(set, "valid")[0]).to_json());
        s += 1;
    }
    lines.push("{oops".to_owned());
    lines.push(line(s, "no_such_type", &obj([])).to_json());
    lines.push(line(s, "ui_ready", &obj([("ready", Value::Num(1.0))])).to_json());
    let batch = parse_lua_batch(&(lines.join("\n") + "\n"));
    assert_eq!(batch.header.map(|h| (h.ack, h.fr)), Some((7, 120)));
    assert_eq!(batch.messages.iter().map(|m| m.s).collect::<Vec<_>>(), (1..s as u64).collect::<Vec<_>>());
    assert_eq!(batch.dropped.iter().map(|d| d.error.error).collect::<Vec<_>>(), ["json", "unknown-type", "data"]);
    let big = line(1, "mp_log", &obj([("level", text("info")), ("msg", text(&"x".repeat(limits::LINE_MAX_BYTES)))]));
    assert_eq!(parse_lua_batch(&big.to_json()).dropped[0].error.error, "too-large");
    assert_eq!(parse_lua_batch(&"x".repeat(limits::BATCH_MAX_BYTES + 1)).dropped[0].error.error, "too-large");
    let empty = parse_lua_batch("{\"s\":1,\"t\":\"ui_join_clipboard\",\"d\":[]}\n{\"s\":2,\"t\":\"ui_start\"}\n");
    assert_eq!((empty.messages.len(), empty.dropped[0].error.error), (1, "line"));
}

/* ─── Mailbox ────────────────────────────────────────────────────────────── */

type Moved = Box<dyn Fn(&str, &str)>;
type Deleted = Box<dyn Fn(&str)>;

/// Emscripten's filesystem: rename and unlink call the delegate inside the call.
#[derive(Default)]
struct MemFs {
    files: RefCell<BTreeMap<String, String>>,
    moved: RefCell<Vec<Moved>>,
    deleted: RefCell<Vec<Deleted>>,
}

impl MemFs {
    fn rename(&self, from: &str, to: &str) {
        let file = self.files.borrow_mut().remove(from).unwrap();
        self.files.borrow_mut().insert(to.to_owned(), file);
        for f in self.moved.borrow().iter() {
            f(from, to);
        }
    }
}

impl MailboxFs for MemFs {
    fn read_file(&self, path: &str) -> Option<Vec<u8>> {
        self.files.borrow().get(path).map(|s| s.clone().into_bytes())
    }
    fn write_file(&self, path: &str, data: &str) -> bool {
        self.files.borrow_mut().insert(path.to_owned(), data.to_owned());
        true
    }
    fn unlink(&self, path: &str) -> bool {
        let had = self.files.borrow_mut().remove(path).is_some();
        if had {
            for f in self.deleted.borrow().iter() {
                f(path);
            }
        }
        had
    }
    fn exists(&self, path: &str) -> bool {
        self.files.borrow().contains_key(path)
    }
}

impl MailboxHooks for MemFs {
    fn tracking(&self) -> bool {
        true
    }
    fn on_move(&self, f: Moved) -> Cancel {
        self.moved.borrow_mut().push(f);
        Box::new(|| {})
    }
    fn on_delete(&self, f: Deleted) -> Cancel {
        self.deleted.borrow_mut().push(f);
        Box::new(|| {})
    }
}

type Task = Box<dyn FnOnce()>;

/// Microtasks run when the test says.
#[derive(Default)]
struct Tasks {
    soon: RefCell<Vec<Task>>,
    polls: Cell<u32>,
}

impl Tasks {
    fn run(&self) {
        loop {
            let next = {
                let mut soon = self.soon.borrow_mut();
                if soon.is_empty() {
                    return;
                }
                soon.remove(0)
            };
            next();
        }
    }
}

impl Scheduler for Tasks {
    fn now(&self) -> f64 {
        0.0
    }
    fn mono(&self) -> f64 {
        0.0
    }
    fn after(&self, _: f64, f: Box<dyn FnOnce()>) -> Cancel {
        self.soon.borrow_mut().push(f);
        Box::new(|| {})
    }
    fn every(&self, _: f64, _: Box<dyn FnMut()>) -> Cancel {
        self.polls.set(self.polls.get() + 1);
        Box::new(|| {})
    }
    fn soon(&self, f: Box<dyn FnOnce()>) {
        self.soon.borrow_mut().push(f);
    }
}

type Drops = Rc<RefCell<Vec<MailboxDrop>>>;

fn mailbox() -> (Rc<MemFs>, Rc<Tasks>, Drops, Mailbox) {
    let fs = Rc::new(MemFs::default());
    let tasks = Rc::new(Tasks::default());
    let drops = Rc::new(RefCell::new(Vec::new()));
    let mut opts = MailboxOptions::new(fs.clone(), tasks.clone());
    opts.hooks = Some(fs.clone());
    let into = drops.clone();
    opts.on_drop = Some(Box::new(move |d| into.borrow_mut().push(d.clone())));
    let mb = Mailbox::new(opts);
    (fs, tasks, drops, mb)
}

fn lua_writes(fs: &MemFs, batch: &str) {
    fs.write_file(paths::OUT_TMP, batch);
    fs.rename(paths::OUT_TMP, paths::OUT);
}

#[test]
fn mailbox_shared_cases() {
    for case in list(&read("mailbox.json"), "l2j") {
        let (fs, tasks, drops, mb) = mailbox();
        let seen = Rc::new(RefCell::new(Vec::new()));
        let into = seen.clone();
        let _ = mb.on_any(Rc::new(move |m| {
            let t = to_value(&m.msg).get("t").and_then(Value::as_str).unwrap().to_owned();
            into.borrow_mut().push((m.s, t));
        }));
        lua_writes(&fs, case.get("text").and_then(Value::as_str).unwrap());
        tasks.run();
        let want: Vec<(u64, String)> = list(case, "messages")
            .iter()
            .map(|m| (m.get("s").unwrap().as_f64().unwrap() as u64, m.get("t").unwrap().as_str().unwrap().into()))
            .collect();
        let name = case.get("name").and_then(Value::as_str).unwrap();
        assert_eq!(*seen.borrow(), want, "{name}");
        assert_eq!(drops.borrow().len() as f64, case.get("dropped").unwrap().as_f64().unwrap(), "{name}");
        let ack = case.get("header").unwrap().get("ack").unwrap().as_f64().unwrap();
        assert_eq!(mb.stats().ack as f64, ack, "{name}");
    }
}

#[test]
fn mailbox_to_lua() {
    let (fs, tasks, drops, mb) = mailbox();
    let toast = |key: &str| J2L::Toast { key: key.into(), vars: None };
    assert_eq!((mb.send(&toast("a")), mb.send(&toast("b"))), (1, 2));
    assert!(!fs.exists(paths::IN));
    tasks.run();
    assert_eq!(fs.files.borrow()[paths::IN].lines().count(), 2);
    assert_eq!(fs.files.borrow()[paths::IN_SIG], "1");
    assert!(fs.unlink(paths::IN));
    assert_eq!(mb.stats().pending, 0);

    assert_eq!(mb.send(&J2L::LobbyError { code: "x".repeat(33) }), -1);
    assert_eq!(drops.borrow()[0].error, "invalid");
    assert_eq!(mb.send(&toast("ok")), 3);

    // Seven of 47 KB: five fit the 256 KB inbox, the rest follow once Lua has read it.
    tasks.run();
    assert!(fs.unlink(paths::IN));
    let events: Vec<ReplayEvent> = (0..180)
        .map(|i| ReplayEvent {
            i,
            t: i as f64,
            op: ReplayOp::Buy,
            d: [("pad", text(&"p".repeat(240)))].into_iter().collect(),
        })
        .collect();
    for i in 0..7 {
        assert_eq!(mb.send(&J2L::ReplayFeed { pov: format!("u{i}"), events: events.clone() }), 4 + i);
    }
    tasks.run();
    assert_eq!(fs.files.borrow()[paths::IN].lines().count(), 5);
    assert!(fs.files.borrow()[paths::IN].len() <= limits::BATCH_MAX_BYTES);
    assert!(fs.unlink(paths::IN));
    tasks.run();
    assert_eq!(fs.files.borrow()[paths::IN].lines().count(), 2);

    // Inside the rename, waiting lines reach `in` before it returns.
    assert!(fs.unlink(paths::IN));
    tasks.run();
    mb.send(&toast("early"));
    lua_writes(&fs, "{\"s\":1,\"t\":\"ui_start\",\"d\":{}}\n");
    assert!(fs.files.borrow()[paths::IN].contains("early"));

    let seen = Rc::new(Cell::new(0));
    let into = seen.clone();
    let inner = mb.clone();
    let _ = mb.on(
        "ui_start",
        Rc::new(move |msg, _| {
            assert_eq!(*msg, L2J::UiStart {});
            into.set(into.get() + 1);
            inner.stop();
        }),
    );
    tasks.run();
    assert_eq!(seen.get(), 1);
    assert_eq!(mb.send(&toast("x")), -1);
    assert_eq!(tasks.polls.get(), 0);
}

#[test]
fn mailbox_without_a_delegate_polls() {
    let fs = Rc::new(MemFs::default());
    let tasks = Rc::new(Tasks::default());
    let mb = Mailbox::new(MailboxOptions::new(fs.clone(), tasks.clone()));
    assert_eq!(tasks.polls.get(), 1);
    mb.send(&J2L::TimerCue {});
    tasks.run();
    assert!(fs.files.borrow_mut().remove(paths::IN).is_some());
    // An absent file is no proof: the line is written again until acked.
    mb.flush();
    assert!(fs.exists(paths::IN));
    fs.write_file(paths::OUT, "{\"h\":1,\"ack\":1,\"fr\":2}\n");
    mb.drain();
    assert_eq!((mb.stats().ack, mb.stats().pending), (1, 0));
}

/// Draws of `mp/rng.ts` from the same seeds.
#[test]
fn the_same_draws_as_script() {
    let mut rng = Rng::from_seed(1);
    let first = [rng.next(), rng.next(), rng.next()];
    let mut list = Rng::new(-5);
    let shuffled = list.shuffle(&[1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(first, [0.12220489862374961, 0.6699502021074295, 0.5541375698521733]);
    assert_eq!((shuffled, list.state()), (vec![6, 5, 4, 3, 2, 8, 7, 1], 2_806_731_849));
    assert_eq!(balatro::mp::rng::hash_string("run-é😀"), 4_240_938_177);
}
