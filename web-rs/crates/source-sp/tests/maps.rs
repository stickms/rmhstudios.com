//! The maps of the Half-Life 2 demo (`HL2_ROOT`) and Portal: First Slice (`PORTAL_ROOT`), ported from
//! `lib/sp-game/__tests__`. Without an install a test passes without looking. Run them optimised.

mod support;

use source_formats::keyvalues::BspEntity;
use source_formats::math::{Vec3, vec3};
use source_sim::constants::{IN_ATTACK, MASK_PLAYERSOLID};
use source_sim::types::TraceResult;
use source_sp::constants::SpGame;
use source_sp::entities::base::{Ent, Kind, is_known_class};
use source_sp::math::js_number_to_string;
use source_sp::player::Portalgun;
use source_sp::portal::entities::PropPortal;
use source_sp::world::SpWorld;
use source_sp::world::convex_trace::Sweep;
use source_sp::world::events::{EffectKind, SpEvent};
use support::driver::{Driver, load_world};

/// Loads, stands at the start, runs 60 s with no input; nothing goes astray and every class is known.
fn smoke(game: SpGame, map: &str) -> Option<Driver> {
    let mut d = Driver::new(load_world(game, map, None)?);
    let unknown: Vec<_> = d.w.bsp.entities.iter().map(|e| e.classname().to_lowercase()).collect();
    let unknown: Vec<_> = unknown.into_iter().filter(|c| c != "worldspawn" && !is_known_class(c)).collect();
    assert!(unknown.is_empty(), "{unknown:?}");
    let starts = d.w.all_by_classname("info_player_start");
    let start = starts.iter().find(|&&s| d.w[s].spawnflags & 1 != 0).or(starts.first());
    if let Some(&s) = start {
        let (o, p) = (d.w[s].origin, d.origin());
        assert!((o.x - p.x).hypot(o.y - p.y) < 1.0);
    }
    d.idle(60.0);
    assert!((d.w.curtime - 60.0).abs() < 0.05);
    for e in d.w.entities() {
        let (o, a) = (d.w[e].origin, d.w[e].angles);
        assert!((o.x + o.y + o.z + a.x + a.y + a.z).is_finite(), "{}", d.w[e].classname);
    }
    for &b in d.w.physics.live() {
        let o = d.w.physics.origin(b);
        assert!((o.x + o.y + o.z).is_finite());
    }
    assert!(d.w.snapshot().entities.len() > 10);
    Some(d)
}

#[test]
fn d1_trainstation_01_plays_its_intro() {
    let Some(d) = smoke(SpGame::Hl2, "d1_trainstation_01") else { return };
    assert!(d.fired("viewcontrol_left_eye.enable"));
    assert!(d.fired("scene2_lcs_intro.start"));
    assert!(d.events.iter().any(|e| matches!(e, SpEvent::Sound(_))));
}

#[test]
fn d1_trainstation_02_runs() {
    let Some(d) = smoke(SpGame::Hl2, "d1_trainstation_02") else { return };
    assert_eq!(d.w[d.w.player].health, 100.0);
}

#[test]
fn portal_maps_run() {
    for n in 0..=6 {
        let Some(d) = smoke(SpGame::Portal, &format!("testchmb_a_0{n}")) else { return };
        assert!(!d.w.p().dead, "testchmb_a_0{n}");
    }
}

fn center(w: &SpWorld, e: Ent) -> Vec3 {
    w[e].world_space_center()
}

fn teleport(d: &mut Driver, to: Vec3, v: Vec3) {
    let p = d.w.player;
    d.w.teleport_entity(p, to, None, Some(v));
}

