//! KOTH, arena, five-point and attack/defend rounds against the TypeScript's `GameWorld` (`traces/modes.ts`),
//! tick by tick.

mod support;

use serde_json::Value as Json;
use source_formats::keyvalues::BspEntity;
use source_sim::Vec3;
use source_sim::events::SimEvent;
use source_sim::game::entities::MathCounter;
use source_sim::game::player;
use source_sim::game::rules::RulesOptions;
use source_sim::game::spawn::TeamSpawn;
use source_sim::game::testworld::{BrushWorld, box_brush};
use source_sim::game::world::{Map, World, WorldOptions};
use source_sim::net::schema;
use source_sim::net::snapshot::NetValue;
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
            ("health", e.health),
            ("life", f64::from(p.life_state)),
            ("area", f64::from(p.cap_area)),
            ("captures", p.stats.captures),
            ("defenses", p.stats.defenses),
            ("respawnAt", p.respawn_at),
        ] {
            state.push((format!("p{id}.{n}"), v));
        }
    }
    for id in w.ids() {
        if id <= 32 {
            continue;
        }
        let e = w.entity(id).unwrap();
        let class = e.classname.as_str();
        const WRITTEN: [&str; 8] = [
            "team_control_point",
            "team_round_timer",
            "tf_objective_resource",
            "item_teamflag",
            "team_train_watcher",
            "func_tracktrain",
            "trigger_capture_area",
            "mapobj_cart_dispenser",
        ];
        if !WRITTEN.contains(&class) {
            if let Some(c) = w.class::<MathCounter>(id) {
                state.push((format!("count{id}"), c.value));
            }
            if let Some(c) = w.class::<TeamSpawn>(id) {
                state.push((format!("spawn{id}"), f64::from(u8::from(c.disabled)) * 8.0 + f64::from(e.team)));
            }
            continue;
        }
        let rules = w.rules();
        let values = w
            .with_volume(id, |c| {
                let Some(schema) = c.net_schema(e).and_then(schema::by_id) else { return Vec::new() };
                schema.fields.iter().map(|f| (f.name, c.net_field_in(w, rules, e, f.name))).collect::<Vec<_>>()
            })
            .unwrap();
        for (name, v) in values {
            let v = match v {
                NetValue::Num(n) => n,
                NetValue::Bool(b) => f64::from(u8::from(b)),
                NetValue::Str(s) => hash_string(&s),
                #[allow(unreachable_patterns)]
                _ => panic!("{name}"),
            };
            state.push((format!("e{id}.{name}"), v));
        }
    }
    let r = w.rules().unwrap();
    for (n, v) in [
        ("state", f64::from(r.state)),
        ("winner", f64::from(r.winning_team)),
        ("red", r.team_scores[2]),
        ("blue", r.team_scores[3]),
        ("setup", f64::from(u8::from(r.in_setup))),
        ("overtime", f64::from(u8::from(r.in_overtime))),
        ("remaining", r.rounds_remaining),
        ("played", r.rounds_played),
        ("waveRed", r.team_respawn_wave_times[2]),
        ("waveBlue", r.team_respawn_wave_times[3]),
    ] {
        state.push((format!("rules.{n}"), v));
    }
    for (k, e) in w.drain_events().into_iter().enumerate() {
        let (kind, what) = match &e {
            SimEvent::Sound(s) => {
                ("sound", format!(" {} {} {} {}", s.name, s.entity, s.recipients.team.unwrap_or(0), u8::from(s.stop)))
            }
            SimEvent::Capture(c) => {
                let cappers: Vec<String> = c.cappers.iter().map(ToString::to_string).collect();
                let what = format!(" {} {} {} {} {}", c.kind, c.point, c.point_name, c.team, cappers.join(","));
                ("capture", what)
            }
            SimEvent::Round(r) => {
                let show = |v: Option<i32>| v.map_or_else(String::new, |v| v.to_string());
                let time = r.time.map_or_else(String::new, |v| format!("{v}"));
                ("round", format!(" {} {} {} {} {time}", r.kind, r.state, show(r.team), show(r.reason)))
            }
            SimEvent::Effect(_) => ("effect", String::new()),
            SimEvent::Death(_) => ("death", String::new()),
            SimEvent::Damage(_) => ("damage", String::new()),
            SimEvent::Healed { .. } => ("healed", String::new()),
            SimEvent::Hud(_) => ("hud", String::new()),
            SimEvent::Flag(_) => ("flag", String::new()),
            SimEvent::Spawn { .. } => ("spawn", String::new()),
            SimEvent::Team { .. } => ("team", String::new()),
            SimEvent::Teleport { .. } => ("teleport", String::new()),
            SimEvent::Pickup { .. } => ("pickup", String::new()),
            other => panic!("unexpected event {other:?}"),
        };
        state.push((format!("event{k}.{kind}"), hash_string(&format!("{kind}{what}"))));
    }
    state
}

#[test]
fn every_tick_is_the_typescripts() {
    let debug: Vec<usize> =
        std::env::var("DEBUG").unwrap_or_default().split(',').filter_map(|s| s.parse().ok()).collect();
    for (run, sc) in list(&fixture("modes")["runs"]).iter().enumerate() {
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
                    bonus_round_time: 3.0,
                    waiting_for_players_time: 1.0,
                    ..RulesOptions::default()
                },
                &[],
            )
        };
        let mut w = make();
        w.set_game_mode_for_map(None);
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
            for c in list(tick) {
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
