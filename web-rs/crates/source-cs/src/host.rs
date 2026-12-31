//! `server/cs-match-host.ts`: a Counter-Strike match behind the shared match host (`source_server::host`): its points,
//! clock and sides, and the console between a player's commands and the game.
//!
//! A page runs an offline match with it as a dedicated server does, with bytes in and out and no clock of its own:
//!
//! ```ignore
//! // Once: the map's package, the published items, and a listen server whose owner is player 1.
//! let level = source_server::level::load_package(&assets, "de_dust2")?;
//! let items = Arc::new(WeaponTable::from_json(&text)?);
//! let options = MatchOptions {
//!     map: "de_dust2".into(), mode: "de".into(), max_players: 10, bot_count: 9, ..Default::default()
//! };
//! let mut game = CsMatchHost::new(options, level, &items, &|_| {}, Policy { listen: true, owner: Some(1) });
//! game.host.set_bot_driver(Box::new(brains));       // what thinks for the bots; without it they stand
//! game.add_player(1, PlayerInfo { name, spectate: false });
//! game.on_command(1, MatchCommand::Team("auto".into()));
//! let mut runner = source_server::runner::MatchRunner::default();
//!
//! // Each frame: what the player did, then the ticks that are due.
//! game.on_input(1, &encode_input_packet(&packet)?);  // the newest commands, and the newest snapshot decoded
//! game.on_command(1, MatchCommand::Extra(ExtraCommand { command: "buy".into(), args: vec![Arg::Str("ak47".into())] }));
//! runner.pump(now_ms, &mut game, |_, packets| {
//!     for p in packets { client.read(p.reliable, &p.data); } // `decode_reliable`, or `decode_snapshot`
//! });
//! ```
//!
//! `red` is the Terrorists and `blue` the Counter-Terrorists. A reliable packet comes before the snapshot that needs
//! its strings; keep that order. The first `Hello` says which entity is the player's. The schemas of the records are
//! registered with the world (`net_schema::register`), so a client in the page needs the crate too. `summary` has the
//! score, `change_level` moves the match, and `checkpoint` with `restore` keep one across a reload. The page's own
//! prediction runs `player::run_player` in a world made with `is_server: false` (`tests/client_traces.rs`).
//! `timescale` is the owner's `host_timescale`: multiply the time given to the runner by it.

use crate::checkpoint;
use crate::constants::*;
use crate::data::WeaponTable;
use crate::player::{self, cs_player, cs_player_mut};
use crate::rules::CsSettings;
use crate::server_console::{ConsoleState, Policy, ServerConsole};
use crate::world::{self, CsMode, CsWorld, CsWorldInit, cs, smaller_team};
use source_formats::keyvalues::js_number;
use source_server::host::*;
use source_server::level::Level;
use source_sim::Vec3;
use source_sim::constants::TEAM_SPECTATOR;
use source_sim::game::checkpoint::CheckpointError;
use source_sim::game::movement::OBS_MODE_ROAMING;
use source_sim::game::rules::{GR_STATE_PREROUND, GR_STATE_RND_RUNNING};
use source_sim::game::v::js;
use source_sim::game::world::{World, WorldOptions};
use source_sim::net::snapshot::{CapturedFrame, Pvs};
use source_sim::types::UserCmd;
use std::sync::Arc;

/// Two for a kill, one for an assist, two for a plant or a defuse; in deathmatch its own points.
pub fn score(w: &World, id: i32) -> f64 {
    let Some(s) = cs_player(w, id).map(|p| p.stats) else { return 0.0 };
    if cs(w).mode == CsMode::Dm {
        return s.bonus_points;
    }
    2.0 * s.kills + s.assists + 2.0 * (s.captures + s.defenses)
}

/// Whole seconds of the freeze time, the round (or the bomb) or the match; `None` between rounds.
pub fn round_time_left(w: &World, state: i32) -> Option<f64> {
    let s = cs(w);
    let until = match (s.mode, state) {
        (CsMode::Dm, _) => s.match_ends_at,
        (_, GR_STATE_PREROUND) => s.freeze_ends_at,
        (_, GR_STATE_RND_RUNNING) => s.round_ends_at,
        _ => return None,
    };
    Some(js::max(0.0, js::round(until - w.curtime)))
}

/// The team a player asks for, by the names the shared team menu sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeamChoice {
    /// The Terrorists.
    Red,
    /// The Counter-Terrorists.
    Blue,
    Spectator,
    /// Where they are, or the smaller side.
    Auto,
}

