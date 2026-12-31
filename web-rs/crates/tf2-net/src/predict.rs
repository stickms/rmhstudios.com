//! Prediction of the local player (CPrediction): each command runs here the moment it is made, through the code that
//! the server runs. When a snapshot comes, the player is set to what the server says, and the commands the server has
//! not run yet run again. Where that ends somewhere else than before, the difference fades from the picture in a tenth
//! of a second, or, when it is more than a step, is jumped.
//!
//! The server runs a player's commands one a tick, so the one that is K after the last it has run is taken to run K
//! ticks after the snapshot. Weapons read their time from that.
//!
//! What the code says while it predicts (a shot's sound) is passed on the first time a command runs, never when it runs
//! again. The server leaves the player who made it out of those events, so nothing is heard twice.

use std::collections::VecDeque;

use source_formats::math::js;
use source_sim::Vec3;
use source_sim::net::snapshot::EntityState;
use source_sim::types::UserCmd;

use crate::snapshots::field;

/// cl_smoothtime, in seconds.
const SMOOTH: f64 = 0.1;
/// A longer correction is a teleport or a respawn.
const SNAP: f64 = 64.0;
/// Two seconds of commands.
const HISTORY: usize = 128;

/// The local player in a world of its own, which the simulation gives. That world decides nothing: no damage, no
/// spawning.
pub trait Predicted {
    /// What it says while a command runs.
    type Event;
    fn origin(&self) -> Vec3;
    /// Runs one command with the world at `tick` (its time is that many ticks), and sets the world's clock back.
    fn run(&mut self, cmd: &UserCmd, tick: i64) -> Vec<Self::Event>;
    /// The round's state, and who won, which say whether players may move and shoot.
    fn set_rules(&mut self, state: Option<i32>, winning_team: Option<i32>);
    /// Sets the player to what the server says of it and of its weapons, by slot.
    fn restore(&mut self, player: &EntityState, weapons: &[(usize, &EntityState)]);
}

/// What a snapshot says of us.
pub struct Authority<'a> {
    pub tick: f64,
    /// The last of our commands that the server has run.
    pub ack_cmd: f64,
    pub player: &'a EntityState,
    pub weapons: &'a [(usize, &'a EntityState)],
    pub rules: Option<&'a EntityState>,
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    cmd: UserCmd,
    /// Where the player was after it, as last predicted.
    origin: Vec3,
}

/// Something that was said by a command, and the how-manieth thing that was: no two are the same.
#[derive(Clone, Debug, PartialEq)]
pub struct Said<E> {
    pub command: i32,
    pub nth: usize,
    pub event: E,
}

#[derive(Debug)]
pub struct Prediction<P> {
    pub player: P,
    entries: VecDeque<Entry>,
    /// The newest snapshot's tick and the command it answers.
    authority: Option<(i64, i32)>,
    /// What is still wrong in the picture, and since when.
    error: Vec3,
    error_at: f64,
    /// How far off we were at the command the server answered last, and at the worst one.
    pub last_miss: f64,
    pub worst_miss: f64,
    /// How far the last answer moved where we are now.
    pub last_correction: f64,
    pub snaps: u32,
}

impl<P: Predicted> Prediction<P> {
    pub fn new(player: P) -> Self {
        Self {
            player,
            entries: VecDeque::new(),
            authority: None,
            error: Vec3::ZERO,
            error_at: 0.0,
            last_miss: 0.0,
            worst_miss: 0.0,
            last_correction: 0.0,
            snaps: 0,
        }
    }

    /// Commands the server has not answered.
    pub fn pending(&self) -> usize {
        self.entries.len()
    }

    /// Where a command was predicted to leave the player, while it is kept.
    pub fn origin_after(&self, command: i32) -> Option<Vec3> {
        self.entries.iter().find(|e| e.cmd.command_number == command).map(|e| e.origin)
    }

    fn tick_for(&self, cmd: &UserCmd) -> i64 {
        match self.authority {
            Some((tick, ack)) => tick + i64::from(cmd.command_number) - i64::from(ack),
            None => i64::from(cmd.tick_count),
        }
    }

    /// Predicts a new command, as [`crate::input::Sender::command`] gives it.
    pub fn add(&mut self, cmd: UserCmd) -> Vec<Said<P::Event>> {
        let number = cmd.command_number;
        let is_old = self.entries.back().is_some_and(|last| number <= last.cmd.command_number)
            || self.authority.map_or(number <= 0, |(_, ack)| number <= ack);
        if is_old {
            return Vec::new();
        }
        let said = self.player.run(&cmd, self.tick_for(&cmd));
        self.entries.push_back(Entry { cmd, origin: self.player.origin() });
        if self.entries.len() > HISTORY {
            self.entries.pop_front();
        }
        said.into_iter().enumerate().map(|(nth, event)| Said { command: number, nth, event }).collect()
    }

    /// The server's answer, with the time of the picture.
    pub fn reconcile(&mut self, auth: &Authority<'_>, now: f64) {
        // Numbers past what a command can have are nobody's.
        let ack = auth.ack_cmd.min(f64::from(i32::MAX)) as i32;
        let tick = auth.tick as i64;
        if self.authority.is_some_and(|(newest, _)| tick <= newest) {
            return;
        }
        let before = self.player.origin();
        let shown = self.offset(now);
        let number = |of: &EntityState, name: &str| field(of, name).map(|v| v.num());
        if let Some(predicted) = self.origin_after(ack) {
            let at = |name| number(auth.player, name).unwrap_or(0.0);
            let miss = predicted - Vec3::new(at("ox"), at("oy"), at("oz"));
            self.last_miss = js::hypot(&[miss.x, miss.y, miss.z]);
            self.worst_miss = js::max(self.worst_miss, self.last_miss);
        }
        if let Some(rules) = auth.rules {
            let whole = |name| number(rules, name).map(|n| n as i32);
            self.player.set_rules(whole("state"), whole("winningTeam"));
        }
        self.player.restore(auth.player, auth.weapons);
        while self.entries.front().is_some_and(|e| e.cmd.command_number <= ack) {
            self.entries.pop_front();
        }
        self.authority = Some((tick, ack));
        for at in 0..self.entries.len() {
            let Some(cmd) = self.entries.get(at).map(|e| e.cmd) else { break };
            self.player.run(&cmd, self.tick_for(&cmd));
            let origin = self.player.origin();
            if let Some(entry) = self.entries.get_mut(at) {
                entry.origin = origin;
            }
        }
        let off = before - self.player.origin();
        self.last_correction = js::hypot(&[off.x, off.y, off.z]);
        if self.last_correction > SNAP {
            self.error = Vec3::ZERO;
            self.snaps += 1;
        } else {
            self.error = Vec3::new(shown.x + off.x, shown.y + off.y, shown.z + off.z);
        }
        self.error_at = now;
    }

    /// What is left of the last correction in the picture.
    pub fn offset(&self, now: f64) -> Vec3 {
        let t = (now - self.error_at) / 1000.0 / SMOOTH;
        let k = if t >= 1.0 {
            0.0
        } else if t <= 0.0 {
            1.0
        } else {
            1.0 - t
        };
        Vec3::new(self.error.x * k, self.error.y * k, self.error.z * k)
    }

    /// Where to draw the player.
    pub fn shown_origin(&self, now: f64) -> Vec3 {
        self.offset(now) + self.player.origin()
    }

    /// Another match.
    pub fn reset(&mut self) {
        self.entries.clear();
        self.authority = None;
        self.error = Vec3::ZERO;
    }
}
