//! The listen server: a match in this browser, for play against bots and for a host between peers. The page sends it the
//! packets it would send a server, and gets the same snapshots and reliable batches back, so that offline play runs the
//! codecs, the prediction and the interpolation of online play.
//!
//! The match itself is behind [`Match`]. Loading it and writing it down take time, so the server asks for them
//! ([`Out::Load`], [`Out::WriteDown`]) and is told when they are done.

use crate::control::{Command, Joined, PlayerInfo, Summary};
use crate::runner::{Clock, TICK_MS};
use crate::session::{Ask, Packet, To};

/// The local player's id, when no checkpoint gives another.
pub const LOCAL_PLAYER: i32 = 1;
const SUMMARY_MS: f64 = 1000.0;
/// After somebody came, left or asked for something.
const SUMMARY_SOON_MS: f64 = 200.0;
/// What waits for a match that is loading. Its input is stale anyway.
const WAITING_MAX: usize = 1024;

/// The game, on the simulation's side. Nothing in it reads a clock: time is what [`Match::tick`] makes of it.
pub trait Match {
    fn add_player(&mut self, id: i32, info: &PlayerInfo);
    fn remove_player(&mut self, id: i32);
    /// One packed input packet, as its client sent it.
    fn on_input(&mut self, id: i32, packet: &[u8]);
    fn on_command(&mut self, id: i32, command: &Command);
    /// The player's client starts from nothing on the same seat: a full snapshot, the roster, commands from number 1.
    fn resync_player(&mut self, id: i32);
    /// Another map. [`Listen::level_changed`] is called when it is there.
    fn change_level(&mut self, map: &str);
    /// Where a restored match goes on.
    fn tick_count(&self) -> f64;
    fn tick(&mut self);
    /// Every packet since the last time.
    fn take_packets(&mut self) -> Vec<Packet>;
    fn summary(&mut self) -> Summary;
    /// Why the match cannot go on. Asked after everything that is asked of it.
    fn failure(&mut self) -> Option<String>;
}

/// What the match is created with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setup {
    /// The room's code, or any name.
    pub match_id: String,
    pub map: String,
    pub mode: String,
    pub name: String,
    pub max_players: i32,
}

/// How it is hosted.
#[derive(Clone, Debug, Default)]
pub struct Hosting {
    /// The heartbeat of a room between peers, and how often the match is written down for its successor (0 never).
    pub peers: Option<Beats>,
    /// The match comes from a checkpoint, which has the local player's seat in it.
    pub restored: bool,
    pub local_player: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beats {
    pub upkeep_ms: f64,
    pub checkpoint_ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// It could not be loaded.
    Map,
    /// It broke while it ran.
    Server,
}

/// For the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    /// Load the match and hand it to [`Listen::loaded`].
    Load(Setup),
    /// Write the match down ([`Listen::game`]) and say so ([`Listen::written_down`]).
    WriteDown,
    Joined(Joined),
    Snapshot(Vec<u8>),
    Events(Vec<u8>),
    Summary(Summary),
    /// One tick's packets for the remote players.
    Peers {
        tick: f64,
        packets: Vec<Packet>,
    },
    Upkeep,
    /// The match written down, for the successor.
    Checkpoint {
        data: Vec<u8>,
        tick: f64,
    },
    Closed(Failure, String),
}

#[derive(Debug)]
enum Told {
    Add(i32, PlayerInfo),
    Remove(i32),
    Input(i32, Vec<u8>),
    Command(i32, Command),
    Resync(i32),
    ChangeLevel(String),
}

pub struct Listen<M> {
    setup: Setup,
    hosting: Hosting,
    local: i32,
    game: Option<M>,
    /// What came while the match was loading.
    waiting: Vec<Told>,
    clock: Clock,
    tick: f64,
    summary_at: f64,
    changed: bool,
    started: bool,
    over: bool,
    held: bool,
    upkeep_at: Option<f64>,
    checkpoint_at: Option<f64>,
    writing: bool,
    round: Option<String>,
}

impl<M: Match> Default for Listen<M> {
    fn default() -> Self {
        Self {
            setup: Setup::default(),
            hosting: Hosting::default(),
            local: LOCAL_PLAYER,
            game: None,
            waiting: Vec::new(),
            clock: Clock::default(),
            tick: 0.0,
            summary_at: f64::NEG_INFINITY,
            changed: false,
            started: false,
            over: false,
            held: false,
            upkeep_at: None,
            checkpoint_at: None,
            writing: false,
            round: None,
        }
    }
}

