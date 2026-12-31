//! An offline match from the player's side: the listen server runs it with nine bots, and the player walks, buys and
//! shoots ahead of it, through the packets that a match over the network has.

mod common;

use common::Room;
use cs_client::bots::Crew;
use cs_client::game::{CsGame, Rules};
use cs_client::hud::Phase;
use cs_client::net::{Happened, Net};
use cs_client::predict::CsPredicted;
use source_server::level::Level;
use source_sim::Vec3;
use source_sim::events::SimEvent;
use source_sim::net::lobby::{Arg, ExtraCommand};
use source_sim::types::UserCmd;
use tf2_net::control::{Command, PlayerInfo};
use tf2_net::listen::{Hosting, Listen, Out, Setup};

struct Page {
    room: Room,
    listen: Listen<CsGame>,
    net: Net,
    now: f64,
    deathmatch: bool,
    owed: f64,
}

impl Page {
    fn open(mode: &str, difficulty: i32) -> Self {
        let room = Room::read();
        let mut listen = Listen::default();
        let mut out = Vec::new();
        let me = PlayerInfo { name: "Ada".into(), ..PlayerInfo::default() };
        let setup = Setup { map: "de_dust2".into(), mode: mode.into(), max_players: 24, ..Setup::default() };
        listen.start(setup, Hosting::default(), me, 0.0, &mut out);
        assert!(matches!(out.as_slice(), [Out::Load(_)]));
        let rules = Rules {
            map: "de_dust2".into(),
            mode: mode.into(),
            name: "Offline".into(),
            max_players: 24,
            bots: 9,
            difficulty,
            seed: 7,
            owner: 1,
        };
        let level = Level { map: room.map(), entities: room.entities.clone(), pvs: None };
        let game = CsGame::new(&rules, level, &room.items, Crew::with_mesh(room.nav.clone()));
        let mut page = Self { room, listen, net: Net::default(), now: 0.0, deathmatch: mode == "dm", owed: 0.0 };
        let mut out = Vec::new();
        page.listen.loaded(Ok(game), 0.0, &mut out);
        page.take(out);
        page
    }

    fn take(&mut self, out: Vec<Out>) {
        for one in out {
            match one {
                Out::Snapshot(bytes) => self.net.snapshot(&bytes, self.now),
                Out::Events(bytes) => self.net.reliable(&bytes, self.now),
                Out::Closed(_, why) => panic!("{why}"),
                _ => {}
            }
        }
        if self.net.wants_prediction() {
            let (map, entities) = (self.room.map(), self.room.entities.clone());
            let player =
                CsPredicted::new(map, entities, self.deathmatch, self.room.items.clone(), self.net.seed(), "Ada");
            self.net.predict(player.unwrap());
        }
    }

    /// One picture, 10 ms after the last.
    fn frame(&mut self, made: UserCmd) {
        self.now += 10.0;
        self.net.now += 0.01;
        let mut out = Vec::new();
        self.listen.wake(self.now, &mut out);
        self.take(out);
        self.net.server_time = self.net.clock.server_time(self.now);
        self.owed += 10.0;
        while self.owed >= 15.0 {
            self.owed -= 15.0;
            let tick = (self.net.server_time / 0.015).floor();
            if let Some(packet) = self.net.command(tick, UserCmd { view_angles: self.net.view_angles, ..made }) {
                let mut out = Vec::new();
                self.listen.input(&packet, &mut out);
                self.take(out);
            }
        }
    }

    fn buy(&mut self, item: &str) {
        let args = vec![Arg::Str(item.into())];
        let mut out = Vec::new();
        self.listen.command(Command::Extra(ExtraCommand { command: "buy".into(), args }), &mut out);
        self.take(out);
    }
}

#[test]
fn a_match_is_played_from_the_first_purchase_to_the_kills() {
    let mut page = Page::open("de", 1);
    for _ in 0..100 {
        page.frame(UserCmd::default());
    }
    assert!(page.net.alive() && page.net.snap.roster.len() == 10);
    let items = page.room.items.clone();
    let (state, hud) = page.net.hud(&items, "de_dust2", true, 60.0, 0.0);
    let hud = hud.unwrap();
    assert_eq!((hud.phase, hud.can_buy, hud.money), (Phase::Freeze, true, 800.0));
    assert_eq!(state.scoreboard.iter().filter(|row| row.bot).count(), 9);
    page.buy("vest");
    for _ in 0..20 {
        page.frame(UserCmd::default());
    }
    let (_, hud) = page.net.hud(&items, "de_dust2", true, 60.0, 0.0);
    let hud = hud.unwrap();
    assert_eq!((hud.money, hud.armor), (150.0, 100.0));
    // What costs more than there is, is not had.
    page.buy("ak47");
    let (mut shots, mut kills, mut rounds, mut worst) = (0, 0, 0, 0.0_f64);
    for frame in 0..12_000 {
        let turn = f64::from(frame % 400) * 0.9 - 180.0;
        page.net.view_angles = Vec3::new(0.0, turn, 0.0);
        let walks = f64::from(frame % 300 < 200) * 450.0;
        let shoots = u32::from(frame % 90 < 2);
        page.frame(UserCmd { forward_move: walks, buttons: shoots, ..UserCmd::default() });
        for happened in std::mem::take(&mut page.net.happened) {
            match happened {
                Happened::Own(SimEvent::Sound(sound)) if sound.name.contains("Single") => shots += 1,
                Happened::Event(SimEvent::Death(_), _) => kills += 1,
                Happened::Event(SimEvent::Other(event), _) if event.kind == "cs_round" => rounds += 1,
                _ => {}
            }
        }
        if let Some(ahead) = &page.net.prediction {
            worst = worst.max(ahead.last_miss);
        }
    }
    let stats = page.net.snap.stats;
    println!("{shots} shots, {kills} kills, {rounds} of a round, {worst} units off, {stats:?}");
    assert!(kills > 5 && rounds > 2);
    assert_eq!((stats.malformed, stats.bad_reliable, stats.unknown_schema), (0, 0, 0));
    // A spawn moves the player, and other players are in the way; its own steps are right.
    assert!(page.net.prediction.as_ref().unwrap().last_miss < 1.0);
}

#[test]
fn deathmatch_brings_everybody_back() {
    let mut page = Page::open("dm", 3);
    let mut own = 0;
    for _ in 0..6000 {
        page.frame(UserCmd::default());
        for happened in std::mem::take(&mut page.net.happened) {
            if let Happened::Event(SimEvent::Spawn { player, .. }, _) = happened
                && player == page.net.local()
            {
                own += 1;
            }
        }
    }
    let items = page.room.items.clone();
    let (state, hud) = page.net.hud(&items, "de_dust2", true, 60.0, 0.0);
    assert!(hud.unwrap().deathmatch && own >= 2, "came back {own} times");
    assert!(state.scoreboard.iter().map(|row| row.kills).sum::<f64>() > 10.0);
}

#[test]
fn the_menu_holds_the_match() {
    let mut page = Page::open("de", 0);
    for _ in 0..50 {
        page.frame(UserCmd::default());
    }
    page.listen.pause(true, page.now);
    let tick = page.net.snap.ack_tick();
    for _ in 0..100 {
        page.frame(UserCmd::default());
    }
    assert!(page.net.snap.ack_tick() <= tick + 2.0);
    page.listen.pause(false, page.now);
    for _ in 0..50 {
        page.frame(UserCmd::default());
    }
    assert!(page.net.snap.ack_tick() > tick + 20.0);
}