/// The train in, the platform, the turnstile, the queue, the doors' inputs, out through the level change. What a
/// script holds shut is passed by teleport.
#[test]
fn the_train_station_can_be_walked() {
    let Some(w) = load_world(SpGame::Hl2, "d1_trainstation_01", None) else { return };
    let mut d = Driver::new(w);
    assert!(d.idle_until(130.0, |d| d.fired("relay_train_reached_station.trigger")));
    let train = d.named("intro_train_2");
    assert!((d.w[train].origin.x + 4680.0).abs() < 800.0);
    assert!(d.idle_until(5.0, |d| d.fired("train_door_2.open")));
    assert!(d.fired("lcs_trainride_stand_endline.start"));
    d.idle(1.0);
    assert!(d.go_to(vec3(-5360.0, -2048.0, -31.0), 0.0));
    assert!(d.go_to(vec3(-4560.0, -2048.0, -31.0), 0.0));
    assert!(d.fired("luggage_script_condition.enable"));

    assert!(d.go_to(vec3(-4100.0, -1520.0, -31.0), 0.0));
    let turnstile = d.named("turnstyle_1");
    let yaw = d.w[turnstile].angles.y;
    assert!(d.walk_to(vec3(-4100.0, -1380.0, -31.0), 16.0, 8.0));
    assert!((d.w[turnstile].angles.y - yaw).abs() > 10.0);
    assert!(d.go_to(vec3(-4330.0, -700.0, -31.0), 250.0));
    assert!((d.origin().x + 4330.0).hypot(d.origin().y + 700.0) < 260.0);
    assert!(d.fired("actbusy_customs_queue.movequeueup"));

    let door = d.named("barney_door_2");
    let yaw = d.w[door].angles.y;
    d.w.fire_input("barney_door_2", "Unlock", "", 0.0, None);
    d.w.fire_input("barney_door_2", "Open", "", 0.1, None);
    assert!(d.idle_until(5.0, |d| d.fired("barney_door_2.open") && (d.w[door].angles.y - yaw).abs() > 45.0));

    teleport(&mut d, vec3(-3150.0, 95.0, -60.0), Vec3::ZERO);
    d.idle(0.5);
    assert!(d.go_to(vec3(-3104.0, -110.0, -64.0), 0.0));
    let doors = d.w.all_by_classname("prop_door_rotating");
    let at = |e: &Ent| (d.w[*e].origin.x + 3127.0).hypot(d.w[*e].origin.y + 136.0) < 2.0;
    let exit = doors.into_iter().find(at).expect("the door out");
    let yaw = d.w[exit].angles.y;
    d.look(center(&d.w, exit));
    d.idle(0.1);
    d.use_it();
    assert!(d.idle_until(3.0, |d| (d.w[exit].angles.y - yaw).abs() > 45.0));
    d.cmd.view_angles.y = -90.0;
    d.cmd.forward_move = 450.0;
    assert!(d.run(3.0, |d| d.w.pending_change_level.is_some()));
    let (map, landmark, _) = d.change_level().unwrap();
    assert_eq!((map, landmark), ("d1_trainstation_02", "trainstation_01_to_02"));
}

