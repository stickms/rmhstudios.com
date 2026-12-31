//! Matches of ten bots against the TypeScript's (`traces/bots.ts`): every ten ticks what they pressed and where they
//! are. `DEBUG=seed,block` prints a block's ticks; `FIXTURES=<dir>` reads a longer recording.

mod common;

use common::{Room, list, num};
use cs_client::bots::{Crew, CsBot};
use source_bots::brain::BotDifficulty;
use source_cs::player::cs_player;
use source_cs::world::{CsMode, CsWorld, CsWorldInit};
use source_sim::game::world::WorldOptions;
use source_sim::net::bitbuf::to_uint32;

fn hash(values: &[f64]) -> f64 {
    let mut h: u32 = 0x811c_9dc5;
    for &v in values {
        for b in (v + 0.0).to_le_bytes() {
            h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
    }
    f64::from(h)
}

#[test]
fn bots_play_the_typescripts_matches() {
    let room = Room::read();
    let debug = std::env::var("DEBUG").unwrap_or_default();
    for run in list(&room.doc["runs"]) {
        let seed = num(&run["seed"]) as i32;
        let mut w = CsWorld::new(CsWorldInit {
            map: room.map(),
            entities: room.entities.clone(),
            mode: if seed % 3 == 0 { CsMode::Dm } else { CsMode::De },
            weapons: room.items.clone(),
            settings: &|s| {
                s.freeze_time = 2.0;
                s.round_restart_delay = 1.0;
                s.start_money = if seed % 2 == 1 { 800.0 } else { 8000.0 };
                s.c4_timer = 15.0;
            },
            options: WorldOptions { seed: seed * 131, ..WorldOptions::default() },
        });
        let mut crew = Crew::with_mesh(room.nav.clone());
        let levels = [BotDifficulty::Easy, BotDifficulty::Normal, BotDifficulty::Hard, BotDifficulty::Expert];
        let mut bots = Vec::new();
        for i in 0..10 {
            let id = w.add_player(&format!("p{i}"), true).unwrap();
            w.request_team(id, 2 + i % 2);
            w.request_class(id);
            let level = if seed % 4 < 2 {
                levels[((i + (i >> 2) + seed) % 4) as usize]
            } else {
                levels[if i % 2 == 1 { 0 } else { 3 }]
            };
            bots.push((id, CsBot::new(id, level)));
        }
        let mut block = Vec::new();
        for (n, was) in list(&run["hashes"]).iter().enumerate() {
            for t in n * 10..n * 10 + 10 {
                for (id, bot) in &mut bots {
                    let mut cmd = bot.think(&mut w, &mut crew, *id);
                    cmd.command_number = t as i32 + 1;
                    cmd.tick_count = w.tick_count as i32 + 1;
                    let seed = (t + 1) as f64 * 2_654_435_761.0 + f64::from(*id);
                    cmd.random_seed = (to_uint32(seed) >> 1) as i32;
                    block.extend([cmd.forward_move, cmd.side_move, cmd.buttons.into(), cmd.weapon_select.into()]);
                    block.extend([cmd.view_angles.x, cmd.view_angles.y]);
                    w.queue_command(*id, cmd);
                }
                w.step();
                w.drain_events();
                for (id, _) in &bots {
                    let (e, p) = (w.entity(*id).unwrap(), cs_player(&w, *id).unwrap());
                    block.extend([e.origin.x, e.origin.y, e.origin.z, e.health, p.money, p.active_slot.into()]);
                }
            }
            if debug == format!("{seed},{n}") {
                eprintln!("{block:?}");
            }
            assert_eq!(hash(&block), num(was), "match {seed}, block {n}");
            block.clear();
        }
    }
}
