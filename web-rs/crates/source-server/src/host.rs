//! `server/tf2-match-host.ts`: the real game behind the [`MatchHost`] seam: a game world on a loaded map, humans and
//! bots in it, user commands in, and per-client snapshots and reliable event batches out.
//!
//! One `tick()` is 15 ms of game time, in the SDK's order: bots think; each human's queued commands go to the world,
//! at most what its budget allows (a human with nothing queued is not simulated that tick); the world steps; events
//! are encoded once and routed; every second tick each client gets a snapshot against the one it acknowledged.
//!
//! Another game on the engine is hosted through [`HostGame`] (Counter-Strike's is `source-cs`'s `CsMatchHost`).
//!
//! The developer console (`console/tf2-server.ts`), the TFBots (`bots/`), loadouts beyond stock and the HUD test
//! are not here: their commands go unanswered, and bots stand where they spawned unless a brain is given.

use crate::level::Level;
use source_sim::Vec3;
use source_sim::constants::*;
use source_sim::game::buildings;
use source_sim::game::checkpoint::CheckpointError;
use source_sim::game::player;
use source_sim::game::rules::{RulesOptions, RulesWorld};
use source_sim::game::weapons;
use source_sim::game::world::{World, WorldOptions};
use source_sim::net::bitbuf::BitWriter;
use source_sim::net::event_codec::{WireEvent, write_event};
use source_sim::net::lobby::{Arg, ExtraCommand};
use source_sim::net::protocol::{Hello, PlayerInfo as RosterRow, ReliableWriter, ScoreRow};
use source_sim::net::snapshot::{
    CapturedFrame, ClientSnapshotState, EncodeParams, EncodedEvent, Pvs, SNAPSHOT_MAX_BYTES, SnapshotViewer,
    encode_snapshot,
};
use source_sim::net::string_table::ServerStringTable;
use source_sim::net::usercmd_codec::decode_input_packet;
use source_sim::types::{NO_ENTITY, UserCmd};
use std::collections::{BTreeMap, VecDeque};

/// Ticks between snapshots: 33.3 Hz.
pub const SNAPSHOT_INTERVAL_TICKS: i64 = 2;
/// Commands a player may bank while idle or stalled.
pub const COMMAND_BUDGET_MAX: i32 = 8;
/// Queued commands beyond this are dropped oldest first (a client running fast).
pub const COMMAND_QUEUE_MAX: usize = 16;
pub const SCORES_INTERVAL_TICKS: i64 = 66;
/// Spam guard on voice commands, seconds.
pub const VOICE_COOLDOWN: f64 = 1.0;
/// Longest name a player keeps (MAX_PLAYER_NAME_LENGTH).
pub const NAME_MAX_LENGTH: usize = 32;

/// TF2's bot name list, a few of them.
const BOT_NAMES: [&str; 29] = [
    "A Professional With Standards",
    "AimBot",
    "AmNot",
    "Archimedes!",
    "BeepBeepBoop",
    "Big Mean Muther Hubbard",
    "Black Market Business",
    "Botsy McBotsface",
    "Chucklenuts",
    "Crazed Gunman",
    "CreditToTeam",
    "Delicious Cake",
    "Divide by Zero",
    "Dog",
    "Force of Nature",
    "Freakin Unbelievable",
    "Gentlemanne of Leisure",
    "GENTLE MANNE of LEISURE",
    "Hat-Wearing MAN",
    "Herr Doktor",
    "H@XX0RZ",
    "Hostage",
    "Kill Me",
    "Mann Co. Supply Crate Key",
    "Me",
    "Mega Baboon",
    "Ninja",
    "Numnutz",
    "Pow!",
];

/// The voice menus: the line each slot says.
pub const VOICE_MENU: [[&str; 8]; 3] = [
    ["Medic!", "Thanks!", "Go! Go! Go!", "Move Up!", "Go Left", "Go Right", "Yes", "No"],
    [
        "Incoming",
        "Spy!",
        "Sentry Ahead!",
        "Teleporter Here",
        "Dispenser Here",
        "Sentry Here",
        "Activate Charge!",
        "MEDIC: ÜberCharge Ready",
    ],
    ["Help!", "Battle Cry", "Cheers", "Jeers", "Positive", "Negative", "Nice Shot", "Good Job"],
];

/// What a match is created with; checked by whoever creates it.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct MatchOptions {
    pub map: String,
    /// The map's mode on the map list: what a map that shows none plays.
    pub mode: String,
    pub max_players: usize,
    pub bot_count: usize,
    pub instant_respawn: bool,
    pub name: String,
    /// Seed of the match's random streams.
    pub seed: u32,
    /// Put joining humans on the smaller team at once, and give them a random class.
    pub auto_team: bool,
    pub auto_class: bool,
}

