use std::cell::Cell;
use std::sync::atomic::{AtomicU16, Ordering};

use super::*;
use crate::packet::tests::{SECRET, token};

const HOME: Ipv4Addr = Ipv4Addr::LOCALHOST;

/// A crossing that runs only while a test waits for something, on a clock the test sets.
struct Play {
    crossing: Crossing,
    port: u16,
    later: Cell<Duration>,
}

/// A player's socket.
struct Player(StdSocket);

impl Player {
    fn new() -> Self {
        let socket = StdSocket::bind((HOME, 0)).unwrap();
        socket.set_nonblocking(true).unwrap();
        Self(socket)
    }
    fn say(&self, bytes: &[u8], port: u16) {
        self.0.send_to(bytes, (HOME, port)).unwrap();
    }
    fn pass(&self, kind: u8, pass: &[u8], port: u16) {
        self.say(&[&packet::answer(kind)[..], pass].concat(), port);
    }
}

fn host_pass(epoch: u64, user: &str) -> Vec<u8> {
    token("world", epoch, user, "host", u64::MAX, SECRET)
}
fn guest_pass(epoch: u64, user: &str) -> Vec<u8> {
    token("world", epoch, user, "guest", u64::MAX, SECRET)
}

impl Play {
    fn new() -> Self {
        Self::with(1000, 1_000_000)
    }
    /// On a stretch of ports nobody uses.
    fn with(line_bytes: u32, total_bytes: u32) -> Self {
        static STRETCH: AtomicU16 = AtomicU16::new(0);
        let first = 20_000 + u16::try_from(std::process::id() % 400).unwrap() * 20;
        loop {
            let port = first + STRETCH.fetch_add(10, Ordering::Relaxed);
            let options = Options { secret: SECRET.into(), bind: HOME, port, lines: 4, line_bytes, total_bytes };
            if let Ok(crossing) = Crossing::open(options, Clock::now()) {
                return Self { crossing, port, later: Cell::default() };
            }
        }
    }
    fn clock(later: Duration) -> Clock {
        let now = Clock::now();
        Clock { at: now.at + later, ..now }
    }
    /// The next thing a player hears, or `None` once all is quiet.
    fn hears(&mut self, player: &Player) -> Option<(Vec<u8>, u16)> {
        let mut bytes = [0; 4096];
        for _ in 0..20 {
            let later = self.later.get();
            self.crossing.turn(Duration::from_millis(2), || Self::clock(later)).unwrap();
            if let Ok((length, from)) = player.0.recv_from(&mut bytes) {
                return Some((bytes[..length].to_vec(), from.port()));
            }
        }
        None
    }
    /// The same without the port.
    fn next(&mut self, player: &Player) -> Option<Vec<u8>> {
        self.hears(player).map(|(bytes, _)| bytes)
    }
    /// The port of the line in a `g` or `l`, which says nothing else.
    fn line(&mut self, kind: u8, player: &Player) -> u16 {
        let bytes = self.next(player).expect("a line");
        let (got, rest) = packet::read(&bytes).unwrap();
        assert_eq!((got, rest.len()), (kind, 2));
        u16::from_be_bytes([rest[0], rest[1]])
    }
    /// A host who has called: the socket he asks from, and the one he plays on.
    fn host(&mut self, epoch: u64, user: &str) -> (Player, Player) {
        let (control, game) = (Player::new(), Player::new());
        control.pass(b'H', &host_pass(epoch, user), self.port);
        assert_eq!(self.next(&control).as_deref(), Some(&b"RMHXh"[..]));
        (control, game)
    }
    /// A guest with a line on which both have said who they are.
    fn guest(&mut self, game: &Player, user: &str) -> (Player, u16) {
        let guest = Player::new();
        guest.pass(b'G', &guest_pass(1, user), self.port);
        let port = self.line(b'g', &guest);
        game.pass(b'B', &host_pass(1, "host"), port);
        guest.pass(b'B', &guest_pass(1, user), port);
        self.hears(&guest);
        (guest, port)
    }
    fn sweep(&mut self) {
        let later = self.later.get();
        self.crossing.sweep(Self::clock(later));
    }
    fn count(&self, of: impl Fn(&Counts) -> &AtomicU64) -> u64 {
        of(&self.crossing.counts).load(Relaxed)
    }
}