/// "Pick up that can": carried, thrown, and let go over the bin.
#[test]
fn the_can_goes_into_the_bin() {
    let Some(w) = load_world(SpGame::Hl2, "d1_trainstation_02", None) else { return };
    let mut d = Driver::new(w);
    d.idle(1.0);
    let can = d.named("cupcop_can");
    let at = d.w[can].origin;
    teleport(&mut d, at + vec3(40.0, 0.0, -40.0), Vec3::ZERO);
    d.idle(1.0);
    d.look(d.w[can].origin);
    d.idle(0.1);
    d.use_it();
    assert_eq!(d.w.p().held, Some(can));
    assert!(d.fired("cupcop_can_pickup.trigger"));
    d.idle(0.5);
    let before = d.w[can].origin;
    d.press(IN_ATTACK);
    assert_eq!(d.w.p().held, None);
    let body = d.w.body_of(can.id).unwrap();
    assert!(d.w.physics.velocity(body).length() > 300.0);
    d.idle(2.0);
    let at = d.w[can].origin;
    assert!((at.x - before.x).hypot(at.y - before.y) > 40.0);

    teleport(&mut d, at + vec3(40.0, 0.0, 4.0), Vec3::ZERO);
    d.idle(1.0);
    d.look(d.w[can].origin);
    d.idle(0.1);
    d.use_it();
    assert_eq!(d.w.p().held, Some(can));
    let bin = d.named("trashcan_trigger");
    let c = d.w[bin].origin;
    assert!(d.w.point_in_entity(bin, c));
    teleport(&mut d, c + vec3(40.0, 0.0, -30.0), Vec3::ZERO);
    d.cmd.view_angles.y = 180.0;
    let dz = d.origin().z + 64.0 - (c.z + 10.0);
    let reach = d.w.p().hold_distance();
    let h = (reach * reach - dz * dz).max(1.0).sqrt();
    let z = d.origin().z;
    teleport(&mut d, vec3(c.x + h, c.y, z), Vec3::ZERO);
    d.look(c + vec3(0.0, 0.0, 10.0));
    d.idle(1.0);
    d.use_it();
    assert!(d.idle_until(4.0, |d| d.fired("lcs_cupcop_pass.start")));
}

/// testchmb_a_00: the scripted portals, the cube on the button, the lift.
#[test]
fn the_first_chamber_can_be_solved() {
    let Some(w) = load_world(SpGame::Portal, "testchmb_a_00", None) else { return };
    let mut d = Driver::new(w);
    assert!(d.idle_until(80.0, |d| d.fired("portal_red_0.setactivatedstate")));
    d.idle(0.5);
    let red = d.w[d.named("portal_red_0")].origin;
    d.walk_to(vec3(red.x, red.y + 40.0, 0.0), 6.0, 20.0);
    d.walk_to(vec3(red.x, red.y - 100.0, 0.0), 8.0, 2.0);
    let t = d.w.portals.last_teleport.expect("through");
    assert_eq!(t.entity, d.w.player.id);
    assert!((t.speed_out - t.speed_in).abs() < 1e-9 * t.speed_in.max(1.0));
    d.walk_to(vec3(-760.0, -330.0, 0.0), 8.0, 3.0);

    assert!(d.go_to(vec3(-544.0, -788.0, 128.0), 0.0));
    d.idle(7.0);
    let cube = d.w.all_by_name("box", None, None, None).into_iter().find(|&b| d.w[b].origin.z < 200.0);
    let cube = cube.expect("the cube");
    let at = d.w[cube].origin;
    assert!(d.go_to(vec3(at.x + 60.0, at.y, 128.0), 0.0));
    d.look(center(&d.w, cube));
    d.idle(0.2);
    d.use_it();
    assert_eq!(d.w.p().held, Some(cube));
    d.idle(0.5);

    let button = center(&d.w, d.named("floor_button_trigger_box_a00"));
    let target = button + vec3(0.0, 0.0, 24.0);
    let dz = d.origin().z + 64.0 - target.z;
    let reach = d.w.p().hold_distance();
    let stand = vec3(target.x + (reach * reach - dz * dz).max(1.0).sqrt(), target.y, 128.0);
    assert!(d.go_to(stand, 0.0));
    d.walk_to(stand, 3.0, 3.0);
    d.look(target);
    d.idle(1.5);
    assert_eq!(d.w.p().held, Some(cube));
    d.use_it();
    assert_eq!(d.w.p().held, None);
    assert!(d.idle_until(3.0, |d| d.fired("exit_door_left_a00.open")));
    d.idle(2.0);
    assert!(!d.fired("exit_door_left_a00.close"));

    assert!(d.go_to(vec3(-1340.0, -864.0, 128.0), 0.0));
    d.idle(1.5);
    assert!(d.go_to(vec3(-1472.0, -864.0, 140.0), 0.0));
    d.idle(12.0);
    let lift = center(&d.w, d.named("a00-a01_trigger_elevator_move"));
    teleport(&mut d, lift - vec3(0.0, 0.0, 40.0), Vec3::ZERO);
    assert!(d.idle_until(40.0, |d| d.change_level().is_some()));
    let (map, landmark, _) = d.change_level().unwrap();
    assert_eq!((map, landmark), ("testchmb_a_01", "a00-a01_landmark_elevator"));
}