/// There is no class menu: who joins a side can play.
pub fn join_team(w: &mut World, id: i32, choice: TeamChoice) {
    let Some(now) = w.entity(id).map(|e| e.team) else { return };
    let plays = |team: i32| team == CS_TEAM_T || team == CS_TEAM_CT;
    let team = match choice {
        TeamChoice::Red => CS_TEAM_T,
        TeamChoice::Blue => CS_TEAM_CT,
        TeamChoice::Spectator => TEAM_SPECTATOR,
        TeamChoice::Auto if plays(now) => now,
        TeamChoice::Auto => smaller_team(w),
    };
    w.with_rules(|w, rules| {
        if team != now {
            player::request_team(w, rules, id, team);
        }
        if plays(team) && cs_player(w, id).is_some_and(|p| p.player_class == 0) {
            player::request_class(w, rules, id);
        }
    });
}

/// Counter-Strike behind the shared match host.
struct CsHost;

static CS_HOST: CsHost = CsHost;

/// The mode a room names; bomb defusal unless it is deathmatch.
pub fn mode_of(options: &MatchOptions) -> CsMode {
    if options.mode == CsMode::Dm.name() { CsMode::Dm } else { CsMode::De }
}

/// `CsMatchHost.createWorld`. A level change keeps the settings of the world before it.
fn make_world(
    level: Level,
    options: &MatchOptions,
    start_tick: i64,
    previous: Option<&World>,
    weapons: &Arc<WeaponTable>,
    settings: &dyn Fn(&mut CsSettings),
) -> World {
    CsWorld::new(CsWorldInit {
        map: level.map,
        entities: level.entities,
        mode: mode_of(options),
        weapons: weapons.clone(),
        settings: &|s| match previous {
            Some(w) => *s = cs(w).settings,
            None => settings(s),
        },
        options: WorldOptions {
            seed: if options.seed == 0 { 1 } else { options.seed as i32 },
            friendly_fire: previous.is_some_and(|w| w.options.friendly_fire),
            start_tick,
            ..WorldOptions::default()
        },
    })
    .into_world()
}

impl HostGame for CsHost {
    fn create_world(&self, level: Level, options: &MatchOptions, start_tick: i64, previous: Option<&World>) -> World {
        let weapons = previous.map_or_else(checkpoint::table, |w| cs(w).weapons.clone());
        make_world(level, options, start_tick, previous, &weapons, &|_| {})
    }
    fn add_player(&self, w: &mut World, name: &str, bot: bool) -> Option<i32> {
        world::add_player(w, name, bot)
    }
    fn remove_player(&self, w: &mut World, id: i32) {
        world::remove_player(w, id);
    }
    fn queue_command(&self, w: &mut World, id: i32, cmd: UserCmd) {
        world::queue_command(w, id, cmd);
    }
    fn step(&self, w: &mut World) {
        world::step(w);
    }
    fn capture(&self, w: &mut World, tick: f64, pvs: Option<&dyn Pvs>, previous: &CapturedFrame) -> CapturedFrame {
        world::capture(w, tick, pvs, previous)
    }
    fn player(&self, w: &World, id: i32) -> Option<HostPlayer> {
        let p = cs_player(w, id)?;
        Some(HostPlayer {
            name: p.name.clone(),
            is_bot: p.is_bot,
            class: p.player_class,
            stats: p.stats,
            score: score(w, id),
            dominating: 0,
            eye: player::eye_position(w, id),
            observer_target: p.observer_target,
        })
    }
    fn set_connection(&self, w: &mut World, id: i32, latency: Option<f64>, lerp_ticks: f64) {
        if let Some(p) = cs_player_mut(w, id) {
            p.latency = latency.unwrap_or(p.latency);
            p.lerp_ticks = lerp_ticks;
        }
    }
    fn set_frozen(&self, w: &mut World, id: i32, frozen: bool) {
        if let Some(p) = cs_player_mut(w, id) {
            p.frozen = frozen;
        }
    }
    fn roam(&self, w: &mut World, id: i32) {
        if let Some(p) = cs_player_mut(w, id) {
            p.observer_mode = OBS_MODE_ROAMING;
        }
    }
    fn join_team(&self, w: &mut World, id: i32, choice: &str) {
        let choice = match choice {
            "red" => TeamChoice::Red,
            "blue" => TeamChoice::Blue,
            "spectator" => TeamChoice::Spectator,
            _ => TeamChoice::Auto,
        };
        join_team(w, id, choice);
    }
    fn round_time_left(&self, w: &World) -> Option<f64> {
        round_time_left(w, w.rules()?.state)
    }
}

/// Stands where it spawned, looking ahead: Counter-Strike's bots think on the navigation mesh, which is not here.
pub struct StandStill;

impl BotBrain for StandStill {
    fn think(&mut self, w: &World, entity: i32) -> UserCmd {
        UserCmd { view_angles: cs_player(w, entity).map_or(Vec3::ZERO, |p| p.eye_angles), ..UserCmd::default() }
    }
}

fn stand_still(_: i32) -> Box<dyn BotBrain> {
    Box::new(StandStill)
}