#[test]
fn carries_both_ways_and_tells_neither_where_the_other_is() {
    let mut play = Play::new();
    let (control, game) = play.host(1, "host");
    let guest = Player::new();
    guest.pass(b'G', &guest_pass(1, "guest"), play.port);
    let port = play.line(b'g', &guest);
    assert_eq!(play.line(b'l', &control), port);

    game.pass(b'B', &host_pass(1, "host"), port);
    guest.pass(b'B', &guest_pass(1, "guest"), port);
    play.hears(&guest);
    guest.say(b"knock", port);
    // The host sees the guest under the line's own port, so two guests are never one.
    assert_eq!(play.hears(&game), Some((b"knock".to_vec(), port)));
    game.say(b"come in", port);
    assert_eq!(play.hears(&guest), Some((b"come in".to_vec(), port)));
    assert_eq!((play.count(|c| &c.packets), play.count(|c| &c.bytes)), (2, 12));
}

#[test]
fn gives_the_same_line_to_who_asks_again_and_another_to_another() {
    let mut play = Play::new();
    play.host(1, "host");
    let (a, b) = (Player::new(), Player::new());
    a.pass(b'G', &guest_pass(1, "a"), play.port);
    let first = play.line(b'g', &a);
    a.pass(b'G', &guest_pass(1, "a"), play.port);
    assert_eq!(play.line(b'g', &a), first);
    b.pass(b'G', &guest_pass(1, "b"), play.port);
    assert_ne!(play.line(b'g', &b), first);
}

#[test]
fn says_wait_while_no_host_of_that_epoch_has_called() {
    let mut play = Play::new();
    let guest = Player::new();
    guest.pass(b'G', &guest_pass(1, "guest"), play.port);
    assert_eq!(play.next(&guest).as_deref(), Some(&b"RMHXw"[..]));
    play.host(2, "host");
    guest.pass(b'G', &guest_pass(1, "guest"), play.port);
    assert_eq!(play.next(&guest).as_deref(), Some(&b"RMHXw"[..]));
}

#[test]
fn is_silent_to_tokens_that_are_forged_or_over_or_of_the_wrong_kind() {
    let mut play = Play::new();
    let one = Player::new();
    let port = play.port;
    one.pass(b'H', &token("world", 1, "host", "host", u64::MAX, "another secret of thirty-two letters"), port);
    one.pass(b'H', &token("world", 1, "host", "host", 1, SECRET), port);
    one.pass(b'H', &guest_pass(1, "guest"), port);
    one.pass(b'G', &host_pass(1, "host"), port);
    one.pass(b'H', b"rubbish", port);
    one.say(b"hello", port);
    one.say(b"RMHXL", port);
    one.say(b"RMHXL\xff\xff", port);
    one.say(b"RMHXL\x00\x00", port);
    assert_eq!(play.next(&one), None);
    play.sweep();
    assert_eq!(play.count(|c| &c.hosts), 0);
}

#[test]
fn listens_to_the_newest_host_only_and_leaves_the_old_one_his_lines() {
    let mut play = Play::new();
    let (_control, game) = play.host(1, "host");
    let (guest, port) = play.guest(&game, "guest");
    play.host(2, "next");
    let old = Player::new();
    old.pass(b'H', &host_pass(1, "host"), play.port);
    assert_eq!(play.next(&old), None);
    // So that he can say who comes after him.
    game.say(b"go to the next one", port);
    assert_eq!(play.next(&guest).as_deref(), Some(&b"go to the next one"[..]));
}

