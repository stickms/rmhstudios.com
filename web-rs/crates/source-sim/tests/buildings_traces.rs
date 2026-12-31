//! Engineer buildings and the sapper against the TypeScript's `GameWorld` (`traces/buildings.ts`), tick by
//! tick. `DEBUG=seed,tick` prints a tick.

mod support;

use serde_json::Value as Json;
use source_formats::keyvalues::BspEntity;
use source_sim::Vec3;
use source_sim::game::buildings::{self, SentryRocket};
use source_sim::game::damage_info::DamageInfo;
use source_sim::game::entity::Class;
use source_sim::game::pickups::DroppedAmmoPack;
use source_sim::game::player;
use source_sim::game::projectiles::{Pipebomb, Rocket, Syringe};
use source_sim::game::rules::RulesOptions;
use source_sim::game::testworld::{BoxWorld, box_brush};
use source_sim::game::world::{Map, World, WorldOptions};
use source_sim::net::event_codec::{Value, WireEvent};
use source_sim::net::schema::{self, NET_PLAYER, NET_WEAPON};
use source_sim::net::snapshot::NetValue;
use source_sim::types::UserCmd;
use support::*;

fn value_hash(v: &Value) -> f64 {
    let h = |n: &[f64]| f64::from(hash(n));
    match v {
        Value::Null => h(&[0.0]),
        Value::Bool(b) => h(&[1.0, f64::from(u8::from(*b))]),
        Value::Num(n) => h(&[2.0, *n]),
        Value::Str(s) => h(&[3.0, hash_string(s)]),
        Value::Vec(v) => h(&[4.0, v.x, v.y, v.z]),
        Value::Array(a) => {
            let mut n = vec![5.0, a.len() as f64];
            n.extend(a.iter().map(value_hash));
            h(&n)
        }
        Value::Object(o) => object_hash(o.clone()),
    }
}

fn object_hash(mut o: Vec<(String, Value)>) -> f64 {
    o.sort_by(|a, b| a.0.cmp(&b.0));
    let mut n = vec![6.0];
    for (k, v) in &o {
        n.extend([hash_string(k), value_hash(v)]);
    }
    f64::from(hash(&n))
}

fn net(v: &NetValue) -> f64 {
    match v {
        NetValue::Str(s) => hash_string(s),
        NetValue::Bool(b) => f64::from(u8::from(*b)),
        NetValue::Num(n) => *n,
    }
}

fn state_of(w: &mut World, ids: &[i32]) -> Vec<(String, f64)> {
    let mut state = Vec::new();
    let players = schema::by_id(NET_PLAYER).unwrap();
    let weapons = schema::by_id(NET_WEAPON).unwrap();
    for &id in ids {
        let e = w.entity(id).unwrap();
        let p = w.tf_player(id).unwrap();
        for f in &players.fields {
            state.push((format!("{id}.{}", f.name), net(&p.net_field(e, f.name))));
        }
        let s = &p.stats;
        let stats = [
            s.kills,
            s.deaths,
            s.assists,
            s.dominations,
            s.revenges,
            s.captures,
            s.defenses,
            s.destructions,
            s.healing,
            s.damage,
            s.invulns,
            s.teleports,
            s.backstabs,
            s.headshots,
            s.suicides,
            s.bonus_points,
            s.flag_returns,
        ];
        state.extend([(format!("{id}.core.health"), e.health), (format!("{id}.stats"), f64::from(hash(&stats)))]);
        for x in p.weapons.iter().flatten() {
            for f in &weapons.fields {
                state.push((format!("{id}.w{}.{}", x.stats.slot, f.name), net(&x.net_field(id, f.name, p))));
            }
        }
    }
    for id in w.ids() {
        let Some(e) = w.entity(id).filter(|_| id > 32) else { continue };
        let listed = w.is_base_object(id)
            || w.class::<Rocket>(id).is_some()
            || w.class::<Pipebomb>(id).is_some()
            || w.class::<Syringe>(id).is_some()
            || w.class::<SentryRocket>(id).is_some()
            || w.class::<DroppedAmmoPack>(id).is_some();
        if !listed {
            continue;
        }
        let fields = w.with_volume(id, |c| {
            let s = schema::by_id(c.net_schema(e).unwrap()).unwrap();
            s.fields.iter().map(|f| (f.name, net(&c.net_field_in(w, None, e, f.name)))).collect::<Vec<_>>()
        });
        for (name, v) in fields.unwrap() {
            state.push((format!("{}{id}.{name}", e.classname), v));
        }
        for (n, v) in [
            ("x", e.origin.x),
            ("y", e.origin.y),
            ("z", e.origin.z),
            ("vx", e.velocity.x),
            ("yaw", e.angles.y),
            ("health", e.health),
            ("think", e.next_think),
            ("solid", f64::from(e.solid)),
        ] {
            state.push((format!("{id}.{n}"), v));
        }
    }
    state.push(("rules".into(), f64::from(w.rules().unwrap().state)));
    for (k, e) in w.drain_events().iter().enumerate() {
        let wire = WireEvent::from(e);
        let mut fields = wire.fields.clone();
        let h = if wire.kind == "sound" {
            fields.retain(|(k, _)| ["name", "entity", "pos", "volume", "notTo"].contains(&k.as_str()));
            if !fields.iter().any(|f| f.0 == "entity") {
                fields.push(("entity".into(), Value::Num(0.0)));
            }
            object_hash(fields)
        } else {
            fields.push(("type".into(), Value::Str(wire.kind.clone())));
            object_hash(fields)
        };
        state.push((format!("event{k}.{}", wire.kind), h));
    }
    state
}