fn player_trace(w: &SpWorld, start: Vec3, end: Vec3) -> TraceResult {
    let p = &w[w.player];
    let mut tr = TraceResult::default();
    let filter = |id: i32, _: u32| w.player_hits(id);
    w.trace(&Sweep { start, end, mins: p.mins, maxs: p.maxs }, MASK_PLAYERSOLID, Some(&filter), &mut tr);
    tr
}

/// Rides out of testchmb_a_00 and into testchmb_a_01, is never inside the lift's floor, and walks out of it.
#[test]
fn the_lift_goes_on_in_the_next_chamber() {
    let Some(w) = load_world(SpGame::Portal, "testchmb_a_00", None) else { return };
    let mut d = Driver::new(w);
    d.idle(1.0);
    let c = center(&d.w, d.named("a00-a01_trigger_elevator_move"));
    let floor = player_trace(&d.w, c + vec3(0.0, 0.0, 20.0), c - vec3(0.0, 0.0, 300.0)).end_pos;
    teleport(&mut d, floor + vec3(0.0, 0.0, 1.0), Vec3::ZERO);
    assert!(d.idle_until(60.0, |d| d.change_level().is_some()));
    let transition = d.change_level().unwrap().2.clone();

    let mut d = Driver::new(load_world(SpGame::Portal, "testchmb_a_01", Some(transition)).unwrap());
    for _ in 0..(4.0 / d.w.tick()).round() as usize {
        d.tick();
        let o = d.origin();
        assert!(!player_trace(&d.w, o, o).start_solid, "inside the lift at tick {}", d.w.tick_count);
    }
    assert_eq!(d.w.p().mv.ground_entity, d.named("a00-a01_elevator_body_model").id);
    let doors = d.named("a00-a01_elevator_door_model");
    assert_eq!(d.w[doors].anim.as_ref().map(|a| a.sequence.as_str()), Some("open"));
    assert!(!d.w.is_solid(doors));
    let o = d.origin();
    assert!(d.walk_to(o - vec3(170.0, 10.0, 0.0), 12.0, 5.0));
}

fn portal(w: &SpWorld, e: Ent) -> &PropPortal {
    match &w[e].kind {
        Kind::PropPortal(p) => p,
        _ => panic!("no portal"),
    }
}

/// A gun, and a portal on the floor and one on the wall ahead.
fn floor_and_wall(d: &mut Driver) -> (Ent, Ent) {
    d.idle(0.5);
    teleport(d, vec3(-1300.0, -400.0, 577.0), Vec3::ZERO);
    d.idle(0.5);
    let p = d.w.p_mut();
    p.portalgun = Some(Portalgun { can_fire1: true, can_fire2: true, next_fire: 0.0 });
    p.eye_angles = vec3(89.0, 0.0, p.eye_angles.z);
    let floor = d.w.fire_portal(0).expect("the floor");
    let p = d.w.p_mut();
    p.eye_angles = vec3(0.0, 180.0, p.eye_angles.z);
    (floor, d.w.fire_portal(1).expect("the wall"))
}

fn cube(w: &mut SpWorld, at: Vec3, angles: &str) -> Ent {
    let origin = [at.x, at.y, at.z].map(js_number_to_string).join(" ");
    let props = [
        ("classname", "prop_physics"),
        ("model", "models/props/metal_box.mdl"),
        ("origin", &origin),
        ("angles", angles),
    ];
    let props = props.map(|(k, v)| (k.into(), v.into())).to_vec();
    w.spawn_entity("prop_physics", Some(BspEntity { props }), |_, _| {})
}