#[test]
fn passes_nothing_for_a_stranger_on_a_line() {
    let mut play = Play::new();
    let (_control, game) = play.host(1, "host");
    let (_guest, port) = play.guest(&game, "guest");
    let stranger = Player::new();
    stranger.say(b"let me in", port);
    stranger.pass(b'B', &guest_pass(1, "stranger"), port);
    stranger.pass(b'B', &host_pass(1, "stranger"), port);
    stranger.pass(b'B', &guest_pass(2, "guest"), port);
    stranger.say(b"let me in", port);
    assert_eq!(play.next(&game), None);
}

#[test]
fn carries_no_more_than_its_share() {
    for (line, total) in [(1000, 1_000_000), (1_000_000, 1000)] {
        let mut play = Play::with(line, total);
        let (_control, game) = play.host(1, "host");
        let (guest, port) = play.guest(&game, "guest");
        for _ in 0..12 {
            guest.say(&[1; 400], port);
        }
        play.hears(&guest);
        // A second's worth to begin with, and little more in the moment this takes.
        let carried = play.count(|c| &c.packets);
        assert!((2..=5).contains(&carried), "{carried}");
        assert_eq!(play.count(|c| &c.dropped), 12 - carried);
    }
}

#[test]
fn lets_go_of_quiet_lines_and_hosts_and_gives_the_port_away_last() {
    let mut play = Play::new();
    let (_control, game) = play.host(1, "host");
    let (_guest, port) = play.guest(&game, "guest");
    assert_eq!(port, play.port + 1);
    assert_eq!((play.count(|c| &c.lines), play.count(|c| &c.free)), (1, 3));
    play.later.set(Duration::from_secs(61));
    play.sweep();
    assert_eq!((play.count(|c| &c.hosts), play.count(|c| &c.lines), play.count(|c| &c.free)), (0, 0, 4));
    play.host(1, "host");
    let guest = Player::new();
    guest.pass(b'G', &guest_pass(1, "guest"), play.port);
    assert_eq!(play.line(b'g', &guest), port + 1);
}

#[test]
fn tells_the_host_of_a_line_until_he_has_heard() {
    let mut play = Play::new();
    let (control, _game) = play.host(1, "host");
    let guest = Player::new();
    guest.pass(b'G', &guest_pass(1, "guest"), play.port);
    let port = play.line(b'g', &guest);
    assert_eq!(play.line(b'l', &control), port);
    play.sweep();
    assert_eq!(play.line(b'l', &control), port);
    let [high, low] = port.to_be_bytes();
    // Somebody else cannot say it for him.
    guest.say(&[b'R', b'M', b'H', b'X', b'L', high, low], play.port);
    play.hears(&guest);
    play.sweep();
    assert_eq!(play.line(b'l', &control), port);
    control.say(&[b'R', b'M', b'H', b'X', b'L', high, low], play.port);
    play.hears(&guest);
    play.sweep();
    assert_eq!(play.next(&control), None);
}

#[test]
fn keeps_one_player_to_three_lines_and_says_wait_when_none_is_left() {
    let mut play = Play::new();
    play.host(1, "host");
    for _ in 0..5 {
        let guest = Player::new();
        guest.pass(b'G', &guest_pass(1, "greedy"), play.port);
        play.line(b'g', &guest);
    }
    assert_eq!(play.count(|c| &c.lines), 3);
    let (last, late) = (Player::new(), Player::new());
    last.pass(b'G', &guest_pass(1, "last"), play.port);
    play.line(b'g', &last);
    late.pass(b'G', &guest_pass(1, "late"), play.port);
    assert_eq!(play.next(&late).as_deref(), Some(&b"RMHXw"[..]));
}

#[test]
fn a_busy_line_does_not_keep_the_others_waiting() {
    let mut play = Play::with(100_000_000, 100_000_000);
    let (_control, game) = play.host(1, "host");
    let (busy, a) = play.guest(&game, "busy");
    let (calm, b) = play.guest(&game, "calm");
    for _ in 0..TURN * 2 {
        busy.say(&[7; 100], a);
    }
    calm.say(b"me too", b);
    // Both sockets are read once, and the busy one is not empty after that.
    play.crossing.turn(Duration::from_millis(50), Clock::now).unwrap();
    assert_eq!(play.count(|c| &c.packets), TURN as u64 + 1);
    play.crossing.turn(Duration::from_millis(50), Clock::now).unwrap();
    assert_eq!(play.count(|c| &c.packets), TURN as u64 * 2 + 1);
}

