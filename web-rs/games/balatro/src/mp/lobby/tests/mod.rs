//! The session runtime end to end (`__tests__/session`): lobbies, starting, a match to its end, the relay, a reload
//! rejoin and host migration, over a fake hub, fake channels and a fake clock.

mod world;

use super::runtime::StartIntent;
use crate::mp::bridge_protocol::{J2L, L2J, SeatOp};
use crate::mp::history::KeyValue;
use crate::mp::rejoin::rejoin_store::SnapshotStore;
use crate::mp::types::{ConnKind, GameEvent, RefMsg};
use crate::mp::value::Value;
use crate::mp::wire::{NemesisInfo, PeerMsg, WireMsg, decode_envelope};
use world::{PeerOptions, World, ev, lobby_with, start_match};

fn play(score: &str, hands_left: u32) -> GameEvent {
    GameEvent::PlayHand { score: score.to_owned(), hands_left, skips: 0, lives: None }
}

const HINT: &str = "rmh-balatro-mp-rejoin";

#[test]
fn a_private_lobby_forms_mirrors_versioned_state_and_starts() {
    let w = World::new();
    let all = lobby_with(&w, &["bob"], &[]);
    let (host, bob) = (&all[0], &all[1]);
    let views = |p: &world::Peer| {
        p.lua.all(|m| match m {
            J2L::LobbyView { is_host, can_start, start_block_reason, .. } => {
                Some((*is_host, *can_start, start_block_reason.clone()))
            }
            _ => None,
        })
    };
    assert_eq!(views(host).pop(), Some((true, false, Some("ready".to_owned()))));
    assert_eq!(views(bob).pop(), Some((false, false, None)));
    let state = w.server.room_state().unwrap();
    assert_eq!(state.members, ["alice", "bob"]);
    assert!(state.successor.is_some());

    start_match(&w, &all, &[("startingLives", Value::Num(2.0))]);
    let start = |p: &world::Peer| {
        p.lua
            .all(|m| match m {
                J2L::MatchStart(m) => Some((**m).clone()),
                _ => None,
            })
            .pop()
            .unwrap()
    };
    let (hm, bm) = (start(host), start(bob));
    assert_eq!(hm.started.seed, "SEEDABCD");
    assert_eq!(bm.started.run_id, hm.started.run_id);
    assert_eq!(bm.me, "bob");
    assert_eq!(hm.started.options.starting_lives, 2);
    assert_eq!(hm.started.roster.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["alice", "bob"]);
    w.until("reset outcomes", 5_000.0, || bob.lua.outcomes().len() >= 2 && host.lua.outcomes().len() >= 2);
    let hs = |p: &world::Peer| p.lua.outcomes().iter().map(|o| o.1).collect::<Vec<_>>();
    assert_eq!(hs(bob), hs(host));
    let target = bob.runtime.client().unwrap().target();
    assert_eq!(target.as_deref(), Some("alice"));
    assert_eq!(bob.kv.get_item(HINT), Some(hm.started.run_id));
    w.close();
}

#[test]
fn a_join_asked_before_the_socket_is_up_goes_out_on_the_first_connect() {
    let w = World::new();
    let all = lobby_with(&w, &[], &[]);
    let bob = w.peer("bob", PeerOptions::default());
    bob.hub.start_connecting();
    bob.lua.emit(L2J::UiJoin { code: "ABCDEF".to_owned() });
    w.step(1_000.0);
    assert!(bob.lua.lobby().is_none());
    bob.hub.connect_first();
    w.until("admitted", 30_000.0, || all[0].lua.lobby().is_some_and(|l| l.players.len() == 2));
    w.until("mirrored", 5_000.0, || bob.lua.lobby().is_some_and(|l| l.players.len() == 2));
    w.close();
}