impl Default for MatchOptions {
    fn default() -> Self {
        Self {
            map: String::new(),
            mode: String::new(),
            max_players: 24,
            bot_count: 0,
            instant_respawn: false,
            name: String::new(),
            seed: 1,
            auto_team: false,
            auto_class: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PlayerInfo {
    pub name: String,
    /// Straight to the spectators.
    pub spectate: bool,
}

/// The control-plane commands of a player, as `net::lobby` let them through. There is no loadout command: the
/// item catalog is not here, so one is refused at the door.
#[derive(Clone, Debug, PartialEq)]
pub enum MatchCommand {
    /// One of `lobby::TEAM_CHOICES`.
    Team(String),
    /// One of `lobby::CLASS_CHOICES`.
    Class(String),
    /// Chat is delivered by the door; the host has nothing to do with it.
    Chat {
        text: String,
        team_only: bool,
    },
    Voice {
        menu: i64,
        item: i64,
    },
    Extra(ExtraCommand),
}

/// One packet to deliver to a player (by the id it was added with).
#[derive(Clone, Debug, PartialEq)]
pub struct OutgoingPacket {
    pub to: i32,
    /// A reliable batch, in order and never dropped; else a snapshot, which may be.
    pub reliable: bool,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct PlayerSummary {
    /// The id it was added with; a bot's is minus its entity.
    pub id: i32,
    pub entity: i32,
    pub name: String,
    pub team: i32,
    pub cls: i32,
    pub score: f64,
    pub bot: bool,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct RoomSummary {
    pub map: String,
    pub mode: String,
    pub tick: i64,
    pub players: Vec<PlayerSummary>,
    /// [RED, BLU].
    pub team_scores: [f64; 2],
    pub state: &'static str,
    pub time_left: Option<f64>,
}

/// The seam between the network and the simulation. Everything happens synchronously inside these calls; a host
/// never reads the wall clock.
pub trait MatchHost {
    fn add_player(&mut self, id: i32, info: PlayerInfo);
    fn remove_player(&mut self, id: i32);
    /// One input packet as the player's client sent it.
    fn on_input(&mut self, id: i32, packet: &[u8]);
    fn on_command(&mut self, id: i32, cmd: MatchCommand);
    /// The player's client starts over on the same seat.
    fn resync_player(&mut self, id: i32);
    fn tick(&mut self);
    fn drain_outgoing(&mut self) -> Vec<OutgoingPacket>;
    /// No humans.
    fn is_empty(&self) -> bool;
    fn summary(&self) -> RoomSummary;
    fn tick_count(&self) -> i64;
}

/// Drives a bot: one command a tick.
pub trait BotBrain {
    fn think(&mut self, world: &World, entity: i32) -> UserCmd;
}

/// Stands where it spawned, looking ahead.
pub struct StandStillBrain;

impl BotBrain for StandStillBrain {
    fn think(&mut self, world: &World, entity: i32) -> UserCmd {
        UserCmd { view_angles: world.tf_player(entity).map_or(Vec3::ZERO, |p| p.eye_angles), ..UserCmd::default() }
    }
}

pub type BrainFactory = fn(i32) -> Box<dyn BotBrain>;

/// All the bots of a match, where they share something (a navigation mesh) or change the world as they think. It
/// drives them in place of the brains (`Tf2MatchHost::set_bot_driver`).
pub trait BotDriver {
    /// A bot has an entity and no team yet; or was there when the driver came. 0 easy, 1 normal, 2 hard, 3 expert.
    fn added(&mut self, world: &mut World, entity: i32, difficulty: i32);
    fn left(&mut self, _entity: i32) {}
    /// Another map: every bot has left, and new ones come after this.
    fn new_level(&mut self, _world: &mut World) {}
    /// One command a tick for each bot, in the order they came.
    fn think(&mut self, world: &mut World, entity: i32) -> UserCmd;
}

/// What the host reads of a player.
#[derive(Clone, Debug)]
pub struct HostPlayer {
    pub name: String,
    pub is_bot: bool,
    pub class: i32,
    pub stats: player::PlayerStats,
    pub score: f64,
    pub dominating: usize,
    /// The eye it sees with, not its observer target's.
    pub eye: Vec3,
    pub observer_target: i32,
}

/// Another game on the engine behind this host (Counter-Strike's `CsMatchHost`). TF2's part is the host's own.
pub trait HostGame: Send + Sync {
    /// The world a level plays in; `previous` is the world before a level change.
    fn create_world(&self, level: Level, options: &MatchOptions, start_tick: i64, previous: Option<&World>) -> World;
    fn add_player(&self, world: &mut World, name: &str, bot: bool) -> Option<i32>;
    fn remove_player(&self, world: &mut World, id: i32);
    fn queue_command(&self, world: &mut World, id: i32, cmd: UserCmd);
    fn step(&self, world: &mut World);
    fn capture(&self, world: &mut World, tick: f64, pvs: Option<&dyn Pvs>, previous: &CapturedFrame) -> CapturedFrame;
    fn player(&self, world: &World, id: i32) -> Option<HostPlayer>;
    /// What an input packet said of the connection.
    fn set_connection(&self, world: &mut World, id: i32, latency: Option<f64>, lerp_ticks: f64);
    /// No command came for this tick: the player is not simulated in it.
    fn set_frozen(&self, world: &mut World, id: i32, frozen: bool);
    /// A free observer, before a side is picked.
    fn roam(&self, world: &mut World, id: i32);
    /// One of `lobby::TEAM_CHOICES`. The game has no classes to pick: who joins a side can play.
    fn join_team(&self, world: &mut World, id: i32, choice: &str);
    /// Seconds on the HUD's clock.
    fn round_time_left(&self, world: &World) -> Option<f64>;
}

/// Another game, or `None` for TF2.
pub type Game = Option<&'static dyn HostGame>;

pub fn stand_still(_entity: i32) -> Box<dyn BotBrain> {
    Box::new(StandStillBrain)
}

pub(crate) struct HumanClient {
    pub(crate) entity: i32,
    pub(crate) snap: ClientSnapshotState,
    /// Decoded, not yet run.
    queue: VecDeque<UserCmd>,
    last_queued: i32,
    /// Highest command number given to the world (the snapshot's ack).
    last_run: i32,
    budget: i32,
    reliable: Vec<EncodedEvent>,
    needs_hello: bool,
    needs_roster: bool,
    pub(crate) last_voice_at: f64,
    /// Smoothed round trip, seconds.
    pub(crate) rtt: f64,
    pub bad_packets: u64,
}

impl HumanClient {
    fn new(entity: i32) -> Self {
        Self {
            entity,
            snap: ClientSnapshotState::default(),
            queue: VecDeque::new(),
            last_queued: 0,
            last_run: 0,
            budget: 1,
            reliable: Vec::new(),
            needs_hello: true,
            needs_roster: true,
            last_voice_at: -1000.0,
            rtt: 0.1,
            bad_packets: 0,
        }
    }
}

pub(crate) struct BotClient {
    brain: Box<dyn BotBrain>,
    pub(crate) command_number: i32,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct HostState {
    options: MatchOptions,
    /// (id, entity, last voice, round trip).
    humans: Vec<(i32, i32, f64, f64)>,
    /// (entity, command number).
    bots: Vec<(i32, i32)>,
    next_bot_name: usize,
    world: Vec<u8>,
}

pub struct Tf2MatchHost {
    pub world: World,
    game: Game,
    pub options: MatchOptions,
    /// The longest snapshot in bytes. A room between browsers sends shorter ones (`tf2_net::wire::PEER_SNAPSHOT_MAX`).
    pub snapshot_max_bytes: usize,
    pvs: Option<Box<dyn Pvs>>,
    /// By the id the player was added with, ascending.
    pub(crate) humans: BTreeMap<i32, HumanClient>,
    /// By entity, in the order they came: the first of them goes when a human needs the seat.
    pub(crate) bots: Vec<(i32, BotClient)>,
    brains: BrainFactory,
    driver: Option<Box<dyn BotDriver>>,
    /// Of bots still to come: 0 easy, 1 normal, 2 hard, 3 expert.
    pub bot_difficulty: i32,
    strings: ServerStringTable,
    captured: CapturedFrame,
    writer: ReliableWriter,
    event_writer: BitWriter,
    outgoing: Vec<OutgoingPacket>,
    /// Who came (true) or went, by entity.
    roster: Vec<(i32, bool)>,
    pub(crate) next_bot_name: usize,
}

/// A team by the name it is asked for with.
fn team_choice(team: i32) -> Option<&'static str> {
    match team {
        TF_TEAM_RED => Some("red"),
        TF_TEAM_BLUE => Some("blue"),
        TEAM_SPECTATOR => Some("spectator"),
        _ => None,
    }
}

/// The mode names the simulation knows.
fn mode_name(mode: &str) -> Option<&'static str> {
    ["ctf", "cp", "cp_ad", "koth", "pl", "arena"].into_iter().find(|&m| m == mode)
}

/// Drops control characters and caps the length.
pub fn sanitize_name(name: &str) -> String {
    let clean: String = name.chars().filter(|&c| c >= ' ' && c != '\u{7f}').collect();
    clean.trim().chars().take(NAME_MAX_LENGTH).collect()
}

/// The world a level plays in, its mode installed; `previous` is the world before a level change.
pub fn create_world(
    level: Level,
    options: &MatchOptions,
    start_tick: i64,
    previous: Option<&World>,
) -> (World, Option<Box<dyn Pvs>>) {
    let previous_rules = previous.and_then(|w| w.rules()).map(|r| r.options);
    let rules =
        previous_rules.unwrap_or(RulesOptions { instant_respawn: options.instant_respawn, ..RulesOptions::default() });
    let mut world = World::new(
        level.map,
        level.entities,
        WorldOptions {
            seed: if options.seed == 0 { 1 } else { options.seed as i32 },
            friendly_fire: previous.is_some_and(|w| w.options.friendly_fire),
            start_tick,
            ..WorldOptions::default()
        },
        rules,
        &[],
    );
    world.set_game_mode_for_map(mode_name(&options.mode));
    (world, level.pvs)
}

/// `create_world` of whichever game it is.
fn game_world(
    game: Game,
    mut level: Level,
    options: &MatchOptions,
    start_tick: i64,
    previous: Option<&World>,
) -> (World, Option<Box<dyn Pvs>>) {
    let Some(game) = game else { return create_world(level, options, start_tick, previous) };
    let pvs = level.pvs.take();
    (game.create_world(level, options, start_tick, previous), pvs)
}

impl Tf2MatchHost {
    pub fn new(options: MatchOptions, level: Level) -> Self {
        let (world, pvs) = create_world(level, &options, 0, None);
        Self::with_world(options, world, pvs, stand_still)
    }

    /// A host over a world already made (its mode installed).
    pub fn with_world(options: MatchOptions, world: World, pvs: Option<Box<dyn Pvs>>, brains: BrainFactory) -> Self {
        Self::with_game(None, options, world, pvs, brains)
    }

    /// A host of a game over a world of it.
    pub fn with_game(
        game: Game,
        options: MatchOptions,
        world: World,
        pvs: Option<Box<dyn Pvs>>,
        brains: BrainFactory,
    ) -> Self {
        let mut host = Self {
            world,
            game,
            options,
            snapshot_max_bytes: SNAPSHOT_MAX_BYTES,
            pvs,
            humans: BTreeMap::new(),
            bots: Vec::new(),
            brains,
            driver: None,
            bot_difficulty: 1,
            strings: ServerStringTable::default(),
            captured: CapturedFrame::default(),
            writer: ReliableWriter::default(),
            event_writer: BitWriter::default(),
            outgoing: Vec::new(),
            roster: Vec::new(),
            next_bot_name: 0,
        };
        host.rebalance_bots();
        host
    }

    /// The entity of a human.
    pub fn entity_of(&self, id: i32) -> Option<i32> {
        self.humans.get(&id).map(|c| c.entity)
    }

    /// The last command number run for a human.
    pub fn last_command_run(&self, id: i32) -> i32 {
        self.humans.get(&id).map_or(0, |c| c.last_run)
    }

    /// (id, entity, round trip in seconds) of every human, by id.
    pub fn humans(&self) -> Vec<(i32, i32, f64)> {
        self.humans.iter().map(|(&id, c)| (id, c.entity, c.rtt)).collect()
    }

    /// Hands the bots, those already here too, to a driver.
    pub fn set_bot_driver(&mut self, mut driver: Box<dyn BotDriver>) {
        for (entity, _) in &self.bots {
            driver.added(&mut self.world, *entity, self.bot_difficulty);
        }
        self.driver = Some(driver);
    }

    /// The bots' entities, in the order they came.
    pub fn bots(&self) -> Vec<i32> {
        self.bots.iter().map(|b| b.0).collect()
    }

    /// A player of whichever game this is.
    pub fn player(&self, entity: i32) -> Option<HostPlayer> {
        if let Some(game) = self.game {
            return game.player(&self.world, entity);
        }
        let p = self.world.tf_player(entity)?;
        Some(HostPlayer {
            name: p.name.clone(),
            is_bot: p.is_bot,
            class: p.player_class,
            stats: p.stats,
            score: player::calc_player_score(&p.stats),
            dominating: p.dominating.len(),
            eye: player::eye_position(&self.world, entity),
            observer_target: p.observer_target,
        })
    }

    fn add_entity(&mut self, name: &str, bot: bool) -> Option<i32> {
        match self.game {
            Some(game) => game.add_player(&mut self.world, name, bot),
            None => self.world.add_player(name, bot),
        }
    }

    fn remove_entity(&mut self, entity: i32) {
        match self.game {
            Some(game) => game.remove_player(&mut self.world, entity),
            None => self.world.remove_player(entity),
        }
    }

    fn queue_command(&mut self, entity: i32, cmd: UserCmd) {
        match self.game {
            Some(game) => game.queue_command(&mut self.world, entity, cmd),
            None => self.world.queue_command(entity, cmd),
        }
    }

    fn set_frozen(&mut self, entity: i32, frozen: bool) {
        if let Some(game) = self.game {
            game.set_frozen(&mut self.world, entity, frozen);
        } else if let Some(p) = self.world.tf_player_mut(entity) {
            p.frozen = frozen;
        }
    }

    pub fn player_count(&self) -> usize {
        self.humans.len() + self.bots.len()
    }

    fn team(&self, entity: i32) -> i32 {
        self.world.entity(entity).map_or(TEAM_UNASSIGNED, |e| e.team)
    }

    fn team_sizes(&self) -> [i32; 2] {
        let mut sizes = [0; 2];
        for p in self.world.players() {
            match p.team {
                TF_TEAM_RED => sizes[0] += 1,
                TF_TEAM_BLUE => sizes[1] += 1,
                _ => {}
            }
        }
        sizes
    }

    /// The team an auto-assign picks: fewer players, then the losing team, then RED.
    fn smaller_team(&self, exclude: Option<i32>) -> i32 {
        let [mut red, mut blue] = self.team_sizes();
        match exclude.map(|e| self.team(e)) {
            Some(TF_TEAM_RED) => red -= 1,
            Some(TF_TEAM_BLUE) => blue -= 1,
            _ => {}
        }
        if red != blue {
            return if red < blue { TF_TEAM_RED } else { TF_TEAM_BLUE };
        }
        let scores = self.world.rules().map_or([0.0; 4], |r| r.team_scores);
        let (r, b) = (scores[TF_TEAM_RED as usize], scores[TF_TEAM_BLUE as usize]);
        if r > b { TF_TEAM_BLUE } else { TF_TEAM_RED }
    }

    fn join_team(&mut self, entity: i32, choice: &str) {
        if let Some(game) = self.game {
            return game.join_team(&mut self.world, entity, choice);
        }
        let current = self.team(entity);
        let team = match choice {
            "red" => TF_TEAM_RED,
            "blue" => TF_TEAM_BLUE,
            "spectator" => TEAM_SPECTATOR,
            _ if current == TF_TEAM_RED || current == TF_TEAM_BLUE => self.smaller_team(Some(entity)),
            _ => self.smaller_team(None),
        };
        if team != current {
            self.world.with_rules(|w, rules| player::request_team(w, rules, entity, team));
        }
    }

    fn join_class(&mut self, entity: i32, choice: &str) {
        if self.game.is_some() {
            return;
        }
        let team = self.team(entity);
        if team != TF_TEAM_RED && team != TF_TEAM_BLUE {
            return;
        }
        let mut class = CLASS_NAMES.iter().position(|&c| c == choice).map_or(0, |i| i as i32);
        if class <= 0 || class >= TF_CLASS_COUNT {
            class = self.world.random.random_int(1, TF_CLASS_COUNT - 1);
        }
        self.world.with_rules(|w, rules| player::request_class(w, rules, entity, class));
    }

    // ── Checkpoints (`checkpoint`, `restore`) ────────────────────────────

    /// The whole match as bytes, between ticks: the world, every human's seat and the bots. A bot's brain is made
    /// anew by the restoring host; one that keeps something from tick to tick is not carried.
    pub fn checkpoint(&self) -> Result<Vec<u8>, CheckpointError> {
        let state = HostState {
            options: self.options.clone(),
            humans: self.humans.iter().map(|(&id, c)| (id, c.entity, c.last_voice_at, c.rtt)).collect(),
            bots: self.bots.iter().map(|(entity, b)| (*entity, b.command_number)).collect(),
            next_bot_name: self.next_bot_name,
            world: self.world.checkpoint()?,
        };
        Ok(postcard::to_stdvec(&state)?)
    }

    /// The options a checkpoint's match was made with, to load its map by.
    pub fn checkpoint_options(bytes: &[u8]) -> Result<MatchOptions, CheckpointError> {
        Ok(postcard::from_bytes::<HostState>(bytes)?.options)
    }

    /// A match from a checkpoint, on the same map. Every human keeps their seat and their client starts over; a
    /// seat nobody reclaims is removed by whoever runs the room.
    pub fn restore(bytes: &[u8], level: Level, brains: BrainFactory) -> Result<Self, CheckpointError> {
        Self::restore_game(None, bytes, level, brains)
    }

    /// `restore` for a match of a game.
    pub fn restore_game(game: Game, bytes: &[u8], level: Level, brains: BrainFactory) -> Result<Self, CheckpointError> {
        let state: HostState = postcard::from_bytes(bytes)?;
        let (mut world, pvs) = game_world(game, level, &state.options, 0, None);
        world.restore(&state.world)?;
        // No bots of its own: the checkpoint's come back.
        let bare = MatchOptions { bot_count: 0, ..state.options.clone() };
        let mut host = Self::with_game(game, bare, world, pvs, brains);
        host.options = state.options;
        host.next_bot_name = state.next_bot_name;
        for (entity, command_number) in state.bots {
            host.bots.push((entity, BotClient { brain: brains(entity), command_number }));
        }
        for (id, entity, last_voice_at, rtt) in state.humans {
            host.humans.insert(id, HumanClient { last_voice_at, rtt, ..HumanClient::new(entity) });
        }
        Ok(host)
    }

    // ── Bots ─────────────────────────────────────────────────────────────

    /// Adds bots: they balance the teams and pick random classes.
    pub fn add_bots(&mut self, count: usize) {
        self.add_bots_to(count, "auto", self.bot_difficulty);
    }

    /// Adds bots to a team (one of `lobby::TEAM_CHOICES`); how many there was room for.
    pub fn add_bots_to(&mut self, count: usize, team: &str, difficulty: i32) -> usize {
        for n in 0..count {
            if self.player_count() >= self.options.max_players {
                return n;
            }
            let named = self.next_bot_name;
            let mut name = BOT_NAMES[named % BOT_NAMES.len()].to_owned();
            if named >= BOT_NAMES.len() {
                name = format!("{name} ({})", 1 + named / BOT_NAMES.len());
            }
            self.next_bot_name += 1;
            let Some(entity) = self.add_entity(&name, true) else { return n };
            self.bots.push((entity, BotClient { brain: (self.brains)(entity), command_number: 0 }));
            if let Some(driver) = &mut self.driver {
                driver.added(&mut self.world, entity, difficulty);
            }
            self.roster.push((entity, true));
            self.join_team(entity, team);
            self.join_class(entity, "random");
        }
        count
    }

    /// One bot goes; false when it is not one.
    pub fn remove_bot(&mut self, entity: i32) -> bool {
        let Some(at) = self.bots.iter().position(|b| b.0 == entity) else { return false };
        self.bots.remove(at);
        if let Some(driver) = &mut self.driver {
            driver.left(entity);
        }
        self.roster.push((entity, false));
        self.remove_entity(entity);
        true
    }

    /// A bot of the bigger team goes, to make room.
    fn remove_one_bot(&mut self) {
        let [red, blue] = self.team_sizes();
        let from = if red > blue { TF_TEAM_RED } else { TF_TEAM_BLUE };
        let mut pick: Option<i32> = None;
        for &(e, _) in &self.bots {
            if pick.is_none_or(|p| self.team(e) == from && self.team(p) != from) {
                pick = Some(e);
            }
        }
        if let Some(entity) = pick {
            self.remove_bot(entity);
        }
    }

    /// Bots fill the server to `bot_count`.
    pub fn rebalance_bots(&mut self) {
        let want = self.options.bot_count.min(self.options.max_players.saturating_sub(self.humans.len()));
        while self.bots.len() > want {
            self.remove_one_bot();
        }
        if self.bots.len() < want {
            self.add_bots(want - self.bots.len());
        }
    }

    // ── Game commands ────────────────────────────────────────────────────

    /// CTFPlayer::CanDisguise: a living Spy without the flag, whose items allow it.
    fn can_disguise(&self, entity: i32) -> bool {
        self.world.is_alive(entity)
            && self.world.tf_player(entity).is_some_and(|p| {
                p.player_class == TF_CLASS_SPY
                    && p.carried_flag == NO_ENTITY
                    && p.hook_player("set_cannot_disguise", 0.0) == 0.0
            })
    }

    fn disguise_kit_out(&self, entity: i32) -> bool {
        self.world
            .tf_player(entity)
            .and_then(|p| p.active_weapon())
            .is_some_and(|w| w.kind == weapons::Kind::DisguiseKit)
    }

    /// The kit goes away once a class is picked.
    fn put_kit_away(&mut self, entity: i32) {
        if !self.disguise_kit_out(entity) {
            return;
        }
        let Some((last, held)) = self.world.tf_player(entity).map(|p| {
            (
                p.last_slot,
                std::array::from_fn::<bool, { source_sim::game::weapon::WEAPON_SLOTS }, _>(|i| p.weapons[i].is_some()),
            )
        }) else {
            return;
        };
        if last < 0 {
            return;
        }
        self.world.with_rules(|w, rules| {
            if !player::switch_to_slot(w, rules, entity, last) {
                for (i, _) in held.iter().enumerate().filter(|(_, h)| **h) {
                    if player::switch_to_slot(w, rules, entity, i as i32) {
                        break;
                    }
                }
            }
        });
    }

    /// `server/player-commands.ts`.
    fn extra_command(&mut self, entity: i32, cmd: &ExtraCommand) {
        match cmd.command.as_str() {
            "build" | "destroy" => {
                let build = cmd.command == "build";
                let whole =
                    |v: f64, below: i32| (v.fract() == 0.0 && v >= 0.0 && v < f64::from(below)).then_some(v as i32);
                let kind = match cmd.args.first() {
                    Some(&Arg::Num(n)) => whole(n, buildings::OBJ_LAST),
                    _ => None,
                };
                let mode = match cmd.args.get(1) {
                    None => Some(0),
                    Some(&Arg::Num(n)) => whole(n, 2),
                    _ => None,
                };
                if let (Some(kind), Some(mode)) = (kind, mode)
                    && self.world.is_alive(entity)
                {
                    self.world
                        .with_rules(|w, rules| buildings::handle_build_command(w, rules, entity, build, kind, mode));
                }
            }
            "dropitem" => {
                if self.world.is_alive(entity) {
                    source_sim::game::flags::drop_player_flag(&mut self.world, entity, true);
                }
            }
            "disguise" => {
                let (Some(Arg::Num(class)), Some(Arg::Num(team))) = (cmd.args.first(), cmd.args.get(1)) else {
                    return;
                };
                if !self.can_disguise(entity) {
                    return;
                }
                let (class, team) = (class.trunc() as i32, team.trunc() as i32);
                self.world.with_rules(|w, rules| weapons::request_disguise(w, rules, entity, class, team));
                self.put_kit_away(entity);
            }
            "lastdisguise" => {
                if !self.can_disguise(entity) {
                    return;
                }
                let Some((team, class)) =
                    self.world.tf_player(entity).map(|p| (p.spy.last_disguise_team, p.spy.last_disguise_class))
                else {
                    return;
                };
                if class != 0 {
                    self.world.with_rules(|w, rules| weapons::request_disguise(w, rules, entity, class, team));
                }
                self.put_kit_away(entity);
            }
            _ => {}
        }
    }

    // ── Level change ─────────────────────────────────────────────────────

    /// `changelevel`: a new world on another map that keeps the tick count, with every human back in their seat (same
    /// id, team and class). Scores start over and bots are dealt again. Each client is told the map anew.
    pub fn change_level(&mut self, map: &str, mode: &str, level: Level) {
        self.change_level_with(map, mode, level, |_, _| {});
    }

    /// `change_level`, telling `joined` of each human as they are back in their seat.
    pub fn change_level_with(&mut self, map: &str, mode: &str, level: Level, mut joined: impl FnMut(&mut World, i32)) {
        struct Seat {
            id: i32,
            name: String,
            team: i32,
            class: i32,
            loadouts: std::collections::BTreeMap<i32, source_sim::game::items::schema::Loadout>,
        }
        let seats: Vec<Seat> = self
            .humans
            .iter()
            .map(|(&id, c)| {
                let p = self.world.tf_player(c.entity);
                Seat {
                    id,
                    name: self.player(c.entity).map(|p| p.name).unwrap_or_default(),
                    team: self.team(c.entity),
                    class: p.map_or(0, |p| if p.desired_class != 0 { p.desired_class } else { p.player_class }),
                    loadouts: p.map(|p| p.loadouts.clone()).unwrap_or_default(),
                }
            })
            .collect();
        for (entity, _) in std::mem::take(&mut self.bots) {
            if let Some(driver) = &mut self.driver {
                driver.left(entity);
            }
        }
        map.clone_into(&mut self.options.map);
        mode.clone_into(&mut self.options.mode);
        let (world, pvs) = game_world(self.game, level, &self.options, self.world.tick_count, Some(&self.world));
        let catalog = std::mem::replace(&mut self.world, world).catalog;
        self.world.catalog = catalog;
        self.pvs = pvs;
        if let Some(driver) = &mut self.driver {
            driver.new_level(&mut self.world);
        }
        self.captured = CapturedFrame::default();
        self.roster.clear();
        self.outgoing.clear();
        for s in seats {
            let Some(entity) = self.add_entity(&s.name, false) else {
                self.humans.remove(&s.id);
                continue;
            };
            let old = self.humans.get(&s.id).map(|c| (c.rtt, c.last_voice_at));
            let mut client = HumanClient::new(entity);
            if let Some((rtt, voice)) = old {
                (client.rtt, client.last_voice_at) = (rtt, voice);
            }
            self.humans.insert(s.id, client);
            if let Some(p) = self.world.tf_player_mut(entity) {
                for (class, loadout) in s.loadouts {
                    p.set_class_loadout(class, Some(loadout));
                }
            }
            if let Some(game) = self.game
                && let Some(choice) = team_choice(s.team)
            {
                game.join_team(&mut self.world, entity, choice);
            } else if s.team == TF_TEAM_RED || s.team == TF_TEAM_BLUE {
                self.world.with_rules(|w, rules| {
                    player::request_team(w, rules, entity, s.team);
                    if s.class > 0 {
                        player::request_class(w, rules, entity, s.class);
                    }
                });
            } else if s.team == TEAM_SPECTATOR {
                self.world.with_rules(|w, rules| player::request_team(w, rules, entity, TEAM_SPECTATOR));
            } else {
                self.roam(entity);
            }
            joined(&mut self.world, entity);
        }
        self.rebalance_bots();
    }

    fn roam(&mut self, entity: i32) {
        if let Some(game) = self.game {
            game.roam(&mut self.world, entity);
        } else if let Some(p) = self.world.tf_player_mut(entity) {
            p.observer_mode = source_sim::game::movement::OBS_MODE_ROAMING;
        }
    }

    // ── The tick's output ────────────────────────────────────────────────

    fn route_events(&mut self) {
        let events = self.world.drain_events();
        if events.is_empty() || self.humans.is_empty() {
            return;
        }
        let tick = self.world.tick_count as f64;
        for event in &events {
            let ev = WireEvent::from(event);
            self.event_writer.reset(0);
            let mut used = Vec::new();
            write_event(&mut self.event_writer, &ev, &mut self.strings, &mut used);
            let encoded = EncodedEvent {
                tick,
                bytes: self.event_writer.to_bytes(),
                bit_length: self.event_writer.bit_length(),
                strings: used,
            };
            let cosmetic = ev.is_cosmetic();
            let world = &self.world;
            for c in self.humans.values_mut() {
                if !ev.visible_to(c.entity, world.entity(c.entity).map_or(TEAM_UNASSIGNED, |e| e.team)) {
                    continue;
                }
                if cosmetic {
                    c.snap.pending_events.push(encoded.clone());
                } else {
                    c.reliable.push(encoded.clone());
                }
            }
        }
    }

    fn score_rows(&self) -> Vec<ScoreRow> {
        self.world
            .players()
            .iter()
            .filter_map(|r| {
                let p = self.player(r.id)?;
                let human = self.humans.values().find(|c| c.entity == r.id);
                Some(ScoreRow {
                    entity: f64::from(r.id),
                    score: p.score,
                    kills: p.stats.kills,
                    deaths: p.stats.deaths,
                    assists: p.stats.assists,
                    ping_ms: human.map_or(0.0, |c| c.rtt * 1000.0),
                    dominating: p.dominating as f64,
                    stats: None,
                })
            })
            .collect()
    }

    /// The player's own numbers on the scoreboard, in `SCORE_STATS` order.
    fn own_stats(&self, entity: i32) -> Option<Vec<f64>> {
        let s = self.player(entity)?.stats;
        Some(vec![
            s.destructions,
            s.captures,
            s.defenses,
            s.dominations,
            s.revenges,
            (s.healing / 10.0).floor() * 10.0,
            s.invulns,
            s.teleports,
            s.headshots,
            s.backstabs,
            s.bonus_points,
            // CalcPlayerSupportScore; no assisted damage or healing is kept.
            s.bonus_points * 25.0,
            s.damage,
        ])
    }

    fn view_eye(&self, entity: i32) -> Vec3 {
        let Some(p) = self.player(entity) else { return Vec3::ZERO };
        let target = if self.world.is_alive(entity) { NO_ENTITY } else { p.observer_target };
        match self.world.entity(target).filter(|_| target != entity) {
            Some(t) => t.world_space_center(),
            None => p.eye,
        }
    }

    fn roster_row(&self, entity: i32) -> Option<RosterRow> {
        let p = self.player(entity)?;
        Some(RosterRow { entity: f64::from(entity), present: true, name: p.name, bot: p.is_bot })
    }

    fn flush_client(&mut self, id: i32, snapshot_tick: bool, roster: &[(i32, bool)], scores: Option<&[ScoreRow]>) {
        let tick = self.world.tick_count;
        let Some(entity) = self.entity_of(id) else { return };
        let eye = snapshot_tick.then(|| self.view_eye(entity));
        let stats = scores.and_then(|_| self.own_stats(entity));
        let joined: Vec<RosterRow> = if self.humans.get(&id).is_some_and(|c| c.needs_roster) {
            self.world.players().iter().filter_map(|p| self.roster_row(p.id)).collect()
        } else {
            roster
                .iter()
                .filter_map(|&(e, present)| {
                    if present {
                        self.roster_row(e)
                    } else {
                        Some(RosterRow { entity: f64::from(e), present: false, name: String::new(), bot: false })
                    }
                })
                .collect()
        };
        let rules = self.world.rules();
        let limit = rules.map_or(0.0, |r| r.options.time_limit);
        let map_ends_at = match rules {
            Some(r) if limit > 0.0 => (r.map_start_time + limit * 60.0).max(1.0),
            _ => 0.0,
        };
        let Some(c) = self.humans.get_mut(&id) else { return };
        let mut snapshot = None;
        let mut defs = Vec::new();
        if let Some(eye) = eye {
            let encoded = encode_snapshot(
                &mut self.strings,
                &mut c.snap,
                &self.captured,
                self.pvs.as_deref(),
                &EncodeParams {
                    tick: tick as f64,
                    ack_cmd: f64::from(c.last_run),
                    viewer: SnapshotViewer { entity_id: c.entity, eye: Some(eye) },
                    max_bytes: self.snapshot_max_bytes,
                },
            );
            defs = encoded.new_strings;
            snapshot = Some(encoded.bytes);
        }
        for e in &c.reliable {
            for &s in &e.strings {
                if !c.snap.strings.has(s) {
                    c.snap.strings.add(s);
                    defs.push(s);
                }
            }
        }
        self.writer.begin(tick as f64);
        for s in defs {
            self.writer.string(s as f64, &self.strings.strings[s]);
        }
        if std::mem::take(&mut c.needs_hello) {
            self.writer.hello(&Hello {
                local_entity: f64::from(c.entity),
                map: self.options.map.clone(),
                mode: self.options.mode.clone(),
                max_players: self.options.max_players as f64,
                seed: f64::from(self.options.seed),
                name: self.options.name.clone(),
                snapshot_interval: SNAPSHOT_INTERVAL_TICKS as f64,
            });
        }
        c.needs_roster = false;
        for row in &joined {
            self.writer.player(row);
        }
        if let Some(scores) = scores {
            let rows: Vec<ScoreRow> = scores
                .iter()
                .map(|r| {
                    let mut r = r.clone();
                    if r.entity == f64::from(c.entity) {
                        r.stats.clone_from(&stats);
                    }
                    r
                })
                .collect();
            self.writer.scores(&rows, map_ends_at);
        }
        for e in c.reliable.drain(..) {
            self.writer.event(&e.bytes, e.bit_length);
        }
        if let Some(data) = self.writer.finish() {
            self.outgoing.push(OutgoingPacket { to: id, reliable: true, data });
        }
        if let Some(data) = snapshot {
            self.outgoing.push(OutgoingPacket { to: id, reliable: false, data });
        }
    }

    /// Seconds on the round timer the HUD shows.
    fn round_time_left(&self) -> Option<f64> {
        if let Some(game) = self.game {
            return game.round_time_left(&self.world);
        }
        self.world.ids().into_iter().find_map(|id| {
            let t = self.world.objectives.timers.get(&id)?;
            (t.show_in_hud && !t.disabled).then(|| t.time_remaining_at(self.world.curtime).round().max(0.0))
        })
    }
}

/// The two halves of joining and of a tick, for a game's host that has something to do between them.
impl Tf2MatchHost {
    /// Gives a human an entity and a client; the entity, if there was room.
    pub fn seat(&mut self, id: i32, info: &PlayerInfo) -> Option<i32> {
        if self.humans.contains_key(&id) {
            self.remove_player(id);
        }
        // A human takes a bot's seat on a full server.
        if self.player_count() >= self.options.max_players {
            self.remove_one_bot();
        }
        let mut name = sanitize_name(&info.name);
        if name.is_empty() {
            name = format!("Player {id}");
        }
        let entity = self.add_entity(&name, false)?;
        self.humans.insert(id, HumanClient::new(entity));
        self.roster.push((entity, true));
        Some(entity)
    }

    /// Where a seated human starts: the spectators, a side, or neither until they pick one.
    pub fn begin(&mut self, entity: i32, spectate: bool) {
        if spectate {
            self.join_team(entity, "spectator");
            self.roam(entity);
        } else if self.options.auto_team {
            self.join_team(entity, "auto");
            if self.options.auto_class {
                self.join_class(entity, "random");
            }
        } else {
            self.roam(entity);
        }
        self.rebalance_bots();
    }

    /// A tick up to the world's step: the bots think, and everyone's commands go to the world.
    pub fn queue_commands(&mut self) {
        let next = (self.world.tick_count + 1) as i32;
        let mut cmds = Vec::new();
        for (entity, b) in &mut self.bots {
            let entity = *entity;
            if self.world.entity(entity).is_none() {
                continue;
            }
            let mut cmd = match &mut self.driver {
                Some(driver) => driver.think(&mut self.world, entity),
                None => b.brain.think(&self.world, entity),
            };
            b.command_number += 1;
            cmd.command_number = b.command_number;
            cmd.tick_count = next;
            // `(n * 2654435761 + id) >>> 1`, in the TypeScript's doubles.
            let seed = f64::from(b.command_number) * 2_654_435_761.0 + f64::from(entity);
            cmd.random_seed = (source_sim::net::bitbuf::to_uint32(seed) >> 1) as i32;
            cmds.push((entity, cmd));
        }
        for c in self.humans.values_mut() {
            c.budget = (c.budget + 1).min(COMMAND_BUDGET_MAX);
            while c.budget > 0 {
                let Some(cmd) = c.queue.pop_front() else { break };
                c.last_run = cmd.command_number;
                c.budget -= 1;
                cmds.push((c.entity, cmd));
            }
        }
        for c in self.humans.values().map(|c| c.entity).collect::<Vec<_>>() {
            self.set_frozen(c, !cmds.iter().any(|&(e, _)| e == c));
        }
        for (entity, cmd) in cmds {
            self.queue_command(entity, cmd);
        }
    }

    /// The rest of a tick: the world steps, and its events and snapshots go out.
    pub fn run_tick(&mut self) {
        match self.game {
            Some(game) => game.step(&mut self.world),
            None => self.world.step(),
        }
        for entity in self.humans.values().map(|c| c.entity).collect::<Vec<_>>() {
            self.set_frozen(entity, false);
        }

        self.route_events();

        let tick = self.world.tick_count;
        let snapshot_tick = tick % SNAPSHOT_INTERVAL_TICKS == 0 && !self.humans.is_empty();
        if snapshot_tick {
            let pvs = self.pvs.as_deref();
            self.captured = match self.game {
                Some(game) => game.capture(&mut self.world, tick as f64, pvs, &self.captured),
                None => self.world.capture(tick as f64, pvs, &self.captured),
            };
        }
        let scores = (tick % SCORES_INTERVAL_TICKS == 0).then(|| self.score_rows());
        let roster = std::mem::take(&mut self.roster);
        let ids: Vec<i32> = self.humans.keys().copied().collect();
        for id in ids {
            self.flush_client(id, snapshot_tick, &roster, scores.as_deref());
        }
    }
}

impl MatchHost for Tf2MatchHost {
    fn add_player(&mut self, id: i32, info: PlayerInfo) {
        if let Some(entity) = self.seat(id, &info) {
            self.begin(entity, info.spectate);
        }
    }

    fn remove_player(&mut self, id: i32) {
        let Some(client) = self.humans.remove(&id) else { return };
        self.roster.push((client.entity, false));
        self.remove_entity(client.entity);
        self.rebalance_bots();
    }

    fn on_input(&mut self, id: i32, packet: &[u8]) {
        let tick = self.world.tick_count;
        let Some(c) = self.humans.get_mut(&id) else { return };
        let Some(decoded) = decode_input_packet(packet) else {
            c.bad_packets += 1;
            return;
        };
        let mut latency = None;
        if decoded.ack_tick > 0.0 && decoded.ack_tick <= tick as f64 {
            let before = c.snap.ack_tick;
            c.snap.acknowledge(decoded.ack_tick);
            if c.snap.ack_tick != before {
                let sample = (tick as f64 - decoded.ack_tick) * TICK_INTERVAL;
                c.rtt = c.rtt * 0.8 + sample * 0.2;
                latency = Some(c.rtt / 2.0);
            }
        }
        let entity = c.entity;
        for mut cmd in decoded.cmds {
            if cmd.command_number <= c.last_queued {
                continue;
            }
            cmd.view_angles.x = cmd.view_angles.x.clamp(-89.0, 89.0);
            cmd.tick_count = i64::from(cmd.tick_count).min(tick + 1) as i32;
            c.last_queued = cmd.command_number;
            c.queue.push_back(cmd);
        }
        while c.queue.len() > COMMAND_QUEUE_MAX {
            c.queue.pop_front();
        }
        if let Some(game) = self.game {
            game.set_connection(&mut self.world, entity, latency, decoded.interp_ticks);
        } else if let Some(p) = self.world.tf_player_mut(entity) {
            if let Some(latency) = latency {
                p.latency = latency;
            }
            p.lerp_ticks = decoded.interp_ticks;
        }
    }

    fn on_command(&mut self, id: i32, cmd: MatchCommand) {
        let Some(entity) = self.entity_of(id) else { return };
        match cmd {
            MatchCommand::Team(team) => {
                self.join_team(entity, &team);
                let team = self.team(entity);
                if self.options.auto_class
                    && (team == TF_TEAM_RED || team == TF_TEAM_BLUE)
                    && self.world.tf_player(entity).is_some_and(|p| p.player_class == 0 && p.desired_class == 0)
                {
                    self.join_class(entity, "random");
                }
            }
            MatchCommand::Class(class) => self.join_class(entity, &class),
            MatchCommand::Chat { .. } => {}
            MatchCommand::Voice { menu, item } => {
                let line = usize::try_from(menu)
                    .ok()
                    .zip(usize::try_from(item).ok())
                    .and_then(|(m, i)| VOICE_MENU.get(m)?.get(i));
                let now = self.world.curtime;
                let alive = self.world.is_alive(entity);
                let Some(c) = self.humans.get_mut(&id) else { return };
                let Some(&line) = line.filter(|_| alive && now - c.last_voice_at >= VOICE_COOLDOWN) else { return };
                c.last_voice_at = now;
                self.world.events.push(source_sim::events::SimEvent::Voice { player: entity, line: line.into() });
            }
            MatchCommand::Extra(cmd) => self.extra_command(entity, &cmd),
        }
    }

    fn resync_player(&mut self, id: i32) {
        let Some(c) = self.humans.get_mut(&id) else { return };
        let fresh = HumanClient::new(c.entity);
        let (rtt, voice) = (c.rtt, c.last_voice_at);
        *c = fresh;
        (c.rtt, c.last_voice_at) = (rtt, voice);
    }

    fn tick(&mut self) {
        self.queue_commands();
        self.run_tick();
    }

    fn drain_outgoing(&mut self) -> Vec<OutgoingPacket> {
        std::mem::take(&mut self.outgoing)
    }

    fn is_empty(&self) -> bool {
        self.humans.is_empty()
    }

    fn summary(&self) -> RoomSummary {
        let players = self
            .world
            .players()
            .iter()
            .filter_map(|r| {
                let p = self.player(r.id)?;
                let human = self.humans.iter().find(|(_, c)| c.entity == r.id).map(|(&id, _)| id);
                Some(PlayerSummary {
                    id: human.unwrap_or(-r.id),
                    entity: r.id,
                    name: p.name,
                    team: r.team,
                    cls: p.class,
                    score: p.score,
                    bot: human.is_none(),
                })
            })
            .collect();
        let rules = self.world.rules();
        let scores = rules.map_or([0.0; 4], |r| r.team_scores);
        RoomSummary {
            map: self.options.map.clone(),
            mode: self.options.mode.clone(),
            tick: self.world.tick_count,
            players,
            team_scores: [scores[TF_TEAM_RED as usize], scores[TF_TEAM_BLUE as usize]],
            state: rules.map_or("", |r| r.state_name()),
            time_left: self.round_time_left(),
        }
    }

    fn tick_count(&self) -> i64 {
        self.world.tick_count
    }
}
