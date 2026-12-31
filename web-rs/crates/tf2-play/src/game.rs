//! The match as the listen server of `tf2-net` runs it: TF2's host with TFBot (`client/listen-worker.ts`).

use crate::loadout::{self, Goods};
use source_bots::brain::{BotDifficulty, BotManager, TfBotBrain};
use source_bots::nav::generate::NavGenOptions;
use source_formats::bsp::BspFile;
use source_server::host::{
    BotDriver, MatchCommand, MatchHost, MatchOptions, PlayerInfo as Seat, Tf2MatchHost, stand_still,
};
use source_server::level::Level;
use source_sim::game::world::World;
use source_sim::types::UserCmd;
use std::collections::BTreeMap;
use std::sync::Arc;
use tf2_loadout::catalog::TfClass;
use tf2_net::control::{Command, PlayerInfo, PlayerSummary, Round, Summary};
use tf2_net::listen::Match;
use tf2_net::session::{Packet, To};

/// The bots of a match and what they share.
struct Bots {
    manager: BotManager,
    brains: BTreeMap<i32, TfBotBrain>,
}

impl BotDriver for Bots {
    fn added(&mut self, _world: &mut World, entity: i32, difficulty: i32) {
        let difficulty = match difficulty {
            0 => BotDifficulty::Easy,
            1 => BotDifficulty::Normal,
            2 => BotDifficulty::Hard,
            _ => BotDifficulty::Expert,
        };
        self.brains.insert(entity, TfBotBrain::new(entity, difficulty, None));
    }
    fn left(&mut self, entity: i32) {
        self.brains.remove(&entity);
    }
    fn think(&mut self, world: &mut World, entity: i32) -> UserCmd {
        self.manager.update(world);
        self.brains
            .get_mut(&entity)
            .map_or_else(UserCmd::default, |brain| brain.think(world, &mut self.manager, entity))
    }
}

pub struct Tf2Game {
    pub host: Tf2MatchHost,
    goods: Option<Arc<Goods>>,
}

impl Tf2Game {
    pub fn new(
        options: MatchOptions,
        level: Level,
        difficulty: i32,
        bsp: Arc<BspFile>,
        goods: Option<Arc<Goods>>,
    ) -> Self {
        let mut host = Tf2MatchHost::new(options, level);
        host.bot_difficulty = difficulty;
        drive(&mut host, bsp);
        Self::with(host, goods)
    }

    /// Goes on with the match of a host who left.
    pub fn restore(
        checkpoint: &[u8],
        level: Level,
        bsp: Arc<BspFile>,
        goods: Option<Arc<Goods>>,
    ) -> Result<Self, String> {
        let mut host = Tf2MatchHost::restore(checkpoint, level, stand_still).map_err(|e| format!("{e:?}"))?;
        drive(&mut host, bsp);
        Ok(Self::with(host, goods))
    }

    fn with(mut host: Tf2MatchHost, goods: Option<Arc<Goods>>) -> Self {
        if let Some(goods) = &goods {
            host.world.catalog = goods.items.clone();
        }
        Self { host, goods }
    }
}

/// The bots think for themselves from then on.
fn drive(host: &mut Tf2MatchHost, bsp: Arc<BspFile>) {
    let manager = BotManager::with_map(bsp, NavGenOptions::default());
    host.set_bot_driver(Box::new(Bots { manager, brains: BTreeMap::new() }));
}

impl Match for Tf2Game {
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
            Command::Class(class) => MatchCommand::Class((*class).to_owned()),
            Command::Chat { text, team_only } => MatchCommand::Chat { text: text.clone(), team_only: *team_only },
            Command::Voice { menu, item } => MatchCommand::Voice { menu: i64::from(*menu), item: i64::from(*item) },
            Command::Extra(extra) => MatchCommand::Extra(extra.clone()),
            Command::Loadout { class, slots } => {
                let (Some(entity), Some(class)) = (self.host.entity_of(id), TfClass::named(class)) else { return };
                return loadout::apply(&mut self.host.world, self.goods.as_deref(), entity, class, slots);
            }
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
        let players = s.players.into_iter().map(|p| PlayerSummary {
            id: p.id,
            entity: Some(p.entity),
            name: p.name,
            team: p.team,
            class: p.cls,
            score: p.score,
            bot: p.bot,
        });
        Summary {
            map: s.map,
            mode: s.mode,
            tick: s.tick as f64,
            players: players.collect(),
            scores: s.team_scores,
            round: Some(Round { state: s.state.to_owned(), time_left: s.time_left }),
        }
    }
    fn failure(&mut self) -> Option<String> {
        None
    }
}
