//! The match of an offline game or of a host, as the listen server of `tf2-net` runs it: Counter-Strike's host with
//! its bots (`client/listen-worker.ts`).

use crate::bots::{Crew, CsBots};
use source_cs::data::WeaponTable;
use source_cs::host::CsMatchHost;
use source_cs::server_console::Policy;
use source_formats::bsp::BspFile;
use source_server::host::{MatchCommand, MatchHost, MatchOptions, PlayerInfo as Seat, PlayerSummary as Row};
use source_server::level::Level;
use std::sync::Arc;
use tf2_net::control::{Command, PlayerInfo, PlayerSummary, Round, Summary};
use tf2_net::listen::Match;
use tf2_net::session::{Packet, To};

/// How a match is set up, beside its map.
#[derive(Clone, Debug)]
pub struct Rules {
    pub map: String,
    /// `de` or `dm`.
    pub mode: String,
    pub name: String,
    pub max_players: usize,
    pub bots: usize,
    /// 0 easy, 1 normal, 2 hard, 3 expert.
    pub difficulty: i32,
    pub seed: u32,
    /// Who may use the server's console: the player of this page.
    pub owner: i32,
}

pub struct CsGame {
    pub host: CsMatchHost,
}

/// The mesh of the map's package, or one that is made while they play.
pub fn crew(nav: Option<&[u8]>, bsp: Arc<BspFile>) -> Crew {
    match nav.and_then(|nav| source_bots::nav::decode_nav_mesh(nav).ok()) {
        Some(mesh) => Crew::with_mesh(Arc::new(mesh)),
        None => Crew::with_map(bsp),
    }
}

impl CsGame {
    pub fn new(rules: &Rules, level: Level, weapons: &Arc<WeaponTable>, crew: Crew) -> Self {
        let options = MatchOptions {
            map: rules.map.clone(),
            mode: rules.mode.clone(),
            max_players: rules.max_players,
            bot_count: rules.bots,
            name: rules.name.clone(),
            seed: rules.seed,
            // Everybody goes to the smaller side at once; there is no menu for it.
            auto_team: true,
            ..MatchOptions::default()
        };
        let policy = Policy { listen: true, owner: Some(rules.owner) };
        let mut host = CsMatchHost::new(options, level, weapons, &|_| {}, policy);
        host.host.bot_difficulty = rules.difficulty;
        host.host.set_bot_driver(Box::new(CsBots::new(crew)));
        Self { host }
    }

    /// Goes on with the match of a host who left.
    pub fn restore(
        checkpoint: &[u8],
        level: Level,
        weapons: &Arc<WeaponTable>,
        crew: Crew,
        owner: i32,
    ) -> Result<Self, String> {
        let policy = Policy { listen: true, owner: Some(owner) };
        let mut host = CsMatchHost::restore(checkpoint, level, weapons, policy).map_err(|e| format!("{e:?}"))?;
        host.host.set_bot_driver(Box::new(CsBots::new(crew)));
        Ok(Self { host })
    }
}

impl Match for CsGame {
    fn add_player(&mut self, id: i32, info: &PlayerInfo) {
        self.host.add_player(id, Seat { name: info.name.clone(), spectate: info.spectate });
    }
    fn remove_player(&mut self, id: i32) {
        self.host.remove_player(id);
    }
    fn on_input(&mut self, id: i32, packet: &[u8]) {
        self.host.on_input(id, packet);
    }
    fn on_command(&mut self, id: i32, command: &Command) {
        let command = match command {
            Command::Team(team) => MatchCommand::Team((*team).to_owned()),
            Command::Chat { text, team_only } => MatchCommand::Chat { text: text.clone(), team_only: *team_only },
            Command::Extra(extra) => MatchCommand::Extra(extra.clone()),
            // No classes, voice menus or loadouts here.
            Command::Class(_) | Command::Voice { .. } | Command::Loadout { .. } => return,
        };
        self.host.on_command(id, command);
    }
    fn resync_player(&mut self, id: i32) {
        self.host.resync_player(id);
    }
    /// There is one map.
    fn change_level(&mut self, _: &str) {}
    fn tick_count(&self) -> f64 {
        self.host.tick_count() as f64
    }
    fn tick(&mut self) {
        self.host.tick();
    }
    fn take_packets(&mut self) -> Vec<Packet> {
        let packet = |p: source_server::host::OutgoingPacket| Packet {
            to: To::Player(p.to),
            reliable: p.reliable,
            data: p.data,
        };
        self.host.drain_outgoing().into_iter().map(packet).collect()
    }
    fn summary(&mut self) -> Summary {
        let s = self.host.summary();
        let row = |p: Row| PlayerSummary {
            id: p.id,
            entity: Some(p.entity),
            name: p.name,
            team: p.team,
            class: p.cls,
            score: p.score,
            bot: p.bot,
        };
        Summary {
            map: s.map,
            mode: s.mode,
            tick: s.tick as f64,
            players: s.players.into_iter().map(row).collect(),
            scores: s.team_scores,
            round: Some(Round { state: s.state.to_owned(), time_left: s.time_left }),
        }
    }
    fn failure(&mut self) -> Option<String> {
        None
    }
}
