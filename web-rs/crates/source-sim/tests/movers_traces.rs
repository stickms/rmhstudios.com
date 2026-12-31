//! Doors, moving and switched brushes, triggers with brush models and pickups against the TypeScript's `GameWorld`
//! (`traces/movers.ts`), tick by tick.

mod support;

use serde_json::Value as Json;
use source_formats::keyvalues::BspEntity;
use source_sim::Vec3;
use source_sim::events::SimEvent;
use source_sim::game::entities::{AreaPortal, MathCounter, Mover};
use source_sim::game::player;
use source_sim::game::rules::RulesOptions;
use source_sim::game::testworld::{BrushWorld, box_brush};
use source_sim::game::world::{Map, World, WorldOptions};
use source_sim::types::UserCmd;
use support::*;

fn state_of(w: &mut World, ids: &[i32]) -> Vec<(String, f64)> {
    let mut state = Vec::new();
    for &id in ids {
        let e = w.entity(id).unwrap();
        let p = w.tf_player(id).unwrap();
        for (n, v) in [
            ("x", e.origin.x),
            ("y", e.origin.y),
            ("z", e.origin.z),
            ("vx", e.velocity.x),
            ("vy", e.velocity.y),
            ("vz", e.velocity.z),
            ("health", e.health),
            ("flags", f64::from(e.flags)),
            ("ground", f64::from(p.mv.ground_entity)),
            ("rooms", f64::from(p.respawn_touch_count)),
            ("own", f64::from(p.own_respawn_room_count)),
            ("regen", p.next_regen_time),
            ("life", f64::from(p.life_state)),
        ] {
            state.push((format!("p{id}.{n}"), v));
        }
    }
    for id in w.ids() {
        if id < 33 {
            continue;
        }
        let e = w.entity(id).unwrap();
        let toggle = w.class::<Mover>(id).map_or(0.0, |m| f64::from(m.toggle_state));
        let open = w.class::<AreaPortal>(id).map_or(0.0, |a| f64::from(u8::from(a.open)));
        let value = w.class::<MathCounter>(id).map_or(0.0, |c| c.value);
        for (n, v) in [
            ("x", e.origin.x),
            ("y", e.origin.y),
            ("z", e.origin.z),
            ("ax", e.angles.x),
            ("ay", e.angles.y),
            ("az", e.angles.z),
            ("effects", f64::from(e.effects)),
            ("solid", f64::from(e.solid_flags)),
            ("think", e.next_think),
            ("toggle", toggle),
            ("open", open),
            ("value", value),
        ] {
            state.push((format!("e{id}.{n}"), v));
        }
    }
    for (k, e) in w.drain_events().into_iter().enumerate() {
        let (kind, what) = match &e {
            SimEvent::Sound(s) => ("sound", format!("{} {} {}", s.name, s.entity, u8::from(s.stop))),
            SimEvent::Effect(_) => ("effect", String::new()),
            SimEvent::Death(_) => ("death", String::new()),
            SimEvent::Damage(_) => ("damage", String::new()),
            SimEvent::Healed { .. } => ("healed", String::new()),
            SimEvent::Hud(_) => ("hud", String::new()),
            SimEvent::Round(_) => ("round", String::new()),
            SimEvent::Spawn { .. } => ("spawn", String::new()),
            SimEvent::Team { .. } => ("team", String::new()),
            SimEvent::Teleport { .. } => ("teleport", String::new()),
            SimEvent::Pickup { .. } => ("pickup", String::new()),
            other => panic!("unexpected event {other:?}"),
        };
        state.push((format!("event{k}.{kind}"), hash_string(&format!("{kind} {what}"))));
    }
    state
}

#[test]
fn every_tick_is_the_typescripts() {
    let debug: Vec<usize> =
        std::env::var("DEBUG").unwrap_or_default().split(',').filter_map(|s| s.parse().ok()).collect();
    for (run, sc) in list(&fixture("movers")["runs"]).iter().enumerate() {
        let make = || {
            let v = |n: &[f64], at: usize| Vec3::new(n[at], n[at + 1], n[at + 2]);
            let brushes = list(&sc["boxes"])
                .iter()
                .map(|b| {
                    let n = nums(b);
                    box_brush(v(&n, 0), v(&n, 3))
                })
                .collect();
            let models: Vec<_> = list(&sc["models"])
                .iter()
                .map(|b| {
                    let n = nums(b);
                    (v(&n, 0), v(&n, 3))
                })
                .collect();
            let entities = list(&sc["entities"])
                .iter()
                .map(|kv| BspEntity {
                    props: list(kv)
                        .iter()
                        .map(|p| (p[0].as_str().unwrap().into(), p[1].as_str().unwrap().into()))
                        .collect(),
                })
                .collect();
            World::new(
                Map::Brushes(Box::new(BrushWorld::new(brushes, &models))),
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
                let id = num(&p[0]) as i32;
                let by = num(&p[3]);
                let by = (by >= 0.0).then(|| w.entity(ids[by as usize]).unwrap().handle());
                w.with_rules(|w, rules| {
                    w.accept_input(rules, id, p[1].as_str().unwrap(), p[2].as_str().unwrap(), by, None)
                });
            }
            for c in list(&tick[1]) {
                let c = nums(c);
                w.queue_command(
                    ids[c[0] as usize],
                    UserCmd {
                        command_number: t as i32,
                        tick_count: t as i32,
                        view_angles: Vec3::new(0.0, c[1], 0.0),
                        forward_move: c[2],
                        side_move: 0.0,
                        up_move: 0.0,
                        buttons: c[3] as u32,
                        weapon_select: 0,
                        random_seed: t as i32,
                    },
                );
            }
            w.step();
            let state = state_of(&mut w, &ids);
            if debug == [run + 1, t] {
                println!("{}", serde_json::to_string(&state).unwrap());
            }
            let got = hash(&state.iter().map(|s| s.1).collect::<Vec<_>>());
            assert_eq!(f64::from(got), num(&hashes[t]), "run {} tick {t}", run + 1);
        }
    }
}