#[test]
fn a_1v1_is_played_to_the_end_and_returns_to_the_lobby() {
    let w = World::new();
    let all = lobby_with(&w, &["bob"], &[]);
    let (host, bob) = (&all[0], &all[1]);
    start_match(&w, &all, &[("startingLives", Value::Num(1.0)), ("timer", Value::Bool(false))]);
    for p in &all {
        ev(p, GameEvent::SetAnte { ante: 1 });
        ev(p, GameEvent::ReadyBlind { starting_hands: 2 });
    }
    w.until("start_blind", 5_000.0, || host.lua.count("start_blind") == 1 && bob.lua.count("start_blind") == 1);
    ev(host, play("300", 1));
    ev(bob, play("120", 1));
    ev(host, play("600", 0));
    ev(bob, play("200", 0));
    w.until("win", 5_000.0, || host.lua.count("win") > 0 && bob.lua.count("win") > 0);
    let winner = host.lua.outcomes().into_iter().find_map(|o| match o.0 {
        RefMsg::Win { winner_id, .. } => winner_id,
        _ => None,
    });
    assert_eq!(winner.as_deref(), Some("alice"));
    let history = |p: &world::Peer| {
        p.lua
            .all(|m| match m {
                J2L::History { wins, losses, games, .. } => Some((*wins, *losses, *games)),
                _ => None,
            })
            .pop()
    };
    assert_eq!(history(host), Some((1, 0, 1)));
    assert_eq!(history(bob), Some((0, 1, 1)));
    assert_eq!(bob.kv.get_item(HINT), None);
    // Display sync travels peer to peer through the host, stamped with the sender.
    let info = NemesisInfo { score: "200".to_owned(), hands_left: 0, skips: 0, lives: 0 };
    bob.lua.emit(L2J::Peer(PeerMsg::NemesisInfo(info)));
    w.until("nemesis_info", 5_000.0, || {
        !host.lua.all(|m| matches!(m, J2L::Peer(p) if p.from == "bob").then_some(())).is_empty()
    });
    // The win is sent again at +3 s and +8 s; each has its own hs.
    w.step(9_000.0);
    assert_eq!(bob.lua.count("win"), 3);
    host.lua.emit(L2J::UiReturnLobby {});
    w.until("back in the lobby", 5_000.0, || bob.lua.lobby().is_some_and(|l| l.started.is_none()));
    assert!(bob.lua.lobby().unwrap().players.iter().all(|p| !p.ready));
    w.close();
}

#[test]
fn the_hub_relay_carries_a_match_when_no_direct_path_forms() {
    let w = World::new();
    let all = lobby_with(&w, &["bob"], &["bob"]);
    let (host, bob) = (&all[0], &all[1]);
    let conn = host.lua.lobby().unwrap().players.iter().find(|p| p.id == "bob").unwrap().conn;
    assert_eq!(conn, ConnKind::Relay);
    start_match(&w, &all, &[("startingLives", Value::Num(1.0))]);
    for p in &all {
        ev(p, GameEvent::ReadyBlind { starting_hands: 1 });
    }
    w.until("start over relay", 5_000.0, || bob.lua.count("start_blind") == 1);
    ev(bob, play("900", 0));
    ev(host, play("10", 0));
    w.until("win over relay", 5_000.0, || bob.lua.count("win") > 0);
    w.close();
}

#[test]
fn a_kicked_player_is_gone_and_cannot_come_back() {
    let w = World::new();
    let all = lobby_with(&w, &["bob"], &[]);
    let (host, bob) = (&all[0], &all[1]);
    host.lua.emit(L2J::UiKick { user_id: "bob".to_owned(), on: None });
    w.until("kicked", 5_000.0, || bob.lua.errors().iter().any(|e| e == "kicked"));
    let lobby = host.lua.lobby().unwrap();
    assert_eq!(lobby.players.len(), 1);
    assert_eq!(lobby.kicked, ["bob"]);
    bob.lua.emit(L2J::UiJoin { code: lobby.code });
    w.until("refused", 5_000.0, || bob.lua.errors().iter().filter(|e| *e == "kicked").count() >= 2);
    w.close();
}

