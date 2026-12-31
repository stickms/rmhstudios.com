use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::super::fake_channel::{FakeConnection, FakeNet, FakeSched, PathConfig, fake_connection};
use super::super::relay::{RelayPair, decode_relay, relay_pair};
use super::super::wire::decode_control;
use super::*;

#[derive(Default)]
struct Seen {
    got: RefCell<Vec<Vec<u8>>>,
    opened: Cell<u32>,
    closed: Cell<Option<CloseReason>>,
}

fn link(net: &Rc<FakeNet>, pair: super::super::channel::ChannelPair) -> (Rc<ReliableLink>, Rc<Seen>) {
    let seen = Rc::new(Seen::default());
    let (a, b, c) = (seen.clone(), seen.clone(), seen.clone());
    let link = ReliableLink::new(ReliableLinkOptions {
        unreliable: pair.unreliable,
        reliable: pair.reliable,
        sched: Rc::new(FakeSched(net.clone())),
        timeout_ms: None,
        max_message_bytes: None,
        on_message: Some(Box::new(move |m| a.got.borrow_mut().push(m.to_vec()))),
        on_open: Some(Box::new(move || b.opened.set(b.opened.get() + 1))),
        on_close: Some(Box::new(move |r| c.closed.set(Some(r)))),
    });
    (link, seen)
}

struct Both {
    net: Rc<FakeNet>,
    conn: FakeConnection,
    host: Rc<ReliableLink>,
    member: Rc<ReliableLink>,
    at_host: Rc<Seen>,
    at_member: Rc<Seen>,
}

impl Both {
    fn new(path: PathConfig) -> Self {
        let net = FakeNet::new();
        let conn = fake_connection(&net, path, 50.0);
        let (host, at_host) = link(&net, conn.host.channels());
        let (member, at_member) = link(&net, conn.member.channels());
        Self { net, conn, host, member, at_host, at_member }
    }

    fn run(&self, ms: f64) {
        let end = self.net.now() + ms;
        while self.net.now() < end {
            self.net.advance(end.min(self.net.now() + 50.0));
            self.host.update();
            self.member.update();
            self.net.settle();
        }
    }

    fn closed(&self) -> (Option<CloseReason>, Option<CloseReason>) {
        (self.at_host.closed.get(), self.at_member.closed.get())
    }
}

fn path(latency_ms: f64) -> PathConfig {
    PathConfig { latency_ms, ..PathConfig::default() }
}

#[test]
fn delivers_in_order_both_ways_and_queues_what_was_sent_before_open() {
    let t = Both::new(PathConfig { jitter_ms: 5.0, loss: 0.2, seed: 3, ..path(20.0) });
    assert!(t.host.send(b"early"));
    t.run(100.0);
    assert_eq!((t.at_host.opened.get(), t.at_member.opened.get()), (1, 1));
    for i in 0..50 {
        t.host.send(format!("h{i}").as_bytes());
        t.member.send_control(&format!("{{\"i\":{i}}}"));
    }
    t.run(2_000.0);
    let mut want = vec![b"early".to_vec()];
    want.extend((0..50).map(|i| format!("h{i}").into_bytes()));
    assert_eq!(*t.at_member.got.borrow(), want);
    let controls: Vec<String> = t.at_host.got.borrow().iter().map(|m| decode_control(m).unwrap().to_owned()).collect();
    assert_eq!(controls, (0..50).map(|i| format!("{{\"i\":{i}}}")).collect::<Vec<_>>());
    assert_eq!(t.host.stats().received_messages, 50);
    assert_eq!(t.member.stats().sent_messages, 50);
    assert_eq!(t.closed(), (None, None));
}

#[test]
fn fragments_large_messages_and_refuses_empty_and_oversize_ones() {
    let t = Both::new(path(10.0));
    t.run(100.0);
    let big: Vec<u8> = (0..300_000).map(|i| (i % 251) as u8).collect();
    assert!(t.host.send(&big));
    assert!(!t.host.send(&[]));
    assert!(!t.host.send(&vec![0; RELIABLE_MESSAGE_MAX_BYTES + 1]));
    t.run(1_000.0);
    assert_eq!(*t.at_member.got.borrow(), [big]);
}

