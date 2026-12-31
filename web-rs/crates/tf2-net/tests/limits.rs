//! Where a stranger gets less than from the TypeScript, and the faults of its that are not brought along.

use serde_json::{Value, json};
use tf2_net::direct::{Act, Event};
use tf2_net::host::{ConnId, Net};
use tf2_net::join::{Ended, Joining, Options, Out};
use tf2_net::link::{Channel, Link, LinkEnd, Out as LinkOut};
use tf2_net::signal::event;
use tf2_net::wire::{RELIABLE_MESSAGE_MAX, relayed};
use tf2_net::words::Path;

fn admitted(game: Option<&str>) -> Value {
    let mut of = json!({
        "code": "ABC234", "peerId": "aB3dE6gH1jK4", "host": "Ada", "map": "ctf_2fort", "mode": "ctf", "name": "Room",
        "maxPlayers": 12
    });
    if let Some(game) = game {
        of["game"] = json!(game);
    }
    of
}

fn joining(now: f64, out: &mut Vec<Out>) -> Joining {
    let options = Options { game: Some("tf2"), can_host: true, ..Default::default() };
    let mut member = Joining::new("ABC234", options);
    member.start(now, out);
    member.on_hub(event::ADMITTED, &admitted(None), now, out);
    out.clear();
    member
}

fn hub(out: &[Out]) -> Vec<&'static str> {
    out.iter().filter_map(|o| if let Out::Net(Net::Hub(emit)) = o { Some(emit.event) } else { None }).collect()
}

fn acts(out: Vec<Out>) -> Vec<(ConnId, Act)> {
    out.into_iter()
        .filter_map(|o| if let Out::Net(Net::Direct(conn, act)) = o { Some((conn, act)) } else { None })
        .collect()
}

#[test]
fn a_room_of_another_game_is_left() {
    let mut out = Vec::new();
    let options = Options { game: Some("tf2"), can_host: true, ..Default::default() };
    let mut member = Joining::new("ABC234", options);
    member.start(0.0, &mut out);
    member.on_hub(event::ADMITTED, &admitted(Some("csgo")), 10.0, &mut out);
    assert_eq!(hub(&out), [event::JOIN, event::LEAVE]);
    assert!(matches!(out.last(), Some(Out::Ended(Ended::WrongGame))));
    assert!(acts(out).is_empty());
}

/// The TypeScript hears nothing of it, and waits forever.
#[test]
fn a_path_that_closes_before_it_is_used_has_failed() {
    let mut out = Vec::new();
    let mut member = joining(0.0, &mut out);
    member.on_event(1, Event::Opened(Channel::Unreliable), 100.0, &mut out);
    member.on_event(1, Event::Opened(Channel::Reliable), 110.0, &mut out);
    member.on_event(1, Event::Closed(Channel::Reliable), 120.0, &mut out);
    member.on_event(1, Event::Kind { relayed: false }, 130.0, &mut out);
    assert_eq!(member.path(), None);
    out.clear();
    member.wake(1620.0, &mut out);
    assert_eq!(hub(&out), [event::RELAY_START]);
}

/// The TypeScript goes back to the closed channels when the browser answers.
#[test]
fn the_relay_keeps_the_link_it_got() {
    let mut out = Vec::new();
    let mut member = joining(0.0, &mut out);
    member.on_event(1, Event::Opened(Channel::Unreliable), 100.0, &mut out);
    member.on_event(1, Event::Opened(Channel::Reliable), 110.0, &mut out);
    let ready = json!({ "code": "ABC234", "peerId": "aB3dE6gH1jK4", "slot": 5 });
    member.on_hub(event::RELAY_READY, &ready, 120.0, &mut out);
    member.on_event(1, Event::Kind { relayed: false }, 130.0, &mut out);
    assert_eq!(member.path(), Some(Path::Relayed));
    member.on_relay(&relayed(5, true, &[0x10, 0x20, 1, 2]), 140.0, &mut out);
    assert!(matches!(out.last(), Some(Out::Events(data)) if *data == [1, 2]));
}

/// A member of the relay is told once that the match moves, and does not knock at the old door meanwhile.
#[test]
fn a_relayed_member_waits_for_the_new_host() {
    let mut out = Vec::new();
    let mut member = joining(0.0, &mut out);
    let ready = json!({ "code": "ABC234", "peerId": "aB3dE6gH1jK4", "slot": 5 });
    member.on_hub(event::RELAY_READY, &ready, 120.0, &mut out);
    out.clear();
    member.on_hub(event::MIGRATING, &json!({ "code": "ABC234", "host": "Eve" }), 200.0, &mut out);
    assert!(!out.iter().any(|o| matches!(o, Out::Reconnecting)));
    out.clear();
    member.wake(4000.0, &mut out);
    assert!(hub(&out).is_empty());
    member.wake(8200.0, &mut out);
    assert_eq!(hub(&out), [event::JOIN]);
}

#[test]
fn candidates_and_early_messages_are_counted() {
    let mut out = Vec::new();
    let mut member = joining(0.0, &mut out);
    let candidate = json!({ "code": "ABC234", "from": "host", "candidate": { "candidate": "candidate:1" } });
    for _ in 0..1000 {
        member.on_hub(event::SIGNAL, &candidate, 1.0, &mut out);
    }
    assert!(out.is_empty());
    member.on_event(1, Event::RemoteSet, 2.0, &mut out);
    assert_eq!(acts(std::mem::take(&mut out)).len(), 128 + 1);

    let snapshot = [&[0x02, 0, 0, 0, 0, 0][..], &[7; 1000]].concat();
    for _ in 0..2000 {
        member.on_event(1, Event::Message(Channel::Unreliable, snapshot.clone()), 3.0, &mut out);
    }
    member.on_event(1, Event::Opened(Channel::Unreliable), 4.0, &mut out);
    member.on_event(1, Event::Opened(Channel::Reliable), 5.0, &mut out);
    member.on_event(1, Event::Kind { relayed: false }, 6.0, &mut out);
    assert_eq!(out.iter().filter(|o| matches!(o, Out::Snapshot(_))).count(), 512);
}

/// The other side ends the link on a message of more parts than it puts together. The TypeScript sends it.
#[test]
fn a_message_that_is_too_long_does_not_go() {
    let mut out = Vec::new();
    let mut link = Link::new(true, 0.0);
    link.channel_opened(Channel::Unreliable, 0.0, &mut out);
    link.channel_opened(Channel::Reliable, 0.0, &mut out);
    out.clear();
    assert!(!link.send_reliable(&vec![0; RELIABLE_MESSAGE_MAX + 1], &mut out));
    assert!(out.is_empty() && link.is_open());
    // What nobody takes piles up only so far.
    let sent = (0..10).take_while(|_| link.send_reliable(&vec![0; RELIABLE_MESSAGE_MAX], &mut out)).count();
    assert_eq!((sent, link.end()), (4, Some(LinkEnd::Congested)));
    assert!(matches!(out.last(), Some(LinkOut::End(LinkEnd::Congested))));
}