#[test]
fn a_reloaded_page_rejoins_its_seat_with_its_snapshot() {
    let w = World::new();
    let all = lobby_with(&w, &["bob"], &[]);
    let (host, bob) = (&all[0], &all[1]);
    start_match(&w, &all, &[]);
    let run_id = bob.lua.run_id().unwrap();
    for p in &all {
        ev(p, GameEvent::SetAnte { ante: 1 });
    }
    use crate::mp::seams::FsLike;
    bob.fs.write_file("/rmh/mp/run.jkr", b"the run");
    bob.fs.write_file("/rmh/mp/state.json", b"{\"a\":1}");
    bob.lua.emit(L2J::Snapshot { run_id: run_id.clone() });
    w.step(200.0);
    assert_eq!(bob.snapshots.all().len(), 1);
    // The tab closes and the page is loaded again.
    bob.connector.kill();
    bob.hub.drop_line();
    bob.runtime.stop();
    w.step(3_000.0);
    let back = w.peer(
        "bob",
        PeerOptions {
            intent: Some(StartIntent::Rejoin),
            reload_of: Some((bob.kv.clone(), bob.snapshots.clone())),
            ..Default::default()
        },
    );
    w.until("seat-held", 5_000.0, || back.lua.errors().iter().any(|e| e == "seat-held"));
    back.lua.emit(L2J::UiSeat { op: SeatOp::Rejoin });
    w.until("restore", 10_000.0, || !back.lua.all(|m| matches!(m, J2L::RejoinRestore { .. }).then_some(())).is_empty());
    assert_eq!(back.lua.run_id(), Some(run_id));
    assert_eq!(back.fs.read_file("/rmh/mp/run.jkr"), Some(b"the run".to_vec()));
    let catching = |p: &world::Peer| p.lua.lobby().unwrap().players.iter().find(|p| p.id == "bob").unwrap().catching_up;
    assert!(catching(host));
    // Its run is live again.
    let flags = crate::mp::bridge_protocol::Flags {
        state: "SELECTING_HAND".to_owned(),
        on_pvp: false,
        ready: false,
        countdown: false,
        anim_busy: false,
        paused: false,
        in_shop: false,
        round_eval: false,
        hands_left: 4,
        ante: 1,
        blind_key: None,
    };
    back.lua.emit(L2J::Flags(flags));
    w.until("caught up", 5_000.0, || !catching(host));
    assert!(back.snapshots.all().iter().any(|s| s.code == "ABCDEF"));
    back.snapshots.delete("none");
    w.close();
}

#[test]
fn a_successor_takes_over_when_the_host_is_lost() {
    let w = World::new();
    let all = lobby_with(&w, &["bob", "carol"], &[]);
    let (host, bob, carol) = (&all[0], &all[1], &all[2]);
    start_match(&w, &all, &[("startingLives", Value::Num(2.0))]);
    for p in &all {
        ev(p, GameEvent::SetAnte { ante: 1 });
    }
    w.until("pairing", 5_000.0, || all.iter().all(|p| p.lua.count("nemesis_pairing") > 0));
    w.step(1_000.0);
    let before = bob.lua.outcomes().iter().map(|o| o.1).max().unwrap();
    host.connector.kill();
    host.hub.drop_line();
    host.runtime.stop();
    w.until("promotion", 10_000.0, || bob.runtime.host().is_some());
    w.until("carol on the new host", 20_000.0, || {
        carol.lua.lobby().is_some_and(|l| l.host_id == "bob" && l.players.iter().any(|p| p.id == "carol" && !p.away))
    });
    assert!(!carol.lua.all(|m| matches!(m, J2L::HostChanged { host_id } if host_id == "bob").then_some(())).is_empty());
    w.until("a resync from the new host", 10_000.0, || carol.lua.outcomes().iter().any(|o| o.1 >= before + 10_000));
    // The match goes on under the new referee.
    for p in [bob, carol] {
        ev(p, GameEvent::ReadyBlind { starting_hands: 1 });
    }
    w.close();
}

#[test]
fn what_the_host_and_member_put_on_the_wire_decodes_and_a_typescript_hello_is_read() {
    let w = World::new();
    let all = lobby_with(&w, &["bob"], &[]);
    start_match(&w, &all, &[]);
    all[1].lua.emit(L2J::UiChat { text: "  hi\u{7} there ".to_owned() });
    w.until("chat", 5_000.0, || {
        !all[0].lua.all(|m| matches!(m, J2L::ChatLine { text, .. } if text == "hi there").then_some(())).is_empty()
    });
    let tape = w.wires.tape.borrow().clone();
    assert!(tape.len() > 8);
    for text in &tape {
        assert!(decode_envelope(text).is_ok(), "{text}");
    }
    if let Ok(path) = std::env::var("BALATRO_WIRE_TAPE") {
        std::fs::write(path, tape.join("\n")).unwrap();
    }
    // As the TypeScript member writes it (key order, no `packs`, a null rejoin).
    let hello = r#"{"v":1,"k":"hello","s":1,"d":{"contentHash":"aaaaaaaaaaaaaaaaaaaaaaaa-v1","protocol":1,"info":{"avatarJoker":"j_joker","blindCol":1,"lang":"en-us"},"rejoin":null}}"#;
    assert!(matches!(decode_envelope(hello).unwrap().msg, WireMsg::Hello(h) if h.rejoin.is_none()));
    w.close();
}