/// The same tokens once they have run out.
fn over_pass(world: &str, epoch: u64, user: &str, role: &str) -> Vec<u8> {
    token(world, epoch, user, role, 1, SECRET)
}

#[test]
fn takes_a_guest_who_moved_by_a_pass_that_has_run_out() {
    let mut play = Play::new();
    let (_control, game) = play.host(1, "host");
    let (old, port) = play.guest(&game, "guest");
    play.later.set(Duration::from_secs(2));
    let new = Player::new();
    new.pass(b'B', &over_pass("world", 1, "guest", "guest"), port);
    // `B` is not answered.
    assert_eq!(play.next(&new), None);
    new.say(b"here I am", port);
    assert_eq!(play.next(&game).as_deref(), Some(&b"here I am"[..]));
    game.say(b"there you are", port);
    assert_eq!(play.next(&new).as_deref(), Some(&b"there you are"[..]));
    assert_eq!(play.next(&old), None);
    old.say(b"from before", port);
    assert_eq!(play.next(&game), None);
}

#[test]
fn takes_a_host_who_moved_by_a_pass_that_has_run_out() {
    let mut play = Play::new();
    let (_control, old) = play.host(1, "host");
    let (guest, port) = play.guest(&old, "guest");
    play.later.set(Duration::from_secs(2));
    let new = Player::new();
    new.pass(b'B', &over_pass("world", 1, "host", "host"), port);
    assert_eq!(play.next(&new), None);
    new.say(b"here I am", port);
    assert_eq!(play.next(&guest).as_deref(), Some(&b"here I am"[..]));
    guest.say(b"there you are", port);
    assert_eq!(play.next(&new).as_deref(), Some(&b"there you are"[..]));
    assert_eq!(play.next(&old), None);
    old.say(b"from before", port);
    assert_eq!(play.next(&guest), None);
}

#[test]
fn opens_no_side_of_a_line_with_a_pass_that_has_run_out() {
    for (first, late) in [("host", "guest"), ("guest", "host")] {
        let mut play = Play::new();
        let (_control, game) = play.host(1, "host");
        let guest = Player::new();
        guest.pass(b'G', &guest_pass(1, "guest"), play.port);
        let port = play.line(b'g', &guest);
        let (early, other) = if first == "host" { (&game, &guest) } else { (&guest, &game) };
        early.pass(b'B', &token("world", 1, first, first, u64::MAX, SECRET), port);
        other.pass(b'B', &over_pass("world", 1, late, late), port);
        early.say(b"anybody", port);
        other.say(b"me", port);
        assert_eq!(play.next(early), None);
        assert_eq!(play.next(other), None);
    }
}

#[test]
fn moves_nobody_for_a_pass_of_another_that_has_run_out() {
    let mut play = Play::new();
    let (_control, game) = play.host(1, "host");
    let (guest, port) = play.guest(&game, "guest");
    play.later.set(Duration::from_secs(2));
    let stranger = Player::new();
    for (role, user) in [("guest", "guest"), ("host", "host")] {
        stranger.pass(b'B', &over_pass("world", 1, "stranger", role), port);
        stranger.pass(b'B', &over_pass("another", 1, user, role), port);
        stranger.pass(b'B', &over_pass("world", 2, user, role), port);
    }
    stranger.say(b"let me in", port);
    assert_eq!(play.next(&game), None);
    guest.say(b"still me", port);
    assert_eq!(play.next(&game).as_deref(), Some(&b"still me"[..]));
    game.say(b"and me", port);
    assert_eq!(play.next(&guest).as_deref(), Some(&b"and me"[..]));
    assert_eq!(play.next(&stranger), None);
}

