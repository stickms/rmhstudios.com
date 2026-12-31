//! Effects, props, sounds and what else only the renderer heeds, against the TypeScript's `GameWorld`
//! (`traces/effects.ts`): every record and event, tick by tick. `DEBUG=seed,tick` prints a tick.

mod support;

use source_formats::keyvalues::BspEntity;
use source_sim::Vec3;
use source_sim::game::entity::EntityCore;
use source_sim::game::io::{QueuedEvent, Target};
use source_sim::game::player;
use source_sim::game::rules::RulesOptions;
use source_sim::game::testworld::{BoxWorld, box_brush};
use source_sim::game::world::{Map, World, WorldOptions};
use source_sim::net::event_codec::{Value, WireEvent};
use source_sim::net::snapshot::{CapturedFrame, NetValue};
use std::collections::BTreeMap;
use support::*;

fn h(n: &[f64]) -> f64 {
    f64::from(hash(n))
}

fn value_hash(v: &Value) -> f64 {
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
    h(&n)
}

#[test]
fn every_tick_is_the_typescripts() {
    let debug: Vec<usize> =
        std::env::var("DEBUG").unwrap_or_default().split(',').filter_map(|s| s.parse().ok()).collect();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for (run, sc) in list(&fixture("effects")["runs"]).iter().enumerate() {
        let make = || {
            let entities = list(&sc["entities"])
                .iter()
                .map(|e| BspEntity {
                    props: list(e)
                        .iter()
                        .map(|p| (p[0].as_str().unwrap().into(), p[1].as_str().unwrap().into()))
                        .collect(),
                })
                .collect();
            let floor = box_brush(Vec3::new(-512.0, -512.0, -64.0), Vec3::new(512.0, 512.0, 0.0));
            World::new(
                Map::Still(Box::new(BoxWorld::new(vec![floor]))),
                entities,
                WorldOptions { seed: num(&sc["seed"]) as i32, ..WorldOptions::default() },
                RulesOptions { preround_time: 1.0, instant_respawn: true, ..RulesOptions::default() },
                &[],
            )
        };
        let mut w = make();
        let id = w.add_player("p", false).unwrap();
        w.with_rules(|w, rules| {
            player::request_team(w, rules, id, 2);
            player::request_class(w, rules, id, 3);
        });
        let mut pokes = list(&sc["pokes"]).iter().peekable();
        let mut frame = CapturedFrame::default();
        for (t, want) in list(&sc["hashes"]).iter().enumerate() {
            // Now and then the match goes on in another world, restored from a checkpoint.
            if t % 97 == 50 {
                let bytes = w.checkpoint().expect("a checkpoint");
                w = make();
                w.restore(&bytes).expect("restored");
            }
            while let Some(p) = pokes.next_if(|p| num(&p[0]) as usize == t) {
                let text = |i: usize| p[i].as_str().unwrap().to_owned();
                let by = w.entity(id).filter(|_| num(&p[4]) != 0.0).map(EntityCore::handle);
                w.queue.insert(QueuedEvent {
                    fire_time: w.curtime,
                    target: Target::Name(text(1)),
                    input: text(2),
                    value: text(3),
                    activator: by,
                    caller: None,
                });
            }
            w.step();
            let mut state = Vec::new();
            for (k, e) in w.drain_events().iter().enumerate() {
                let e = WireEvent::from(e);
                let mut fields = e.fields;
                fields.push(("type".into(), Value::Str(e.kind.clone())));
                let what = fields.iter().find(|f| f.0 == "kind" && e.kind == "effect").map(|f| format!("{:?}", f.1));
                *seen.entry(format!("{}{}", e.kind, what.unwrap_or_default())).or_default() += 1;
                state.push((format!("event{k}.{}", e.kind), object_hash(fields)));
            }
            frame = w.capture(t as f64, None, &frame);
            for c in &frame.list {
                if matches!(c.schema.id, 5 | 6) {
                    continue;
                }
                *seen.entry(c.schema.kind.to_string()).or_default() += 1;
                let always = f64::from(u8::from(c.always));
                let mut n = vec![c.key as f64, c.serial, f64::from(c.schema.id), always];
                n.extend(c.pub_values.iter().map(|v| match v {
                    NetValue::Num(n) => *n,
                    NetValue::Str(s) => hash_string(s),
                    NetValue::Bool(b) => f64::from(u8::from(*b)),
                }));
                state.push((format!("{}.{}", c.key, c.schema.kind), h(&n)));
            }
            if debug == [run + 1, t] {
                println!("{}", serde_json::to_string(&state).unwrap());
            }
            assert_eq!(h(&state.iter().map(|s| s.1).collect::<Vec<_>>()), num(want), "run {} tick {t}", run + 1);
        }
    }
    println!("{seen:?}");
    for kind in ["sound", "ambient", "prop", "fx", "observer_point", "fog_controller"] {
        assert!(seen.contains_key(kind), "no {kind}: {seen:?}");
    }
    for kind in ["shake", "fade", "spark"] {
        assert!(seen.keys().any(|k| k.contains(kind)), "no {kind}: {seen:?}");
    }
}
