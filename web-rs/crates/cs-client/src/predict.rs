//! The player of this page in a Counter-Strike world that decides nothing (`client/profile.ts`, `createWorld` and
//! `restorePlayer`), for the prediction of `tf2-net`.

use source_cs::data::WeaponTable;
use source_cs::player::{CsPlayer, Record, cs_player, cs_player_mut, restore, run_player};
use source_cs::world::{CsMode, CsWorld, CsWorldInit, cs_mut};
use source_formats::keyvalues::BspEntity;
use source_sim::Vec3;
use source_sim::constants::TICK_INTERVAL;
use source_sim::events::SimEvent;
use source_sim::game::world::{Map, WorldOptions};
use source_sim::net::snapshot::{EntityState, NetValue};
use source_sim::types::UserCmd;
use std::sync::Arc;
use tf2_net::predict::Predicted;
use tf2_net::snapshots::field;

pub struct CsPredicted {
    world: CsWorld,
    id: i32,
}

impl CsPredicted {
    pub fn new(
        map: Map,
        entities: Vec<BspEntity>,
        deathmatch: bool,
        weapons: Arc<WeaponTable>,
        seed: i32,
        name: &str,
    ) -> Option<Self> {
        let options = WorldOptions { seed, is_server: false, lag_compensation: false, ..WorldOptions::default() };
        let mode = if deathmatch { CsMode::Dm } else { CsMode::De };
        let mut world = CsWorld::new(CsWorldInit { map, entities, mode, weapons, settings: &|_| {}, options });
        let id = world.add_player(name, false)?;
        // What a new world says is not for anybody.
        world.drain_events();
        Some(Self { world, id })
    }

    /// The player's number in this world, which is not the one the server knows it by.
    pub fn id(&self) -> i32 {
        self.id
    }
    pub fn player(&self) -> Option<&CsPlayer> {
        cs_player(&self.world, self.id)
    }
    /// As the server's console has it.
    pub fn set_gravity(&mut self, gravity: f64) {
        self.world.gravity = gravity;
        cs_mut(&mut self.world).move_params.gravity = gravity;
    }
}

fn get(of: &EntityState, name: &str) -> NetValue {
    field(of, name).cloned().unwrap_or(NetValue::Num(0.0))
}

impl Predicted for CsPredicted {
    type Event = SimEvent;

    fn origin(&self) -> Vec3 {
        self.world.entity(self.id).map_or(Vec3::ZERO, |e| e.origin)
    }

    fn run(&mut self, cmd: &UserCmd, tick: i64) -> Vec<SimEvent> {
        let (was, id) = ((self.world.tick_count, self.world.curtime), self.id);
        self.world.tick_count = tick;
        self.world.curtime = tick as f64 * TICK_INTERVAL;
        if let Some(p) = cs_player_mut(&mut self.world, id) {
            p.pending_cmds.push(*cmd);
        }
        self.world.with_player(id, run_player);
        (self.world.tick_count, self.world.curtime) = was;
        self.world.drain_events()
    }

    fn set_rules(&mut self, state: Option<i32>, winning_team: Option<i32>) {
        self.world.with_rules(|_, rules| {
            rules.state = state.unwrap_or(rules.state);
            rules.winning_team = winning_team.unwrap_or(rules.winning_team);
        });
    }

    fn restore(&mut self, player: &EntityState, weapons: &[(usize, &EntityState)]) {
        let fields: Vec<_> = weapons.iter().map(|(slot, of)| (*slot, |name: &str| get(of, name))).collect();
        let each: Vec<(usize, Record)> = fields.iter().map(|(slot, of)| (*slot, of as Record)).collect();
        restore(&mut self.world, self.id, &|name: &str| get(player, name), &each);
    }
}