fn poke(w: &mut World, ids: &[i32], p: &[f64]) {
    let n = |i: usize| p[i];
    let int = |i: usize| p[i] as i32;
    if int(0) == 9 {
        let zone = w.find_by_name("nobuild", None, None, None).first().copied();
        if let Some(zone) = zone {
            let input = if n(1) != 0.0 { "SetActive" } else { "SetInactive" };
            w.with_rules(|w, rules| w.accept_input(rules, zone, input, "", None, None));
        }
        return;
    }
    let id = ids[p[1] as usize];
    match int(0) {
        kind @ (0 | 1) => {
            if w.is_alive(id) {
                w.with_rules(|w, rules| buildings::handle_build_command(w, rules, id, kind == 0, int(2), int(3)));
            }
        }
        2 => w.tf_player_mut(id).unwrap().ammo[3] = 200,
        3 => {
            w.with_rules(|w, rules| player::switch_to_slot(w, rules, id, int(2)));
        }
        4 => {
            let e = w.entity_mut(id).unwrap();
            e.origin = Vec3::new(n(2), n(3), n(4));
            e.velocity = Vec3::ZERO;
        }
        kind @ (5 | 6) => {
            let from = if kind == 5 { ids[p[2] as usize] } else { id };
            let list: Vec<i32> = w.buildings.iter().copied().filter(|&b| w.entity(b).is_some()).collect();
            let victim =
                if kind == 5 { Some(id) } else { (!list.is_empty()).then(|| list[int(2) as usize % list.len()]) };
            let Some(victim) = victim else { return };
            let info = DamageInfo {
                attacker: from,
                inflictor: from,
                damage: n(3),
                position: w.entity(from).unwrap().origin,
                ..Default::default()
            };
            w.with_rules(|w, rules| w.apply_damage(rules, victim, &info));
        }
        7 => w.with_rules(|w, rules| player::request_class(w, rules, id, int(2))),
        _ => w.with_rules(|w, rules| player::request_team(w, rules, id, int(2))),
    }
}

