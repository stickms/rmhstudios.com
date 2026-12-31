//! `physics` against the TypeScript's runs on Rapier's npm package (`traces/physics.ts`): every body's place,
//! turn, speed and sleep, the impacts and the game's traces, tick by tick, to the bit.

mod support;

use serde_json::Value;
use source_formats::displacement::DisplacementSurface;
use source_formats::math::{Vec3, js, vec3};
use source_sim::types::TraceResult;
use source_sp::math::Quat;
use source_sp::physics::surface_props::SurfacePropsTable;
use source_sp::physics::{
    ALL_GROUPS, BodyId, BodyInit, BodyKind, PhysicsWorld, PhysicsWorldOptions, Regrouped, phys_group,
};
use source_sp::world::convex_trace::Sweep;
use support::*;

fn act(w: &mut PhysicsWorld, b: BodyId, i: usize, kind: usize, a: Vec3) {
    match kind {
        0 => w.apply_impulse(b, a * 6000.0),
        1 => w.apply_impulse_at(b, a * 5000.0, vec3(a.x * 200.0, a.y * 200.0, 60.0)),
        2 => w.apply_angular_impulse(b, a * 900_000.0),
        3 => w.set_velocity(b, a * 400.0, true),
        4 => w.set_angular_velocity(b, a * 360.0, true),
        5 => w.set_motion_enabled(b, a.x > -0.4),
        6 => w.set_gravity_enabled(b, a.x > -0.4),
        7 => {
            let at = vec3(a.x * 250.0, a.y * 250.0, 200.0 + a.z * 100.0);
            if a.z > 0.0 { w.set_pose_angles(b, at, a * 90.0) } else { w.set_pose(b, at, None) }
        }
        _ if i > 4 && a.x > 0.7 => w.remove_body(b),
        _ => {
            let filter = match a.x {
                x if x > -0.6 => ALL_GROUPS,
                x if x > -0.8 => ALL_GROUPS & !phys_group::PORTAL_WALL_1,
                _ => phys_group::WORLD,
            };
            w.set_groups(b, w[b].membership, filter);
        }
    }
}

fn state(w: &PhysicsWorld) -> Vec<f64> {
    let mut out = Vec::new();
    for &b in w.live() {
        let (o, q, l, a) = (w.origin(b), w.quat(b), w.velocity(b), w.angular_velocity(b));
        out.extend([o.x, o.y, o.z, q.x, q.y, q.z, q.w, l.x, l.y, l.z, a.x, a.y, a.z, f64::from(w.is_sleeping(b))]);
    }
    out
}

