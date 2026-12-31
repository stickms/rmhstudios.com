//! The player of this page in a world that decides nothing (`client/net/prediction.ts` with `client/game-profile.ts`),
//! for the prediction of `tf2-net`.

use source_formats::keyvalues::BspEntity;
use source_sim::Vec3;
use source_sim::constants::TICK_INTERVAL;
use source_sim::events::SimEvent;
use source_sim::game::items::schema::Catalog;
use source_sim::game::player::{Player, Record, restore, run_command};
use source_sim::game::rules::RulesOptions;
use source_sim::game::world::{Map, World, WorldOptions};
use source_sim::net::snapshot::{EntityState, NetValue};
use source_sim::types::UserCmd;
use std::sync::Arc;
use tf2_net::predict::Predicted;
use tf2_net::snapshots::field;

pub struct Tf2Predicted {
    world: World,
    id: i32,
}

impl Tf2Predicted {
    pub fn new(map: Map, entities: Vec<BspEntity>, catalog: Arc<Catalog>, seed: i32, name: &str) -> Option<Self> {
        let options = WorldOptions { seed, is_server: false, lag_compensation: false, ..WorldOptions::default() };
        let mut world = World::new(map, entities, options, RulesOptions::default(), &[]);
        world.catalog = catalog;
        let id = world.add_player(name, false)?;
        // What a new world says is not for anybody.
        world.drain_events();
        world.predicts = true;
        Some(Self { world, id })
    }

    /// The player's number in this world, which is not the one the server knows it by.
    pub fn id(&self) -> i32 {
        self.id
    }
    pub fn player(&self) -> Option<&Player> {
        self.world.tf_player(self.id)
    }
    /// As the server's console has it.
    pub fn set_gravity(&mut self, gravity: f64) {
        self.world.gravity = gravity;
    }
}

fn get(of: &EntityState, name: &str) -> NetValue {
    field(of, name).cloned().unwrap_or(NetValue::Num(0.0))
}

impl Predicted for Tf2Predicted {
    type Event = SimEvent;

    fn origin(&self) -> Vec3 {
        self.world.entity(self.id).map_or(Vec3::ZERO, |e| e.origin)
    }

    fn run(&mut self, cmd: &UserCmd, tick: i64) -> Vec<SimEvent> {
        let (was, id) = ((self.world.tick_count, self.world.curtime), self.id);
        self.world.tick_count = tick;
        self.world.curtime = tick as f64 * TICK_INTERVAL;
        self.world.with_rules(|w, rules| run_command(w, rules, id, cmd));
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

#[cfg(test)]
mod tests {
    use super::*;
    use source_play::client::Client;
    use source_play::files::Memory;
    use source_play::runtime::Runtime;
    use source_sim::game::entity::Class;
    use tf2_client::input::{Action, Source};
    use tf2_client::settings::Settings;

    /// What no command goes by, and the TypeScript leaves alone too.
    const UNUSED: [&str; 6] = ["inSpawnRoom", "effects", "animEvent", "animEventSeq", "desiredClass", "respawnAt"];

    /// A player who plays, and what the world that predicts says of it once it is set to the server's.
    #[test]
    fn a_restored_player_is_the_servers() {
        for class in ["soldier", "heavy", "sniper", "spy", "engineer", "medic"] {
            let settings = Settings::read(None, tf2_client::Game::Tf2);
            let device = tf2_client::quality::Device { webgl2: true, pixel_ratio: 1.0, ..Default::default() };
            let runtime = Runtime::new(tf2_client::Game::Tf2, settings, &device);
            let map = crate::map::NAME.to_owned();
            let room = crate::Room { map, players: 2, bots: 1, difficulty: 1, class: class.into(), player: "T".into() };
            let mut client = crate::Tf2Client::over(room, runtime, Box::new(Memory::default()), None, 7);
            client.start();
            let package = crate::map::package().expect("the test map");
            let map = Map::Brushes(Box::new(package.collision()));
            let mut ahead =
                Tf2Predicted::new(map, package.bsp.entities.clone(), Arc::default(), 1, "T").expect("a place");
            let (mut wrong, mut alive) = (Vec::new(), 0);
            for i in 0..1200 {
                if i > 300 {
                    client.input().hold(Source::Key, Action::Attack, i % 90 < 60);
                    client.input().hold(Source::Key, Action::Forward, i % 200 < 100);
                }
                client.frame(f64::from(i) * 1000.0 / 60.0);
                if i < 300 || i % 25 != 0 {
                    continue;
                }
                assert_eq!(client.phase(), tf2_net::load::Phase::Running, "{:?}", client.error());
                alive += u32::from(client.net.alive());
                let snap = &client.net.snap;
                let me = snap.local_player().expect("a player");
                let weapons = snap.local_weapons();
                ahead.restore(me, &weapons);
                let player = ahead.player().expect("a player");
                let entity = ahead.world.entity(ahead.id).expect("a player");
                for f in me.schema.fields.iter().filter(|f| !UNUSED.contains(&f.name)) {
                    let (said, ours) = (field(me, f.name), player.net_field(entity, f.name));
                    if said != Some(&ours) {
                        wrong.push(format!("{class} {i} {}: {said:?} is {ours:?}", f.name));
                    }
                }
                for (slot, of) in &weapons {
                    let weapon = player.weapons[*slot].as_ref().expect("a weapon");
                    for f in of.schema.fields.iter() {
                        let (said, ours) = (field(of, f.name), weapon.net_field(me.key as i32, f.name, player));
                        if said != Some(&ours) {
                            wrong.push(format!("{class} {i} weapon {slot} {}: {said:?} is {ours:?}", f.name));
                        }
                    }
                }
            }
            assert!(alive > 5, "{class} lived {alive}");
            wrong.truncate(40);
            assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        }
    }
}
