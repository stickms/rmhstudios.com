//! Toss physics, projectiles and movers against the TypeScript's (`traces/physics.ts`), tick by tick.

mod support;

use serde_json::Value;
use source_sim::Vec3;
use source_sim::constants::FL_ONGROUND;
use source_sim::game::physics::{BaseProjectile, push_move};
use source_sim::game::rules::RulesOptions;
use source_sim::game::testworld::{BoxWorld, Brush, BrushPlane};
use source_sim::game::world::{Map, World, WorldOptions};
use support::*;

fn v3(a: &[f64]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

fn brush(b: &Value) -> Brush {
    Brush {
        planes: list(&b["planes"])
            .iter()
            .map(|p| {
                let p = nums(p);
                BrushPlane { normal: v3(&p), dist: p[3] }
            })
            .collect(),
        mins: v3(&nums(&b["mins"])),
        maxs: v3(&nums(&b["maxs"])),
        contents: num(&b["contents"]) as u32,
        surface_name: "concrete".into(),
        entity: 0,
    }
}

fn apply(w: &mut World, op: &[f64], hashes: &mut std::slice::Iter<'_, Value>) {
    if op[0] == 0.0 {
        let projectile = op[1] != 0.0;
        let class = projectile.then(|| {
            let mut p = BaseProjectile::default();
            p.state.lifetime = op[14];
            Box::new(p)
        });
        let id = match class {
            Some(c) => w.add_class("proj", c),
            None => w.add("info_target"),
        };
        let e = w.entity_mut(id).unwrap();
        if !projectile {
            e.solid = 2;
            e.move_collide = op[11] as i32;
        }
        e.origin = v3(&op[2..5]);
        e.velocity = v3(&op[5..8]);
        let s = op[8];
        e.mins = Vec3::new(-s, -s, -s);
        e.maxs = Vec3::new(s, s, s);
        e.team = op[9] as i32;
        e.gravity = op[10];
        e.elasticity = op[12];
        e.move_type = op[13] as i32;
        w.with_rules(|w, rules| w.dispatch_spawn(rules, id));
        return;
    }
    let id = op[1] as i32;
    if w.entity(id).is_none() {
        return;
    }
    match op[0] as i32 {
        1 => {
            let e = w.entity_mut(id).unwrap();
            e.velocity = v3(&op[2..5]);
            e.flags &= !FL_ONGROUND;
        }
        2 => w.entity_mut(id).unwrap().base_velocity.x = op[2],
        3 => w.remove(id),
        _ => {
            let e = w.entity(id).unwrap();
            let (to, angles) = (e.origin + v3(&op[2..5]), e.angles);
            let moved = push_move(w, id, to, angles, op[5] != 0.0).is_ok();
            assert_eq!(f64::from(hash(&[f64::from(u8::from(moved))])), num(hashes.next().unwrap()), "push");
        }
    }
}

#[test]
fn every_tick_is_the_typescripts() {
    let data = fixture("physics");
    for sc in list(&data["runs"]) {
        let world = BoxWorld::new(list(&sc["brushes"]).iter().map(brush).collect());
        let mut w = World::new(
            Map::Still(Box::new(world)),
            Vec::new(),
            WorldOptions { seed: num(&sc["seed"]) as i32, ..WorldOptions::default() },
            RulesOptions::default(),
            &[],
        );
        let mut ops = list(&sc["ops"]).iter().map(nums).peekable();
        let mut hashes = list(&sc["hashes"]).iter();
        for t in 0..600 {
            while let Some(op) = ops.next_if(|op| op[0] as usize == t) {
                apply(&mut w, &op[1..], &mut hashes);
            }
            w.step();
            w.drain_events();
            let mut out = Vec::new();
            for id in w.ids().into_iter().filter(|&id| id != 0) {
                let e = w.entity(id).unwrap();
                out.extend([f64::from(id), f64::from(e.serial), e.origin.x, e.origin.y, e.origin.z]);
                out.extend([e.velocity.x, e.velocity.y, e.velocity.z, f64::from(e.flags), f64::from(e.ground_entity)]);
            }
            assert_eq!(f64::from(hash(&out)), num(hashes.next().unwrap()), "seed {} tick {t}: {out:?}", sc["seed"]);
        }
    }
}
