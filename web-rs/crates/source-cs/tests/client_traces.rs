//! A predicting client against the TypeScript's (`traces/client.ts`): put back from the host's records every 25 ticks,
//! running the host's commands in between, without authority over anything.

mod support;

use source_cs::net_schema::{NET_CS_PLAYER, NET_CS_WEAPON};
use source_cs::player::{self, cs_player, restore};
use source_cs::world::{CsMode, CsWorld, CsWorldInit};
use source_sim::Vec3;
use source_sim::game::entity::Class;
use source_sim::game::world::{Map, WorldOptions};
use source_sim::net::schema::by_id;
use source_sim::net::snapshot::NetValue;
use source_sim::types::UserCmd;
use std::collections::HashMap;
use support::*;

const NAMES: [&str; 13] = [
    "ak47",
    "m4a1",
    "awp",
    "glock",
    "hkp2000",
    "nova",
    "mac10",
    "mp9",
    "hegrenade",
    "flashbang",
    "molotov",
    "knife",
    "c4",
];
const BUTTONS: [u32; 6] = [1, 2, 4, 2048, 8192, 1 << 17];

fn world(seed: i32, is_server: bool) -> (CsWorld, i32) {
    let doc = fixture("match");
    let mut w = CsWorld::new(CsWorldInit {
        map: Map::Still(Box::new(box_world(&doc["brushes"]))),
        entities: entities(&doc["entities"]),
        mode: CsMode::De,
        weapons: weapon_table(),
        settings: &|s| {
            s.freeze_time = 0.0;
            s.round_time = 5.0;
        },
        options: WorldOptions { seed, is_server, lag_compensation: is_server, ..Default::default() },
    });
    let p = w.add_player("p", false).unwrap();
    w.request_team(p, 2 + seed % 2);
    w.request_class(p);
    for _ in 0..4 {
        w.step();
    }
    (w, p)
}

fn put_back(host: &mut CsWorld, client: &mut CsWorld, p: i32) {
    type Map = HashMap<&'static str, NetValue>;
    host.refresh_records();
    let (e, me) = (host.entity(p).unwrap(), cs_player(host, p).unwrap());
    let rec: Map = by_id(NET_CS_PLAYER).unwrap().fields.iter().map(|f| (f.name, me.net_field(e, f.name))).collect();
    let weapons: Vec<(usize, Map)> = me
        .weapons
        .iter()
        .flatten()
        .map(|x| {
            let fields = &by_id(NET_CS_WEAPON).unwrap().fields;
            (x.slot(), fields.iter().map(|f| (f.name, x.net_field(p, f.name))).collect())
        })
        .collect();
    let get = |k: &str| rec[k].clone();
    let each: Vec<_> = weapons.iter().map(|(s, m)| (*s, |k: &str| m[k].clone())).collect();
    let each: Vec<(usize, player::Record)> = each.iter().map(|(s, f)| (*s, f as player::Record)).collect();
    restore(client, p, &get, &each);
    client.tick_count = host.tick_count;
    client.curtime = host.curtime;
}

fn state(w: &mut CsWorld, p: i32) -> Vec<f64> {
    w.refresh_records();
    let (e, me) = (w.entity(p).unwrap(), cs_player(w, p).unwrap());
    let fields = &by_id(NET_CS_PLAYER).unwrap().fields;
    let mut out: Vec<f64> = fields.iter().map(|f| net(&me.net_field(e, f.name))).collect();
    for x in me.weapons.iter().flatten() {
        out.extend(by_id(NET_CS_WEAPON).unwrap().fields.iter().map(|f| net(&x.net_field(p, f.name))));
        out.extend(x.gun().iter().flat_map(|g| g.last_shot_dirs.iter().flat_map(|d| [d.x, d.y, d.z])));
    }
    out.push(w.drain_events().len() as f64);
    out
}

#[test]
fn a_predicting_client_is_the_typescripts() {
    let doc = fixture("client");
    let mut ticks = 0;
    for run in list(&doc["runs"]) {
        let seed = num(&run["seed"]) as i32;
        let hashes = nums(&run["hashes"]);
        let mut r = Rng::new((seed * 31 + 7) as u32);
        let (mut host, p) = world(seed, true);
        let (mut client, _) = world(seed, false);
        let (mut buttons, mut fwd, mut yaw, mut pitch) = (0, 0.0, 0.0, 0.0);
        for t in 0..1200 {
            if t % 25 == 0 {
                if r.chance(0.7) {
                    let name = format!("weapon_{}", r.pick(&NAMES));
                    if let Some(slot) = player::give_named_weapon(&mut host, p, &name) {
                        player::switch_to_slot(&mut host, p, slot as i32);
                    }
                }
                if r.chance(0.3) {
                    host.entity_mut(p).unwrap().velocity.z = 300.0;
                }
                put_back(&mut host, &mut client, p);
            }
            if r.chance(0.08) {
                buttons = 0;
                for bit in BUTTONS {
                    if r.chance(0.2) {
                        buttons |= bit;
                    }
                }
                if r.chance(0.5) {
                    buttons |= 1;
                }
                fwd = r.pick(&[-450.0, 0.0, 450.0]);
                yaw = r.num(-180, 180);
                pitch = r.num(-60, 60);
            }
            let random_seed = r.int(0, 1 << 30);
            let weapon_select = if r.chance(0.03) { r.int(1, 5) } else { 0 };
            let mut h = SEED;
            for w in [&mut host, &mut client] {
                let cmd = UserCmd {
                    command_number: t,
                    tick_count: w.tick_count as i32 + 1,
                    view_angles: Vec3::new(pitch, yaw, 0.0),
                    forward_move: fwd,
                    buttons,
                    weapon_select,
                    random_seed,
                    ..Default::default()
                };
                w.queue_command(p, cmd);
                w.step();
                h = hash_from(&state(w, p), h);
            }
            if t % 5 == 4 {
                assert_eq!(f64::from(h), hashes[t as usize / 5], "seed {seed}, tick {t}");
            }
            ticks += 1;
        }
    }
    println!("{ticks} ticks of a host and its client");
}