/// The ticks that were equal, and how far a body was from the recording where one was not.
fn replay(run: &Value, surfaces: &SurfacePropsTable, detail: &[Value]) -> (usize, f64) {
    let bsp = build_bsp(&run["map"]);
    let options =
        PhysicsWorldOptions { gravity: 600.0, substeps: num(&run["substeps"]) as usize, tick_interval: 0.015 };
    let mut w = PhysicsWorld::new(&options);
    let brushes: Vec<usize> = bsp.leaf_brushes.iter().map(|&b| usize::from(b)).collect();
    let count = w.add_world_brushes(&bsp, &brushes, 0x4009, surfaces, |m| m[2..].to_owned());
    assert_eq!(count as f64, num(&run["count"]));
    let ground = &run["terrain"];
    if !list(&ground["positions"]).is_empty() {
        let d = DisplacementSurface {
            positions: nums(&ground["positions"]).iter().map(|&v| v as f32).collect(),
            indices: nums(&ground["indices"]).iter().map(|&i| i as u16).collect(),
            tex_info: 1,
            mins: [-384.0, -384.0, 0.0],
            maxs: [0.0, 0.0, 40.0],
            ..DisplacementSurface::default()
        };
        assert_eq!(w.add_displacements(&[None, Some(d)], surfaces, |_| "ice".into()), 1);
    }
    let statue = &run["statue"];
    let hull = vec![nums(&statue["hull"])];
    w.add_static_hulls(&hull, vec_of(&statue["origin"]), vec_of(&statue["angles"]), &surfaces.get("metal"));
    let slab = &run["slab"];
    let turned = Quat { x: 0.5, y: 0.5, z: 0.5, w: 0.5 };
    let (centre, half) = (vec_of(&slab["centre"]), vec_of(&slab["half"]));
    let slab = w.add_static_oriented_box(centre, half, Some(turned), phys_group::PORTAL_FRAME_0, phys_group::PROP);
    let mut slab = Some(slab);
    let mut moved = Regrouped::default();
    let mut bodies = Vec::new();
    for i in list(&run["inits"]) {
        let kind = if i["kind"] == "dynamic" { BodyKind::Dynamic } else { BodyKind::Kinematic };
        let hulls = list(&i["hulls"]).iter().map(|h| nums(h).iter().map(|&v| v as f32).collect()).collect();
        let init = BodyInit {
            mass: Some(num(&i["mass"])),
            damping: num(&i["damping"]),
            rot_damping: num(&i["rotDamping"]),
            inertia: num(&i["inertia"]),
            surface: text(&i["surface"]).into(),
            start_asleep: i["startAsleep"] == true,
            no_trace: i["noTrace"] == true,
            ..BodyInit::new(num(&i["entity"]) as i32, kind, hulls, vec_of(&i["origin"]), vec_of(&i["angles"]))
        };
        bodies.push(w.create_body(init, surfaces).expect("a body"));
    }
    w.add_ball_joint(bodies[0], Some(bodies[1]), vec3(0.0, 0.0, 200.0));
    w.add_hinge_joint(bodies[2], None, vec3(100.0, 50.0, 200.0), vec3(0.0, 0.6, 0.8));
    let (pa, pb) = (w.origin(bodies[3]), w.origin(bodies[4]));
    w.add_length_joint(bodies[3], Some(bodies[4]), pa, pb, num(&run["rope"]));

    let mut look = Rng(num(&run["seed"]) as u32);
    let hashes = nums(&run["hashes"]);
    let mut equal = 0;
    let mut apart = 0.0f64;
    for (t, did) in list(&run["ops"]).iter().enumerate() {
        match t % 97 {
            60 => moved = w.regroup_static(|lo, hi| lo.z < 1.0 && hi.x > 0.0, phys_group::PORTAL_WALL_1),
            80 => w.restore_static(std::mem::take(&mut moved)),
            _ => {}
        }
        if t == 150
            && let Some(s) = slab.take()
        {
            w.remove_static_box(s);
        }
        if let [i, kind, a] = list(did) {
            let i = num(i) as usize;
            if !w[bodies[i]].removed {
                act(&mut w, bodies[i], i, num(kind) as usize, vec_of(a));
            }
        }
        for i in 0..2 {
            let b = bodies[12 + i];
            if w[b].removed {
                continue;
            }
            let p = w.origin(b);
            let (t, i) = (t as f64, i as f64);
            let at = vec3(p.x + js::sin(t / 40.0 + i) * 2.5, p.y, p.z + js::cos(t / 30.0) * 1.5);
            w.set_kinematic_target(b, at, vec3(0.0, t * (i + 1.0), 0.0));
        }
        w.step();
        let mut out = state(&w);
        for i in w.drain_impacts() {
            out.extend([f64::from(i.entity), i.speed, hash_string(&i.sound), i.pos.x, i.pos.y, i.pos.z]);
        }
        for k in 0..4 {
            let h = if k & 1 == 1 { Vec3::ZERO } else { vec3(16.0, 16.0, 36.0) };
            let mut at = || vec3(look.range(-300.0, 300.0), look.range(-300.0, 300.0), look.range(10.0, 300.0));
            let (start, end) = (at(), at());
            let mut tr = TraceResult::default();
            w.trace_bodies(&Sweep { start, end, mins: -h, maxs: h }, |id| id == 11, &mut tr);
            let (e, n) = (tr.end_pos, tr.plane.normal);
            out.extend([tr.fraction, e.x, e.y, e.z, n.x, n.y, n.z, tr.plane.dist, f64::from(tr.entity)]);
            out.extend([f64::from(tr.start_solid), f64::from(tr.all_solid)]);
        }
        if let Some(there) = detail.get(t) {
            let there = nums(there);
            if let Some(i) = (0..out.len().max(there.len())).find(|&i| out.get(i) != there.get(i)) {
                println!("tick {t}: number {i} of {} is {:?}, not {:?}", out.len(), out.get(i), there.get(i));
            }
        }
        equal += usize::from(f64::from(hash(&out)) == hashes[t]);
        if t % 100 == 99 {
            let there = nums(&run["places"][t / 100]);
            let here = bodies.iter().filter(|&&b| !w[b].removed).map(|&b| w.origin(b));
            for (h, p) in here.zip(there.as_chunks::<3>().0) {
                apart = apart.max(h.distance(vec3(p[0], p[1], p[2])));
            }
        }
    }
    (equal, apart)
}

#[test]
fn bodies_move_as_the_npm_package_moves_them() {
    let fixture = fixture("physics");
    let mut surfaces = SurfacePropsTable::default();
    surfaces.add_file(text(&fixture["surfaces"]));
    let (mut equal, mut total, mut worst) = (0, 0, 0.0f64);
    for (i, run) in list(&fixture["runs"]).iter().enumerate() {
        let (e, apart) = replay(run, &surfaces, fixture["detail"][i].as_array().map_or(&[][..], Vec::as_slice));
        let n = list(&run["hashes"]).len();
        println!("run {i}: {e} of {n} ticks equal, {apart} units apart");
        equal += e;
        total += n;
        worst = worst.max(apart);
    }
    println!("{equal} of {total} ticks equal to the bit; at most {worst} units apart");
    assert_eq!(equal, total);
}
