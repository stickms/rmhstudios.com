//! A recorded match of `traces/match.ts`, played again and compared tick by tick.

use super::support::*;
use serde_json::Value as Json;
use source_formats::keyvalues::BspEntity;
use source_sim::Vec3;
use source_sim::game::buildings::{self, SentryRocket};
use source_sim::game::conditions::PERMANENT_CONDITION;
use source_sim::game::damage::{RadiusDamageInfo, radius_damage};
use source_sim::game::damage_info::DamageInfo;
use source_sim::game::items::schema::{Catalog, CatalogItem, Loadout};
use source_sim::game::player;
use source_sim::game::projectiles::{Pipebomb, Rocket, Syringe};
use source_sim::game::projectiles_arrow::Arrow;
use source_sim::game::projectiles_energy::{EnergyBall, EnergyRing};
use source_sim::game::projectiles_fireball::Fireball;
use source_sim::game::projectiles_orb::Orb;
use source_sim::game::projectiles_unlock::{Flare, GasManager, Jar};
use source_sim::game::rules::RulesOptions;
use source_sim::game::testworld::{BoxWorld, box_brush};
use source_sim::game::weapons;
use source_sim::game::weapons::flamethrower::FlameManager;
use source_sim::game::weapons::sniper::SniperDot;
use source_sim::game::world::{Map, World, WorldOptions};
use source_sim::net::event_codec::{Value, WireEvent};
use source_sim::net::schema::{self, NET_PLAYER, NET_WEAPON};
use source_sim::net::snapshot::NetValue;
use source_sim::types::UserCmd;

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