/// A fall of 1000 units into the floor comes out of the wall as fast, for the player and for a cube.
#[test]
fn speedy_thing_goes_in_speedy_thing_comes_out() {
    let Some(w) = load_world(SpGame::Portal, "testchmb_a_00", None) else { return };
    let mut d = Driver::new(w);
    let (floor, wall) = floor_and_wall(&mut d);
    assert!((portal(&d.w, floor).frame.forward().z - 1.0).abs() < 1e-6);
    assert!((portal(&d.w, wall).frame.forward().x - 1.0).abs() < 1e-6);
    assert!(d.w.portals.is_linked(floor));
    let fall = (2.0 * 600.0 * 1000.0f64).sqrt();
    let o = portal(&d.w, floor).frame.origin;
    teleport(&mut d, o + vec3(0.0, 0.0, 40.0), vec3(0.0, 0.0, -fall));
    d.w.portals.last_teleport = None;
    assert!(d.idle_until(1.0, |d| d.w.portals.last_teleport.is_some()));
    let t = d.w.portals.last_teleport.unwrap();
    assert_eq!((t.from, t.to), (floor.id, wall.id));
    assert!(t.speed_in > fall && t.speed_in < fall + 60.0);
    assert!((t.speed_out - t.speed_in).abs() < 1e-9 * t.speed_in);
    assert!(d.w.p().mv.velocity.x > 0.95 * t.speed_in);
    assert!(d.origin().x > portal(&d.w, wall).frame.origin.x);

    let c = cube(&mut d.w, o + vec3(0.0, 0.0, 60.0), "0 0 0");
    let body = d.w.body_of(c.id).expect("a body");
    teleport(&mut d, vec3(-1300.0, -560.0, 577.0), Vec3::ZERO);
    d.w.physics.set_velocity(body, vec3(0.0, 0.0, -fall), true);
    d.w.portals.last_teleport = None;
    assert!(d.idle_until(1.0, |d| d.w.portals.last_teleport.is_some_and(|t| t.entity == c.id)));
    let t = d.w.portals.last_teleport.unwrap();
    assert!((t.speed_out - t.speed_in).abs() < 1e-9 * t.speed_in);
    assert!(d.w.physics.velocity(body).x > 0.9 * t.speed_in);
}

#[test]
fn a_fizzler_closes_the_gun_portals() {
    let Some(w) = load_world(SpGame::Portal, "testchmb_a_00", None) else { return };
    let mut d = Driver::new(w);
    let (a, b) = floor_and_wall(&mut d);
    assert!(portal(&d.w, a).activated && portal(&d.w, b).activated);
    let fryer = d.named("a00-a01_trigger_fryer_rm2");
    assert_eq!(d.w[fryer].classname, "trigger_portal_cleanser");
    let c = center(&d.w, fryer);
    teleport(&mut d, c - vec3(0.0, 0.0, 36.0), Vec3::ZERO);
    d.idle(0.3);
    assert!(!portal(&d.w, a).activated && !portal(&d.w, b).activated);
    let fizzle = |e: &&SpEvent| matches!(e, SpEvent::Effect { kind: EffectKind::PortalFizzle, .. });
    assert_eq!(d.events.iter().filter(fizzle).count(), 2);
}

#[test]
fn a_dropped_cube_settles() {
    let Some(w) = load_world(SpGame::Portal, "testchmb_a_00", None) else { return };
    let mut d = Driver::new(w);
    d.idle(0.5);
    let c = cube(&mut d.w, vec3(-1300.0, -400.0, 700.0), "20 30 10");
    let body = d.w.body_of(c.id).unwrap();
    d.idle(6.0);
    assert!(d.w.physics.velocity(body).length() < 1.0);
    let c = d.w.physics.center(body);
    assert!(c.z > 591.0 && c.z < 602.0);
    assert!((c.x + 1300.0).hypot(c.y + 400.0) < 64.0);
}