#[test]
fn every_tick_is_the_typescripts() {
    let debug: Vec<usize> =
        std::env::var("DEBUG").unwrap_or_default().split(',').filter_map(|s| s.parse().ok()).collect();
    // What the recordings must have reached.
    let mut reached = std::collections::BTreeMap::<String, usize>::new();
    for (run, sc) in list(&fixture("buildings")["runs"]).iter().enumerate() {
        let volumes: &[Json] = sc["volumes"].as_array().map_or(&[], Vec::as_slice);
        let make = || {
            let brushes = list(&sc["boxes"])
                .iter()
                .map(|b| {
                    let n = nums(b);
                    box_brush(Vec3::new(n[0], n[1], n[2]), Vec3::new(n[3], n[4], n[5]))
                })
                .collect();
            let bsp = |p: &[(&str, String)]| BspEntity {
                props: p.iter().map(|(k, v)| ((*k).into(), v.as_str().into())).collect(),
            };
            let mut entities = vec![bsp(&[("classname", "worldspawn".into())])];
            for s in list(&sc["spawns"]) {
                let n = nums(s);
                entities.push(bsp(&[
                    ("classname", "info_player_teamspawn".into()),
                    ("origin", format!("{} {} {}", n[0], n[1], n[2])),
                    ("angles", format!("0 {} 0", n[3])),
                    ("TeamNum", format!("{}", n[4])),
                ]));
            }
            for v in volumes {
                entities.push(BspEntity {
                    props: list(&v["kv"])
                        .iter()
                        .map(|p| (p[0].as_str().unwrap().into(), p[1].as_str().unwrap().into()))
                        .collect(),
                });
            }
            World::new(
                Map::Still(Box::new(BoxWorld::new(brushes))),
                entities,
                WorldOptions { seed: num(&sc["seed"]) as i32, ..WorldOptions::default() },
                RulesOptions {
                    preround_time: 1.0,
                    respawn_wave_time: 2.0,
                    instant_respawn: true,
                    ..RulesOptions::default()
                },
                &[],
            )
        };
        let mut w = make();
        for (i, v) in volumes.iter().enumerate() {
            if v["size"].is_null() {
                continue;
            }
            let n = nums(&v["size"]);
            let e = w.entity_mut((33 + list(&sc["spawns"]).len() + i) as i32).unwrap();
            e.mins = Vec3::new(n[0], n[1], n[2]);
            e.maxs = Vec3::new(n[3], n[4], n[5]);
        }
        let mut ids = Vec::new();
        for (i, j) in list(&sc["joins"]).iter().enumerate() {
            let j = nums(j);
            let id = w.add_player(&format!("p{i}"), false).unwrap();
            w.with_rules(|w, rules| {
                player::request_team(w, rules, id, j[0] as i32);
                player::request_class(w, rules, id, j[1] as i32);
            });
            ids.push(id);
        }
        let hashes: &[Json] = list(&sc["hashes"]);
        for (t, tick) in list(&sc["ticks"]).iter().enumerate() {
            // Now and then the match goes on in another world, restored from a checkpoint.
            if t % 97 == 50 {
                let bytes = w.checkpoint().expect("a checkpoint");
                w = make();
                w.restore(&bytes).expect("restored");
            }
            for p in list(&tick[0]) {
                poke(&mut w, &ids, &nums(p));
            }
            for c in list(&tick[1]) {
                let c = nums(c);
                w.queue_command(
                    ids[c[0] as usize],
                    UserCmd {
                        command_number: t as i32,
                        tick_count: c[8] as i32,
                        view_angles: Vec3::new(c[1], c[2], 0.0),
                        forward_move: c[3],
                        side_move: c[4],
                        up_move: 0.0,
                        buttons: c[5] as u32,
                        weapon_select: c[6] as i32,
                        random_seed: c[7] as i32,
                    },
                );
            }
            w.step();
            let state = state_of(&mut w, &ids);
            if debug == [run + 1, t] {
                println!("{}", serde_json::to_string(&state).unwrap());
            }
            for (k, _) in &state {
                if let Some(kind) = k.strip_prefix("event") {
                    *reached.entry(kind.split_once('.').map_or(kind, |k| k.1).to_string()).or_default() += 1;
                }
            }
            let got = hash(&state.iter().map(|s| s.1).collect::<Vec<_>>());
            assert_eq!(f64::from(got), num(&hashes[t]), "run {} tick {t}", run + 1);
        }
    }
    println!("{reached:?}");
    for kind in ["damage", "death", "object", "sound", "effect", "pickup"] {
        assert!(reached.get(kind).is_some_and(|&n| n > 20), "{kind}: {reached:?}");
    }
}