impl<M: Match> Listen<M> {
    pub fn local_player(&self) -> i32 {
        self.local
    }

    /// The match, once it is loaded.
    pub fn game(&mut self) -> Option<&mut M> {
        self.game.as_mut()
    }

    pub fn clock(&self) -> &Clock {
        &self.clock
    }

    /// Starts a match with one person in it.
    pub fn start(&mut self, setup: Setup, hosting: Hosting, me: PlayerInfo, now: f64, out: &mut Vec<Out>) {
        if self.started {
            return;
        }
        self.started = true;
        self.local = hosting.local_player.unwrap_or(LOCAL_PLAYER);
        out.push(Out::Load(setup.clone()));
        self.setup = setup;
        self.waiting.push(if hosting.restored { Told::Resync(self.local) } else { Told::Add(self.local, me) });
        if let Some(beats) = hosting.peers {
            self.upkeep_at = Some(now + upkeep(beats));
            self.checkpoint_at = checkpoint(beats).map(|ms| now + ms);
        }
        self.hosting = hosting;
    }

    /// The match [`Out::Load`] asked for, or why there is none.
    pub fn loaded(&mut self, game: Result<M, String>, now: f64, out: &mut Vec<Out>) {
        if self.over || !self.started || self.game.is_some() {
            return;
        }
        match game {
            Err(why) => self.fail(Failure::Map, why, out),
            Ok(game) => {
                self.tick = game.tick_count();
                self.game = Some(game);
                for told in std::mem::take(&mut self.waiting) {
                    self.tell(told, out);
                }
                if self.over {
                    return;
                }
                let s = &self.setup;
                out.push(Out::Joined(Joined {
                    code: s.match_id.clone(),
                    player_id: self.local,
                    map: s.map.clone(),
                    mode: s.mode.clone(),
                    name: s.name.clone(),
                    max_players: s.max_players,
                    server_tick: self.tick,
                    tick_interval: TICK_MS / 1000.0,
                }));
                self.changed = true;
                self.clock.start(now);
            }
        }
    }

    fn fail(&mut self, why: Failure, text: String, out: &mut Vec<Out>) {
        self.drop_match();
        out.push(Out::Closed(why, text));
    }

    fn drop_match(&mut self) {
        self.over = true;
        self.game = None;
        self.waiting.clear();
        self.clock.stop();
    }

    fn tell(&mut self, told: Told, out: &mut Vec<Out>) {
        if self.over || !self.started {
            return;
        }
        let Some(game) = &mut self.game else {
            if self.waiting.len() < WAITING_MAX || !matches!(told, Told::Input(..)) {
                self.waiting.push(told);
            }
            return;
        };
        self.changed |= matches!(told, Told::Add(..) | Told::Remove(_) | Told::Command(..));
        match told {
            Told::Add(id, info) => game.add_player(id, &info),
            Told::Remove(id) => game.remove_player(id),
            Told::Input(id, packet) => game.on_input(id, &packet),
            Told::Command(id, command) => game.on_command(id, &command),
            Told::Resync(id) => game.resync_player(id),
            Told::ChangeLevel(map) => game.change_level(&map),
        }
        if let Some(why) = game.failure() {
            self.fail(Failure::Server, why, out);
        }
    }

    // ── From the page ───────────────────────────────────────────────────────────────────────────────────────────────

    /// The local player's input. Held still, the match hears none of it.
    pub fn input(&mut self, packet: &[u8], out: &mut Vec<Out>) {
        if !self.held {
            self.tell(Told::Input(self.local, packet.to_vec()), out);
        }
    }

    pub fn command(&mut self, command: Command, out: &mut Vec<Out>) {
        self.tell(Told::Command(self.local, command), out);
    }

    /// The pause menu, when nobody else is there: the match stands exactly where it is.
    pub fn pause(&mut self, paused: bool, now: f64) {
        self.held = paused;
        if self.clock.is_paused() != paused {
            self.clock.pause(paused);
            if !paused && self.game.is_some() {
                self.clock.start(now);
            }
        }
    }

    pub fn set_timescale(&mut self, scale: f64) {
        self.clock.set_scale(scale);
    }

    /// `changelevel`, for a map the caller knows.
    pub fn change_level(&mut self, map: &str, out: &mut Vec<Out>) {
        self.tell(Told::ChangeLevel(map.to_owned()), out);
    }

    pub fn level_changed(&mut self) {
        self.changed = true;
    }