#[test]
fn takes_no_pass_that_has_run_out_on_the_main_port() {
    let mut play = Play::new();
    let one = Player::new();
    one.pass(b'H', &over_pass("world", 1, "host", "host"), play.port);
    assert_eq!(play.next(&one), None);
    assert_eq!(play.count(|c| &c.hosts), 0);
    play.host(1, "host");
    one.pass(b'G', &over_pass("world", 1, "guest", "guest"), play.port);
    assert_eq!(play.next(&one), None);
    assert_eq!(play.count(|c| &c.lines), 0);
}

#[test]
fn holds_no_line_open_for_a_pass_that_has_run_out() {
    let mut play = Play::new();
    let (_control, game) = play.host(1, "host");
    let (guest, port) = play.guest(&game, "guest");
    play.later.set(Duration::from_secs(50));
    guest.pass(b'B', &over_pass("world", 1, "guest", "guest"), port);
    play.hears(&guest);
    play.later.set(Duration::from_secs(61));
    play.sweep();
    assert_eq!(play.count(|c| &c.lines), 0);
}

#[test]
fn moves_nobody_who_still_speaks_for_a_pass_that_has_run_out() {
    let mut play = Play::new();
    let (_control, game) = play.host(1, "host");
    let (guest, port) = play.guest(&game, "guest");
    play.later.set(Duration::from_secs(2));
    guest.say(b"here", port);
    assert_eq!(play.next(&game).as_deref(), Some(&b"here"[..]));
    game.say(b"here too", port);
    assert_eq!(play.next(&guest).as_deref(), Some(&b"here too"[..]));
    let thief = Player::new();
    for role in ["guest", "host"] {
        thief.pass(b'B', &over_pass("world", 1, role, role), port);
    }
    thief.say(b"give it to me", port);
    assert_eq!(play.next(&thief), None);
    assert_eq!(play.next(&game), None);
    guest.say(b"still me", port);
    assert_eq!(play.next(&game).as_deref(), Some(&b"still me"[..]));
    game.say(b"and me", port);
    assert_eq!(play.next(&guest).as_deref(), Some(&b"and me"[..]));
}

#[test]
fn tells_its_numbers_only_for_the_site_s_note_and_only_near_by() {
    let mut play = Play::new();
    let (_control, game) = play.host(1, "host");
    play.guest(&game, "guest");
    let site = Player::new();
    let ask = |note: &[u8]| [&b"RMHXSnonce123"[..], note].concat();
    let good = ask(&token("", 0, "", "stats", u64::MAX, SECRET));
    site.say(&good, play.port);
    let said = play.next(&site).expect("numbers");
    assert!(said.len() < good.len());
    assert_eq!(&said[..13], b"RMHXsnonce123");
    let numbers: Vec<u64> = said[13..].chunks(8).map(|n| u64::from_be_bytes(n.try_into().unwrap())).collect();
    assert_eq!(numbers, [1, 1, 3, 0, 0, 0]);

    for bad in [
        ask(&token("", 0, "", "stats", 1, SECRET)),
        ask(&token("", 0, "", "stats", u64::MAX, "another secret of thirty-two letters")),
        ask(&host_pass(1, "host")),
        ask(&guest_pass(1, "guest")),
        b"RMHXSshort".to_vec(),
    ] {
        site.say(&bad, play.port);
        assert_eq!(play.next(&site), None);
    }
    // The note for the numbers opens no line.
    site.pass(b'G', &token("world", 1, "", "stats", u64::MAX, SECRET), play.port);
    assert_eq!(play.next(&site), None);

    for near_by in ["127.0.0.1", "172.18.0.5", "10.0.0.7", "192.168.1.2"] {
        assert!(near(near_by.parse().unwrap()), "{near_by}");
    }
    for far in ["8.8.8.8", "172.32.0.1", "100.64.0.1", "::1"] {
        assert!(!near(far.parse().unwrap()), "{far}");
    }
}