fn state_of(w: &mut World, ids: &[i32], builds: bool) -> Vec<(String, f64)> {
    let mut state = Vec::new();
    let players = schema::by_id(NET_PLAYER).unwrap();
    let weapons = schema::by_id(NET_WEAPON).unwrap();
    for &id in ids {
        let e = w.entity(id).unwrap();
        let p = w.tf_player(id).unwrap();
        for f in &players.fields {
            use source_sim::game::entity::Class;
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
        state.extend([
            (format!("{id}.core.health"), e.health),
            (format!("{id}.core.max"), e.max_health),
            (format!("{id}.core.solid"), f64::from(e.solid)),
            (format!("{id}.core.flags"), f64::from(e.flags)),
            (format!("{id}.stats"), f64::from(hash(&stats))),
            (format!("{id}.burn"), p.afterburn_duration),
        ]);
        for x in p.weapons.iter().flatten() {
            for f in &weapons.fields {
                state.push((format!("{id}.w{}.{}", x.stats.slot, f.name), net(&x.net_field(id, f.name, p))));
            }
        }
    }
    for id in w.ids() {
        let Some(e) = w.entity(id) else { continue };
        let state_of_projectile = if let Some(x) = w.class::<Rocket>(id) {
            &x.state
        } else if let Some(x) = w.class::<Pipebomb>(id) {
            &x.state
        } else if let Some(x) = w.class::<Syringe>(id) {
            &x.state
        } else if let Some(x) = w.class::<Jar>(id) {
            &x.state
        } else if let Some(x) = w.class::<GasManager>(id) {
            &x.state
        } else if let Some(x) = w.class::<Flare>(id) {
            &x.state
        } else if let Some(x) = w.class::<Arrow>(id) {
            &x.state
        } else if let Some(x) = w.class::<Orb>(id) {
            &x.state
        } else if let Some(x) = w.class::<SentryRocket>(id) {
            &x.state
        } else if let Some(x) = w.class::<Fireball>(id) {
            &x.state
        } else if let Some(x) = w.class::<EnergyRing>(id) {
            &x.state
        } else if let Some(x) = w.class::<EnergyBall>(id) {
            &x.state
        } else {
            continue;
        };
        for (n, v) in [
            ("x", e.origin.x),
            ("y", e.origin.y),
            ("z", e.origin.z),
            ("vx", e.velocity.x),
            ("vy", e.velocity.y),
            ("vz", e.velocity.z),
            ("ax", e.angles.x),
            ("ay", e.angles.y),
            ("az", e.angles.z),
            ("damage", state_of_projectile.damage),
            ("crit", f64::from(state_of_projectile.crit_type)),
        ] {
            state.push((format!("e{id}.{n}"), v));
        }
    }
    for id in w.ids() {
        let (Some(e), Some(dot)) = (w.entity(id), w.class::<SniperDot>(id)) else { continue };
        let n = [e.origin.x, e.origin.y, e.origin.z, e.angles.x, e.angles.y, e.angles.z, dot.charge_start_time];
        state.push((format!("dot{id}"), f64::from(hash(&n))));
    }
    for id in w.ids() {
        let Some(m) = w.class::<FlameManager>(id) else { continue };
        let mut n = vec![m.points.len() as f64];
        n.extend(m.points.iter().flat_map(|q| [q.pos.x, q.pos.y, q.pos.z, q.vel.x, q.vel.y, q.vel.z]));
        state.push((format!("fm{id}"), f64::from(hash(&n))));
    }
    for id in w.ids() {
        if let Some(c) = w.class::<source_sim::game::entities::MathCounter>(id) {
            state.push((format!("count{id}"), c.value));
        } else if let Some(p) = w.class::<source_sim::game::pickups::Powerup>(id) {
            let e = w.entity(id).unwrap();
            let h = hash(&[
                f64::from(u8::from(p.respawning)),
                f64::from(u8::from(p.disabled)),
                f64::from(e.effects),
                e.next_think,
            ]);
            state.push((format!("item{id}"), f64::from(h)));
        }
    }
    if builds {
        for id in w.ids() {
            let Some(e) = w.entity(id).filter(|_| w.is_base_object(id)) else { continue };
            let fields = w.with_volume(id, |c| {
                let s = schema::by_id(c.net_schema(e).unwrap()).unwrap();
                s.fields.iter().map(|f| (f.name, net(&c.net_field_in(w, None, e, f.name)))).collect::<Vec<_>>()
            });
            for (name, v) in fields.unwrap() {
                state.push((format!("{}{id}.{name}", e.classname), v));
            }
            for (n, v) in [("health", e.health), ("x", e.origin.x), ("y", e.origin.y), ("think", e.next_think)] {
                state.push((format!("{id}.{n}"), v));
            }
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
    let id = |i: usize| ids[p[i] as usize];
    match n(0) as i32 {
        0 => {
            let attacker = id(2);
            let info = DamageInfo {
                attacker,
                inflictor: attacker,
                damage_type: n(3) as u32,
                damage: n(4),
                weapon_id: n(5) as i32,
                custom_kill: n(6) as i32,
                crit_type: n(7) as i32,
                weapon_def_index: n(8) as i32,
                position: w.entity(attacker).unwrap().origin,
                ..Default::default()
            };
            let victim = id(1);
            w.with_rules(|w, rules| w.apply_damage(rules, victim, &info));
        }
        1 => {
            let provider = id(4);
            let duration = if n(3) < 0.0 { PERMANENT_CONDITION } else { n(3) };
            w.tf_player_mut(id(1)).unwrap().cond.add(n(2) as usize, duration, provider);
        }
        2 => {
            let (a, b) = (id(1), id(2));
            let victim = w.tf_player_mut(a).unwrap();
            if n(5) != 0.0 {
                victim.remove_healer(b);
            } else {
                victim.add_healer(b, n(3), 1.5, n(4) != 0.0);
            }
            w.tf_player_mut(b).unwrap().heal_target = if n(5) != 0.0 { 0 } else { a };
        }
        3 => {
            let a = id(1);
            w.with_rules(|w, rules| player::request_class(w, rules, a, n(2) as i32));
        }
        4 => {
            let a = id(1);
            w.with_rules(|w, rules| {
                if n(3) != 0.0 {
                    player::commit_suicide(w, rules, a, false);
                } else {
                    player::request_team(w, rules, a, n(2) as i32);
                }
            });
        }
        9 => {
            w.with_rules(|w, rules| weapons::request_disguise(w, rules, id(1), n(2) as i32, n(3) as i32));
        }
        5 => w.with_rules(|w, rules| player::regenerate(w, rules, id(1), n(2) != 0.0)),
        6 => {
            let attacker = id(1);
            let info = DamageInfo {
                attacker,
                inflictor: attacker,
                damage: n(5),
                damage_type: n(8) as u32,
                weapon_id: 22,
                ..Default::default()
            };
            let mut r = RadiusDamageInfo::new(info, Vec3::new(n(2), n(3), n(4)), n(6));
            r.rj_radius = n(7);
            w.with_rules(|w, rules| radius_damage(w, rules, &mut r));
        }
        7 => w.entity_mut(id(1)).unwrap().velocity = Vec3::new(n(2), n(3), n(4)),
        8 => w.tf_player_mut(id(1)).unwrap().buddha = n(2) != 0.0,
        15 => {
            let a = id(1);
            if w.is_alive(a) {
                w.with_rules(|w, rules| buildings::handle_build_command(w, rules, a, true, n(2) as i32, n(3) as i32));
            }
        }
        16 => w.tf_player_mut(id(1)).unwrap().ammo[3] = 200,
        10 => w.entity_mut(id(1)).unwrap().origin = Vec3::new(n(2), n(3), n(4)),
        11 => w.tf_player_mut(id(1)).unwrap().meters[n(2) as usize] = n(3),
        12 => w.entity_mut(id(1)).unwrap().health = n(2),
        _ => {
            let p = w.tf_player_mut(id(1)).unwrap();
            if p.life_state == source_sim::game::rules::LIFE_ALIVE {
                for i in 1..p.ammo.len() {
                    p.ammo[i] = p.max_ammo[i];
                }
            }
        }
    }
}

fn loadout(v: &Json) -> Loadout {
    v.as_object().expect("slots").iter().map(|(k, e)| (k.clone(), (num(&e["item"]) as i32).into())).collect()
}

/// Plays every run of the fixture and returns how often each kind of event was reached.
pub fn replay(name: &str) -> std::collections::BTreeMap<String, usize> {
    let debug: Vec<usize> =
        std::env::var("DEBUG").unwrap_or_default().split(',').filter_map(|s| s.parse().ok()).collect();
    let recording = fixture(name);
    let catalog: &[Json] = recording["catalog"].as_array().map_or(&[], Vec::as_slice);
    // What the recordings must have reached.
    let mut reached = std::collections::BTreeMap::<String, usize>::new();
    for (run, sc) in list(&recording["runs"]).iter().enumerate() {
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
                WorldOptions {
                    seed: num(&sc["seed"]) as i32,
                    friendly_fire: sc["friendlyFire"].as_bool().unwrap(),
                    ..WorldOptions::default()
                },
                RulesOptions {
                    preround_time: 1.0,
                    respawn_wave_time: 2.0,
                    instant_respawn: sc["instant"].as_bool().unwrap(),
                    ..RulesOptions::default()
                },
                &[],
            )
        };
        let catalog = std::sync::Arc::new(
            catalog
                .iter()
                .map(|v| serde_json::from_value::<CatalogItem>(v.clone()).expect("a catalog item"))
                .map(|i| (i.id, i))
                .collect::<Catalog>(),
        );
        let make = || {
            let mut w = make();
            w.catalog = catalog.clone();
            w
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
            let id = w.add_player(&format!("p{i}"), j[2] != 0.0).unwrap();
            if let Some(chosen) = sc["loadouts"].get(i) {
                for c in list(chosen) {
                    w.tf_player_mut(id).unwrap().set_class_loadout(num(&c[0]) as i32, Some(loadout(&c[1])));
                }
            }
            w.with_rules(|w, rules| {
                player::request_team(w, rules, id, j[0] as i32);
                player::request_class(w, rules, id, j[1] as i32);
            });
            let p = w.tf_player_mut(id).unwrap();
            (p.lerp_ticks, p.latency) = (j[3], j[4]);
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
                if p[0] == 13 {
                    let id = ids[num(&p[1]) as usize];
                    w.tf_player_mut(id).unwrap().set_class_loadout(num(&p[2]) as i32, Some(loadout(&p[3])));
                    w.with_rules(|w, rules| player::regenerate(w, rules, id, true));
                } else {
                    poke(&mut w, &ids, &nums(p));
                }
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
            if debug == [run + 1, t] {
                for e in w.events.iter() {
                    println!("EVENT {:?}", WireEvent::from(e));
                }
            }
            let state = state_of(&mut w, &ids, sc["builds"].as_bool().unwrap_or(false));
            if debug == [run + 1, t] {
                println!("{}", serde_json::to_string(&state).unwrap());
            }
            for (k, _) in &state {
                if let Some(kind) = k.strip_prefix("event") {
                    *reached.entry(kind.split_once('.').map_or(kind, |k| k.1).to_string()).or_default() += 1;
                }
            }
            let got = hash(&state.iter().map(|s| s.1).collect::<Vec<_>>());
            assert_eq!(f64::from(got), num(&hashes[t]), "{name} run {} tick {t}", run + 1);
        }
    }
    reached
}