/// A Counter-Strike match behind the shared host's seam: the shared `Tf2MatchHost` over a Counter-Strike world, and
/// the server's half of the console.
pub struct CsMatchHost {
    pub host: Tf2MatchHost,
    pub console: ServerConsole,
}

impl CsMatchHost {
    /// `options.mode` is `de` or `dm`. `settings` changes the mode's defaults.
    pub fn new(
        mut options: MatchOptions,
        level: Level,
        weapons: &Arc<WeaponTable>,
        settings: &dyn Fn(&mut CsSettings),
        policy: Policy,
    ) -> Self {
        mode_of(&options).name().clone_into(&mut options.mode);
        let mut level = level;
        let pvs = level.pvs.take();
        let world = make_world(level, &options, 0, None, weapons, settings);
        Self::over(options, world, pvs, policy)
    }

    /// A match in a world already made.
    pub fn over(options: MatchOptions, world: World, pvs: Option<Box<dyn Pvs>>, policy: Policy) -> Self {
        let console = ServerConsole::new(&world, &options, policy);
        Self { host: Tf2MatchHost::with_game(Some(&CS_HOST), options, world, pvs, stand_still), console }
    }

    /// How much faster than life the owner wants the match.
    pub fn timescale(&self) -> f64 {
        self.console.value("host_timescale").map_or(1.0, js_number)
    }

    /// Moves the match to another map, at the same mode and settings.
    pub fn change_level(&mut self, map: &str, level: Level) {
        let mode = self.host.options.mode.clone();
        let console = &self.console;
        self.host.change_level_with(map, &mode, level, |w, id| console.joined(w, id));
    }

    /// The match as bytes, between ticks: the shared host's, and the console's cvars.
    pub fn checkpoint(&self) -> Result<Vec<u8>, CheckpointError> {
        Ok(postcard::to_stdvec(&(self.host.checkpoint()?, self.console.state()))?)
    }

    /// The options a checkpoint's match was made with, to load its map by.
    pub fn checkpoint_options(bytes: &[u8]) -> Result<MatchOptions, CheckpointError> {
        let (host, _): (Vec<u8>, ConsoleState) = postcard::from_bytes(bytes)?;
        Tf2MatchHost::checkpoint_options(&host)
    }

    /// A match from a checkpoint, on the same map and items. Every human keeps their seat and their client starts
    /// over.
    pub fn restore(
        bytes: &[u8],
        level: Level,
        weapons: &Arc<WeaponTable>,
        policy: Policy,
    ) -> Result<Self, CheckpointError> {
        let (host, state): (Vec<u8>, ConsoleState) = postcard::from_bytes(bytes)?;
        let mut host =
            checkpoint::with_items(weapons, || Tf2MatchHost::restore_game(Some(&CS_HOST), &host, level, stand_still))?;
        let mut console = ServerConsole::new(&host.world, &host.options, policy);
        console.set_state(state);
        host.world.options.friendly_fire = console.value("mp_friendlyfire") == Some("1");
        host.bot_difficulty = console.value("bot_difficulty").map_or(1, |v| js_number(v) as i32);
        for (_, entity, _) in host.humans() {
            console.joined(&mut host.world, entity);
        }
        Ok(Self { host, console })
    }
}

impl MatchHost for CsMatchHost {
    fn add_player(&mut self, id: i32, info: PlayerInfo) {
        if let Some(entity) = self.host.seat(id, &info) {
            self.console.joined(&mut self.host.world, entity);
            self.host.begin(entity, info.spectate);
        }
    }
    fn remove_player(&mut self, id: i32) {
        self.host.remove_player(id);
    }
    fn on_input(&mut self, id: i32, packet: &[u8]) {
        self.host.on_input(id, packet);
    }
    fn on_command(&mut self, id: i32, cmd: MatchCommand) {
        match cmd {
            // No classes and none of TF2's voice menus.
            MatchCommand::Class(_) | MatchCommand::Voice { .. } => {}
            MatchCommand::Extra(cmd) => {
                self.console.handle(&mut self.host, id, &cmd);
            }
            cmd => self.host.on_command(id, cmd),
        }
    }
    fn resync_player(&mut self, id: i32) {
        self.host.resync_player(id);
        if let Some(entity) = self.host.entity_of(id) {
            self.console.joined(&mut self.host.world, entity);
        }
    }
    fn tick(&mut self) {
        self.host.queue_commands();
        self.console.tick(&mut self.host.world);
        self.host.run_tick();
    }
    fn drain_outgoing(&mut self) -> Vec<OutgoingPacket> {
        self.host.drain_outgoing()
    }
    fn is_empty(&self) -> bool {
        self.host.is_empty()
    }
    fn summary(&self) -> RoomSummary {
        self.host.summary()
    }
    fn tick_count(&self) -> i64 {
        self.host.tick_count()
    }
}