#[test]
fn measures_rtt_and_stays_open() {
    let t = Both::new(path(40.0));
    t.run(5_000.0);
    let rtt = t.host.stats().rtt_ms.unwrap();
    assert!((80.0..140.0).contains(&rtt), "{rtt}");
    assert_eq!(t.host.stats().loss, 0.0);
    assert!(t.host.silent_for_ms() < 1_100.0);
    t.run(30_000.0);
    assert_eq!(t.closed(), (None, None));
}

#[test]
fn times_out_under_a_partition_and_counts_lost_pings() {
    let t = Both::new(path(20.0));
    t.run(1_000.0);
    for end in [&t.conn.host, &t.conn.member] {
        end.unreliable.partition.set(true);
        end.reliable.partition.set(true);
    }
    t.run(5_500.0);
    assert!(t.host.silent_for_ms() >= 5_000.0);
    assert!(t.host.is_open());
    t.run(LINK_TIMEOUT_MS);
    assert_eq!(t.closed(), (Some(CloseReason::Timeout), Some(CloseReason::Timeout)));
    assert!(!t.host.send(b"x"));

    let lossy = Both::new(PathConfig { loss: 0.5, seed: 11, ..path(20.0) });
    lossy.run(20_000.0);
    assert!(lossy.host.stats().loss > 0.2);
    assert!(lossy.host.is_open());
}

#[test]
fn holds_frames_above_the_high_water_mark_and_cuts_off_past_the_cap() {
    let t = Both::new(PathConfig { bandwidth: 64.0 * 1024.0, ..path(10.0) });
    t.run(100.0);
    for i in 0..64 {
        t.host.send(&[i; 16_000]);
    }
    assert!(t.conn.host.reliable.buffered_amount() <= RELIABLE_HIGH_WATER + 16_001);
    assert!(t.host.stats().queued_bytes > 0);
    t.run(20_000.0);
    assert_eq!(t.host.stats().queued_bytes, 0);
    let firsts: Vec<u8> = t.at_member.got.borrow().iter().map(|m| m[0]).collect();
    assert_eq!(firsts, (0..64).collect::<Vec<u8>>());

    let slow = Both::new(PathConfig { bandwidth: 8.0 * 1024.0, ..path(10.0) });
    slow.run(100.0);
    let chunk = vec![0; 512 * 1024];
    assert!((0..16).any(|_| !slow.host.send(&chunk)));
    assert_eq!(slow.at_host.closed.get(), Some(CloseReason::Congested));
    assert_eq!(slow.host.stats().queued_bytes, 0);
}

#[test]
fn closes_on_a_violation_and_on_the_other_side_closing() {
    let t = Both::new(path(10.0));
    t.run(100.0);
    t.conn.member.unreliable.send(&[0x01, 2, 3]).unwrap();
    t.run(100.0);
    assert!(t.at_host.got.borrow().is_empty() && t.host.is_open());
    t.conn.member.reliable.send(&[0x99, 0, 0]).unwrap();
    t.run(100.0);
    assert_eq!(t.at_host.closed.get(), Some(CloseReason::Protocol));

    let u = Both::new(path(10.0));
    u.run(100.0);
    u.member.close(CloseReason::Local);
    u.run(200.0);
    assert_eq!(u.closed(), (Some(CloseReason::Closed), Some(CloseReason::Local)));
}

#[test]
fn carries_a_link_over_relay_pairs() {
    let net = FakeNet::new();
    let ends: Rc<RefCell<Vec<RelayPair>>> = Rc::default();
    let wire = |to: usize| {
        let (net, ends) = (net.clone(), ends.clone());
        relay_pair(
            3,
            Rc::new(move |packet: Vec<u8>, _| {
                let ends = ends.clone();
                net.at(net.now(), move || {
                    let frame = decode_relay(&packet).unwrap();
                    ends.borrow()[to].deliver(frame.reliable, frame.payload);
                });
                true
            }),
        )
    };
    let (a, b) = (wire(1), wire(0));
    ends.borrow_mut().extend([a.clone(), b.clone()]);
    let (la, _) = link(&net, a.channels());
    let (_lb, at_b) = link(&net, b.channels());
    a.open();
    b.open();
    net.settle();
    la.send(&[7; 40_000]);
    net.advance(100.0);
    assert_eq!(at_b.got.borrow().len(), 1);
    assert_eq!(at_b.got.borrow()[0].len(), 40_000);
}