    /// What a remote player asks, checked by the session. Nobody speaks for the local player.
    pub fn peer(&mut self, ask: Ask, out: &mut Vec<Out>) {
        let (id, told) = match ask {
            Ask::Add(id, info) => (id, Told::Add(id, info)),
            Ask::Remove(id) => (id, Told::Remove(id)),
            Ask::Input(id, packet) => (id, Told::Input(id, packet)),
            Ask::Command(id, command) => (id, Told::Command(id, command)),
            Ask::Resync(id) => (id, Told::Resync(id)),
        };
        if id != self.local {
            self.tell(told, out);
        }
    }

    /// Asks for the match to be written down, unless it is being.
    pub fn write_down(&mut self, out: &mut Vec<Out>) {
        if self.game.is_some() && !self.writing {
            self.writing = true;
            out.push(Out::WriteDown);
        }
    }

    /// The match as it was at `tick`, or nothing when it could not be written down this time.
    pub fn written_down(&mut self, packed: Option<(Vec<u8>, f64)>, out: &mut Vec<Out>) {
        self.writing = false;
        if let Some((data, tick)) = packed {
            out.push(Out::Checkpoint { data, tick });
        }
    }

    pub fn stop(&mut self) {
        self.upkeep_at = None;
        self.checkpoint_at = None;
        self.drop_match();
    }

    // ── Time ────────────────────────────────────────────────────────────────────────────────────────────────────────

    /// When [`Listen::wake`] has something to do.
    pub fn wake_at(&self) -> Option<f64> {
        [self.upkeep_at, self.checkpoint_at, self.clock.wake_at()].into_iter().flatten().min_by(f64::total_cmp)
    }

    /// Does all that is due, what was due first before the rest.
    pub fn wake(&mut self, now: f64, out: &mut Vec<Out>) {
        while let Some(at) = self.wake_at().filter(|at| *at <= now) {
            let beats = self.hosting.peers;
            if self.clock.wake_at() == Some(at) {
                self.pump(now, out);
            } else if self.upkeep_at == Some(at) {
                self.upkeep_at = beats.map(|beats| now + upkeep(beats));
                out.push(Out::Upkeep);
            } else {
                self.checkpoint_at = beats.and_then(checkpoint).map(|ms| now + ms);
                self.write_down(out);
            }
        }
    }

    fn pump(&mut self, now: f64, out: &mut Vec<Out>) {
        let due = self.clock.due(now);
        let pace = self.clock.pace();
        for _ in 0..due {
            self.run_tick(out);
            self.clock.ran(pace);
        }
        let since = now - self.summary_at;
        if since >= SUMMARY_MS || (self.changed && since >= SUMMARY_SOON_MS) {
            self.summary_at = now;
            self.changed = false;
            self.say_summary(out);
        }
        if self.game.is_some() {
            self.clock.plan(now);
        } else {
            self.clock.stop();
        }
    }

    fn run_tick(&mut self, out: &mut Vec<Out>) {
        let Some(game) = &mut self.game else { return };
        game.tick();
        self.tick += 1.0;
        let packets = game.take_packets();
        if let Some(why) = game.failure() {
            return self.fail(Failure::Server, why, out);
        }
        let ours = |to: To| to == To::All || to == To::Player(self.local);
        let remote: Vec<Packet> = packets.iter().filter(|p| p.to != To::Player(self.local)).cloned().collect();
        let own = packets.into_iter().filter(|p| ours(p.to));
        out.extend(own.map(|p| if p.reliable { Out::Events(p.data) } else { Out::Snapshot(p.data) }));
        if !remote.is_empty() {
            out.push(Out::Peers { tick: self.tick, packets: remote });
        }
    }

    fn say_summary(&mut self, out: &mut Vec<Out>) {
        let Some(game) = &mut self.game else { return };
        let summary = game.summary();
        if let Some(why) = game.failure() {
            return self.fail(Failure::Server, why, out);
        }
        // A new round, or a new map, is worth writing down: the successor goes on from there.
        let round = format!("{}:{}", summary.map, summary.round.as_ref().map_or("", |r| &r.state));
        out.push(Out::Summary(summary));
        if self.hosting.peers.is_some() && self.round.as_ref().is_some_and(|had| *had != round) {
            self.write_down(out);
        }
        self.round = Some(round);
    }
}

fn upkeep(beats: Beats) -> f64 {
    beats.upkeep_ms.max(20.0)
}

fn checkpoint(beats: Beats) -> Option<f64> {
    (beats.checkpoint_ms > 0.0).then(|| beats.checkpoint_ms.max(250.0))
}
