//! The entity world, its I/O queue and the logic entities against the TypeScript's `GameWorld`
//! (`traces/world.ts`), tick by tick.

mod support;

use serde_json::Value as Json;
use source_formats::keyvalues::BspEntity;
use source_sim::Vec3;
use source_sim::collision::CollisionWorld;
use source_sim::constants::MASK_SOLID;
use source_sim::game::entities::*;
use source_sim::game::rules::RulesOptions;
use source_sim::game::testworld::{BoxWorld, box_brush};
use source_sim::game::text::format_float;
use source_sim::game::world::{Map, World, WorldOptions};
use source_sim::net::event_codec::{Value, WireEvent};
use source_sim::types::TraceResult;
use support::*;

#[test]
fn floats_print_as_the_typescripts() {
    for case in list(&fixture("world")["floats"]) {
        assert_eq!(format_float(num(&case[0])), case[1].as_str().unwrap(), "{}", case[0]);
    }
}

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

/// Keys sorted: the two write an event's keys in their own orders.
fn object_hash(mut o: Vec<(String, Value)>) -> f64 {
    o.sort_by(|a, b| a.0.cmp(&b.0));
    let mut n = vec![6.0];
    for (k, v) in &o {
        n.extend([hash_string(k), value_hash(v)]);
    }
    f64::from(hash(&n))
}

fn class_numbers(w: &World, id: i32, out: &mut Vec<f64>) {
    let b = |x: bool| f64::from(u8::from(x));
    if let Some(c) = w.class::<MathCounter>(id) {
        out.extend([c.value, c.min, c.max, b(c.disabled)]);
    }
    if let Some(c) = w.class::<LogicRelay>(id) {
        out.extend([b(c.disabled), b(c.wait_for_refire)]);
    }
    if let Some(c) = w.class::<LogicBranch>(id) {
        out.push(b(c.value));
    }
    if let Some(c) = w.class::<LogicCompare>(id) {
        out.extend([c.in_value, c.compare_value]);
    }
    if let Some(c) = w.class::<LogicMultiCompare>(id) {
        out.push(c.compare_value);
    }
    if let Some(c) = w.class::<MathRemap>(id) {
        out.push(b(c.enabled));
    }
    if let Some(c) = w.class::<LogicTimer>(id) {
        out.extend([b(c.disabled), c.refire_time, b(c.up_down_state)]);
    }
    if let Some(c) = w.class::<GameText>(id) {
        out.push(hash_string(&c.message));
    }
}

#[test]
fn every_tick_is_the_typescripts() {
    let data = fixture("world");
    for sc in list(&data["runs"]) {
        let make = || {
            let entities: Vec<BspEntity> = list(&sc["entities"])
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
                RulesOptions { loop_forever: sc["loopForever"].as_bool().unwrap(), ..RulesOptions::default() },
                &[],
            )
        };
        let mut w = make();
        let mut pokes = list(&sc["pokes"]).iter().peekable();
        let mut hashes = list(&sc["hashes"]).iter();
        for t in 0..700 {
            // Now and then the match goes on in another world, restored from a checkpoint.
            if t % 97 == 50 {
                let bytes = w.checkpoint().expect("a checkpoint");
                w = make();
                w.restore(&bytes).expect("restored");
            }
            while let Some(p) = pokes.next_if(|p| num(&p[0]) as usize == t) {
                let n = |i: usize| num(&p[i]);
                let text = |i: usize| p[i].as_str().unwrap();
                match n(1) as i32 {
                    0 => w.add_event(text(2), text(3), text(4), n(5), None),
                    1 => {
                        let e = w.entity_mut(n(2) as i32).expect("the poked entity lives");
                        e.origin = Vec3::new(n(3), n(4), n(5));
                        e.angles.y = n(6);
                        e.angles.x = n(7);
                    }
                    2 => {
                        let e = w.entity_mut(n(2) as i32).expect("the poked entity lives");
                        let s = n(3);
                        e.solid = 2;
                        e.mins = Vec3::new(-s, -s, 0.0);
                        e.maxs = Vec3::new(s, s, 2.0 * s);
                    }
                    _ => {
                        let h = n(8);
                        let mut tr = TraceResult::default();
                        w.trace_hull(
                            Vec3::new(n(2), n(3), n(4)),
                            Vec3::new(n(5), n(6), n(7)),
                            Vec3::new(-h, -h, 0.0),
                            Vec3::new(h, h, h),
                            MASK_SOLID,
                            None,
                            &mut tr,
                        );
                        let got = hash(&[
                            tr.fraction,
                            tr.end_pos.x,
                            tr.end_pos.y,
                            tr.end_pos.z,
                            tr.plane.normal.x,
                            tr.plane.normal.y,
                            tr.plane.normal.z,
                            f64::from(u8::from(tr.start_solid)),
                            f64::from(u8::from(tr.all_solid)),
                            f64::from(tr.entity),
                        ]);
                        assert_eq!(f64::from(got), num(hashes.next().unwrap()), "seed {} trace at {t}", sc["seed"]);
                    }
                }
            }
            w.step();
            let mut out = Vec::new();
            let mut log = Vec::new();
            for e in w.drain_events() {
                let wire = WireEvent::from(&e);
                let mut fields = wire.fields.clone();
                fields.push(("type".into(), Value::Str(wire.kind.clone())));
                // A sound or a channel of 0 the TypeScript leaves out is not at issue here: no sounds.
                out.push(object_hash(fields));
                log.push(wire);
            }
            for id in w.ids() {
                let e = w.entity(id).unwrap();
                out.extend([
                    f64::from(id),
                    f64::from(e.serial),
                    hash_string(&e.classname),
                    hash_string(e.targetname()),
                ]);
                out.extend([e.origin.x, e.origin.y, e.origin.z, e.angles.x, e.angles.y, e.angles.z]);
                out.extend([f64::from(e.effects), f64::from(e.team), e.render_alpha, f64::from(e.render_color)]);
                out.extend([e.skin, e.health, e.next_think, f64::from(e.parent)]);
                class_numbers(&w, id, &mut out);
            }
            let rules = w.rules().unwrap();
            out.extend([w.queue.len() as f64, f64::from(rules.state), f64::from(u8::from(rules.game_over))]);
            let want: &Json = hashes.next().unwrap();
            assert_eq!(f64::from(hash(&out)), num(want), "seed {} tick {t}: {log:?}", sc["seed"]);
        }
    }
}
