//! Bots in the simulation, both in Rust, against both in the TypeScript (`traces/live.ts`).

mod support;

use source_bots::brain::{BotDifficulty, BotManager, TfBotBrain};
use source_bots::nav::generate::NavGenOptions;
use source_sim::constants::MAX_PLAYERS;
use source_sim::game::player::{request_class, request_team};
use source_sim::game::rules::RulesOptions;
use source_sim::game::world::{Map, World, WorldOptions};
use support::*;

#[test]
fn bots_play_the_same_match() {
    for run in list(&fixture("live")["runs"]) {
        let name = run["map"].as_str().unwrap();
        let seed = num(&run["seed"]) as i32;
        let (bsp, map) = read_map(&run["map"]);
        let options = WorldOptions { seed: seed + 5, ..WorldOptions::default() };
        let rules = RulesOptions {
            preround_time: 1.0,
            instant_respawn: seed % 2 == 0,
            respawn_wave_time: 3.0,
            ..RulesOptions::default()
        };
        let mut world = World::new(Map::Brushes(Box::new(map)), bsp.entities.clone(), options, rules, &[]);
        // The mesh is made while they play.
        let mut mgr = BotManager::with_map(bsp, NavGenOptions::default());
        let mut bots = Vec::new();
        for (i, bot) in list(&run["bots"]).iter().enumerate() {
            let id = world.add_player(&format!("p{i}"), true).unwrap();
            world.with_rules(|world, rules| {
                request_team(world, rules, id, num(&bot[0]) as i32);
                request_class(world, rules, id, num(&bot[1]) as i32);
            });
            if bot[3] == true {
                mgr.fixed_class.insert(id, num(&bot[1]) as i32);
            }
            let difficulty = BotDifficulty::named(bot[2].as_str().unwrap()).unwrap();
            bots.push((id, TfBotBrain::new(id, difficulty, None)));
        }
        let chunk = num(&run["chunk"]) as usize;
        let mut all = Vec::new();
        for (n, was) in list(&run["chunks"]).iter().enumerate() {
            for tick in n * chunk..(n + 1) * chunk {
                for (id, brain) in &mut bots {
                    let mut cmd = brain.think(&mut world, &mut mgr, *id);
                    all.extend([cmd.forward_move, cmd.side_move, cmd.buttons.into(), cmd.weapon_select.into()]);
                    all.extend([cmd.view_angles.x, cmd.view_angles.y]);
                    cmd.command_number = tick as i32 + 1;
                    cmd.tick_count = world.tick_count as i32;
                    cmd.random_seed = tick as i32 * 31;
                    world.queue_command(*id, cmd);
                }
                world.step();
                world.drain_events();
                for (id, _) in &bots {
                    let (core, player) = (world.entity(*id).unwrap(), world.tf_player(*id).unwrap());
                    all.extend([core.origin.x, core.origin.y, core.origin.z, core.health, player.player_class.into()]);
                }
            }
            assert_eq!(
                hash(&all),
                num(was),
                "{name}, ticks from {}: {}",
                n * chunk,
                if chunk == 1 { format!("{all:?}") } else { String::new() }
            );
            all.clear();
        }
        let moved = bots.iter().filter(|(_, brain)| brain.stats.distance_moved > 1000.0).count();
        assert!(moved * 2 > bots.len() && bots.len() < MAX_PLAYERS, "{name}: {moved} bots moved");
    }
}
