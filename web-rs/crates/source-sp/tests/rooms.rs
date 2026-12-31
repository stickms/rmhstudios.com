//! The TypeScript's own tests on made-up rooms: `hl2-movement.test.ts`, `portal/portal-math.test.ts`,
//! `portal/portal-passage.test.ts` and `world/free-space.test.ts`.

mod support;

use serde_json::{Value, json};
use source_formats::math::{Vec3, angle_vectors, vec3};
use source_sim::constants::{FL_ONGROUND, IN_DUCK, IN_JUMP, MASK_PLAYERSOLID};
use source_sim::types::{TraceResult, UserCmd};
use source_sp::assets::EmptyAssets;
use source_sp::constants::*;
use source_sp::entities::base::{Ent, Kind};
use source_sp::player::SpUserCmd;
use source_sp::portal::math::{PORTAL_HALF_HEIGHT, PORTAL_HALF_WIDTH, PortalFrame, PortalTransform, rects_overlap};
use source_sp::portal::service::{MIN_FLOOR_EXIT_SPEED_PLAYER, Teleport, frame_boxes};
use source_sp::world::convex_trace::Sweep;
use source_sp::world::free_space::find_free_space;
use source_sp::world::{SpWorld, SpWorldInit};
use std::rc::Rc;
use std::sync::Arc;
use support::build_bsp;

fn brush(mins: [f64; 3], maxs: [f64; 3]) -> Value {
    json!({
        "planes": [[1, 0, 0, maxs[0]], [-1, 0, 0, -mins[0]], [0, 1, 0, maxs[1]], [0, -1, 0, -mins[1]],
            [0, 0, 1, maxs[2]], [0, 0, -1, -mins[2]]],
        "contents": 1, "tex": 0, "mins": mins, "maxs": maxs,
    })
}

/// A closed room with its floor at 0; `h` is half its width.
fn room(game: SpGame, h: f64, height: f64, more: Vec<Value>) -> SpWorld {
    let o = h + 192.0;
    let mut world = vec![
        brush([-o, -o, -192.0], [o, o, 0.0]),
        brush([-o, -o, height], [o, o, height + 192.0]),
        brush([-o, -o, 0.0], [-h, o, height]),
        brush([h, -o, 0.0], [o, o, height]),
        brush([-h, -o, 0.0], [h, -h, height]),
        brush([-h, h, 0.0], [h, o, height]),
    ];
    world.extend(more);
    let bsp = build_bsp(&json!({ "materials": [["a", 0]], "models": [world], "entities": [] }));
    let mut w = SpWorld::new(SpWorldInit::new(game, "room", Arc::new(bsp), Rc::new(EmptyAssets::new(game))));
    w.place_player(vec3(0.0, 0.0, 0.03125), Some(Vec3::ZERO), None);
    w
}

struct Walk {
    w: SpWorld,
    cmd: UserCmd,
    stuck: usize,
}

impl Walk {
    fn new(w: SpWorld) -> Self {
        Walk { w, cmd: UserCmd::default(), stuck: 0 }
    }
    fn tick(&mut self) {
        self.cmd.command_number += 1;
        self.cmd.view_angles = self.w.p().eye_angles;
        self.w.step(Some(SpUserCmd { cmd: self.cmd, impulse: 0 }));
        self.stuck += usize::from(!self.w.player_fits(self.at()));
    }
    fn run(&mut self, seconds: f64, until: impl Fn(&Self) -> bool) -> bool {
        for _ in 0..(seconds / 0.015).round() as usize {
            self.tick();
            if until(self) {
                return true;
            }
        }
        until(self)
    }
    fn through(&mut self, seconds: f64) -> Teleport {
        assert!(self.run(seconds, |t| t.w.portals.last_teleport.is_some()), "never through");
        self.w.portals.last_teleport.unwrap()
    }
    fn at(&self) -> Vec3 {
        self.w[self.w.player].origin
    }
    fn v(&self) -> Vec3 {
        self.w.p().mv.velocity
    }
    fn put(&mut self, o: Vec3, v: Vec3) {
        self.w.place_player(o, None, Some(v));
        self.w.portals.reset_player_tracking();
    }
    /// An open portal of the gun.
    fn portal(&mut self, which: usize, frame: PortalFrame) -> Ent {
        let e = self.w.spawn_entity("prop_portal", None, |w, e| {
            w[e].origin = frame.origin;
            w[e].angles = frame.angles();
        });
        if let Kind::PropPortal(p) = &mut self.w[e].kind {
            (p.which, p.from_gun, p.frame) = (which, true, frame);
        }
        self.w.open_portal(e);
        e
    }
    /// Whether the hull fits with no portal's hole cut.
    fn outside(&self) -> bool {
        let p = &self.w[self.w.player];
        let mut tr = TraceResult::default();
        let s = Sweep { start: p.origin, end: p.origin, mins: p.mins, maxs: p.maxs };
        self.w.trace(&s, MASK_PLAYERSOLID, None, &mut tr);
        !tr.start_solid
    }
}

fn flat(v: Vec3) -> f64 {
    v.x.hypot(v.y)
}

#[test]
fn half_life_2_moves_as_its_sources_say() {
    let new = || Walk::new(room(SpGame::Hl2, 4096.0, 4096.0, vec![]));
    // Free fall: g for every tick.
    let mut t = new();
    t.put(vec3(0.0, 0.0, 2000.0), Vec3::ZERO);
    t.run(1.5, |_| false);
    assert!((t.v().z + SP_GRAVITY * 1.5).abs() < 1e-6);
    // A jump: 160 u/s less three half ticks of gravity, to about 21 units.
    let mut t = new();
    t.run(0.03, |_| false);
    assert_ne!(t.w.p().mv.flags & FL_ONGROUND, 0);
    let z = t.at().z;
    t.cmd.buttons = IN_JUMP;
    t.tick();
    assert!((t.v().z - (HL2_JUMP_IMPULSE - 1.5 * SP_GRAVITY * 0.015)).abs() < 1e-6);
    let mut apex = z;
    for _ in 0..60 {
        t.tick();
        apex = apex.max(t.at().z);
    }
    let ideal = HL2_JUMP_IMPULSE * HL2_JUMP_IMPULSE / (2.0 * SP_GRAVITY);
    assert!(apex - z > ideal - 1.3 && apex - z < ideal + 0.1);
    // Speeds.
    let speed = |buttons: u32, suit: bool| {
        let mut t = new();
        t.w.p_mut().has_suit = suit;
        t.cmd.forward_move = 450.0;
        t.cmd.buttons = buttons;
        t.run(2.4, |_| false);
        flat(t.v())
    };
    assert!((speed(1 << 18, false) - HL2_WALK_SPEED).abs() < 1e-3);
    assert!((speed(0, false) - HL2_NORM_SPEED).abs() < 1e-3);
    assert!((speed(1 << 17, true) - HL2_SPRINT_SPEED).abs() < 1e-3);
    assert!((speed(IN_DUCK, false) - HL2_NORM_SPEED / 3.0).abs() < 0.1);
    // A jump from a crouch, and the push a running jump gets.
    let mut t = new();
    t.cmd.buttons = IN_DUCK;
    t.run(0.9, |_| false);
    t.cmd.buttons |= IN_JUMP;
    t.tick();
    assert!(t.v().z > 100.0);
    let mut t = new();
    t.cmd.forward_move = 450.0;
    t.run(3.0, |_| false);
    t.cmd.buttons = IN_JUMP;
    t.tick();
    assert!(flat(t.v()) > HL2_NORM_SPEED + 1.0 && flat(t.v()) <= HL2_NORM_SPEED * 1.5 + 1e-6);
    // A fall of 600 units takes about 81 of 100.
    let mut t = new();
    t.put(vec3(0.0, 0.0, 600.0), Vec3::ZERO);
    t.run(3.0, |_| false);
    let health = t.w[t.w.player].health;
    assert!(health > 0.0 && health < 30.0, "{health}");
}

#[test]
fn a_passage_turns_place_and_speed() {
    let floor = PortalFrame::from_angles(Vec3::ZERO, vec3(-90.0, 0.0, 0.0));
    let wall = PortalFrame::from_angles(vec3(1000.0, 200.0, 64.0), Vec3::ZERO);
    assert!((floor.forward().z - 1.0).abs() < 1e-12 && (wall.forward().x - 1.0).abs() < 1e-12);
    let up = PortalFrame::from_normal_up(Vec3::ZERO, vec3(0.0, -1.0, 0.0), vec3(0.0, 0.0, 1.0)).up();
    assert!((up.z - 1.0).abs() < 1e-12);
    let tr = PortalTransform::new(&floor, &wall);
    assert!((tr.point(Vec3::ZERO) - wall.origin).length() < 1e-9);
    assert!((wall.plane_distance(tr.point(vec3(0.0, 0.0, -3.0))) - 3.0).abs() < 1e-9);
    assert!((wall.plane_distance(tr.point(vec3(0.0, 0.0, 5.0))) + 5.0).abs() < 1e-9);
    for fall in [100.0f64, 1000.0, 4000.0] {
        let into = vec3(13.5, -7.25, -(2.0 * 600.0 * fall).sqrt());
        let out = tr.vector(into);
        assert!((out.length() - into.length()).abs() < 1e-9 * into.length());
        assert!((out.x + into.z).abs() < 1e-9);
    }
    let a = PortalFrame::from_angles(vec3(-37.0, 512.0, 300.0), vec3(0.0, 33.0, 0.0));
    let b = PortalFrame::from_angles(vec3(800.0, -64.0, 32.0), vec3(90.0, 0.0, 0.0));
    let p = vec3(-20.0, 500.0, 310.0);
    let back = PortalTransform::new(&b, &a).point(PortalTransform::new(&a, &b).point(p));
    assert!((back - p).length() < 1e-9);
    let north = PortalFrame::from_angles(Vec3::ZERO, vec3(0.0, 90.0, 0.0));
    let east = PortalFrame::from_angles(Vec3::ZERO, Vec3::ZERO);
    let looks = PortalTransform::new(&north, &east).angles(vec3(0.0, -90.0, 0.0));
    assert!((angle_vectors(looks).forward.x - 1.0).abs() < 1e-9);
    assert_eq!(floor.segment_enters(vec3(10.0, 20.0, 30.0), vec3(10.0, 20.0, -30.0), 0.0), Some(0.5));
    assert_eq!(floor.segment_enters(vec3(10.0, 20.0, -30.0), vec3(10.0, 20.0, 30.0), 0.0), None);
    assert_eq!(floor.segment_enters(vec3(100.0, 0.0, 30.0), vec3(100.0, 0.0, -30.0), 0.0), None);
    assert!(wall.within_rect(vec3(1000.0, 231.0, 119.0), 0.0) && !wall.within_rect(vec3(1000.0, 233.0, 64.0), 0.0));
    let at = |y: f64, yaw: f64| PortalFrame::from_angles(vec3(0.0, y, 64.0), vec3(0.0, yaw, 0.0));
    assert!(rects_overlap(&at(0.0, 0.0), &at(40.0, 0.0)));
    assert!(!rects_overlap(&at(0.0, 0.0), &at(70.0, 0.0)));
    assert!(!rects_overlap(&at(0.0, 0.0), &at(0.0, 180.0)));
}

#[test]
fn free_space_is_the_nearest() {
    let fits = |p: Vec3| p.z >= 0.0 && p.x + 16.0 <= 100.0;
    let at = vec3(0.0, 0.0, 10.0);
    assert_eq!(find_free_space(at, fits, None, 64.0), Some(at));
    let r = find_free_space(vec3(0.0, 0.0, -2.5), fits, None, 64.0).unwrap();
    assert!((0.0..1.0).contains(&r.z) && r.x == 0.0 && r.y == 0.0);
    let r = find_free_space(vec3(90.0, 0.0, 0.0), fits, Some(vec3(-5.0, 0.0, 0.0)), 64.0).unwrap();
    assert!(r.x <= 84.0 && r.z == 0.0);
    assert_eq!(find_free_space(vec3(0.0, 0.0, -100.0), fits, None, 64.0), None);
    assert!(find_free_space(vec3(0.0, 0.0, -60.0), fits, None, 64.0).unwrap().z >= 0.0);
}

const HALF: f64 = 512.0;
const HEIGHT: f64 = 256.0;

fn portals(more: Vec<Value>) -> Walk {
    Walk::new(room(SpGame::Portal, HALF, HEIGHT, more))
}

/// On the floor, its top facing the yaw it was shot at.
fn floor(x: f64, y: f64, yaw: f64) -> PortalFrame {
    let (s, c) = yaw.to_radians().sin_cos();
    PortalFrame::from_normal_up(vec3(x, y, 0.0), vec3(0.0, 0.0, 1.0), vec3(c, s, 0.0))
}

/// On the -x wall, 8 units over the floor.
fn wall() -> PortalFrame {
    let at = vec3(-HALF, 0.0, PORTAL_HALF_HEIGHT + 8.0);
    PortalFrame::from_normal_up(at, vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0))
}

fn on_floor() -> Vec3 {
    vec3(0.0, 0.0, 0.03125)
}

#[test]
fn floor_portals_work_at_any_yaw() {
    for yaw in [0.0, 23.0, 37.0, 61.0, 90.0, 145.0, 222.0, 300.0] {
        let mut t = portals(vec![]);
        let (a, b) = (t.portal(0, floor(0.0, 0.0, yaw)), t.portal(1, wall()));
        t.put(vec3(0.0, 0.0, 40.0), vec3(0.0, 0.0, -300.0));
        let tp = t.through(1.0);
        assert_eq!((tp.from, tp.to), (a.id, b.id));
        assert!((tp.speed_out - tp.speed_in).abs() < 1e-9 * tp.speed_in);
        assert!(t.v().x > 0.95 * tp.speed_in);
        t.run(1.0, |_| false);
        // Standing still on it drops the player through.
        t.put(on_floor(), Vec3::ZERO);
        t.w.portals.last_teleport = None;
        assert_eq!(t.through(2.0).from, a.id);
        assert_eq!(t.stuck, 0, "yaw {yaw}");
    }
}

#[test]
fn the_rim_of_a_hole_holds() {
    let mut t = portals(vec![]);
    let a = t.portal(0, floor(0.0, 0.0, 37.0));
    t.portal(1, wall());
    // Across its width by 30: the hull reaches past the half width of 32.
    let (s, c) = 37f64.to_radians().sin_cos();
    t.put(vec3(-s * 30.0, c * 30.0, 0.03125), Vec3::ZERO);
    t.run(1.0, |_| false);
    assert_eq!(t.w.portals.last_teleport, None);
    assert!(t.at().z > -0.1);
    // Walking onto it falls in.
    t.put(vec3(-90.0, 0.0, 0.03125), Vec3::ZERO);
    t.run(0.2, |_| false);
    t.cmd.forward_move = 175.0;
    assert_eq!(t.through(3.0).from, a.id);
    assert_eq!(t.stuck, 0);

    let fr = floor(0.0, 0.0, 37.0);
    let inside = |f: f64, l: f64, u: f64| {
        let at = |k: usize| fr.origin.get(k) + fr.m[k * 3] * f + fr.m[k * 3 + 1] * l + fr.m[k * 3 + 2] * u;
        let p = [at(0), at(1), at(2)];
        let within = |q: &[f64; 4]| q[0] * p[0] + q[1] * p[1] + q[2] * p[2] - q[3] <= 0.0;
        frame_boxes(&fr).iter().any(|b| b.set.planes.iter().all(within))
    };
    assert!(frame_boxes(&fr).iter().all(|b| b.set.planes.len() == 12));
    assert!(frame_boxes(&wall()).iter().all(|b| b.set.planes.len() == 6));
    let (w, h) = (PORTAL_HALF_WIDTH, PORTAL_HALF_HEIGHT);
    assert!(!inside(-20.0, 0.0, 0.0) && !inside(-20.0, w - 1.0, h - 1.0));
    assert!(inside(-20.0, w + 4.0, 0.0) && inside(-20.0, -w - 4.0, 0.0));
    assert!(inside(-20.0, 0.0, h + 4.0) && inside(-20.0, 0.0, -h - 4.0));
}

#[test]
fn a_portal_that_faces_up_throws_the_player_clear() {
    let mut t = portals(vec![]);
    t.portal(0, wall());
    let b = t.portal(1, floor(200.0, 0.0, 61.0));
    t.put(vec3(-HALF + 80.0, 0.0, 0.03125), Vec3::ZERO);
    t.w.p_mut().eye_angles.y = 180.0;
    t.run(0.1, |_| false);
    t.cmd.forward_move = 120.0;
    let tp = t.through(3.0);
    t.cmd.forward_move = 0.0;
    assert_eq!(tp.to, b.id);
    assert!(tp.speed_in < MIN_FLOOR_EXIT_SPEED_PLAYER);
    assert!(t.v().z >= MIN_FLOOR_EXIT_SPEED_PLAYER);
    assert!(t.run(1.5, |t| t.at().z > 1.0));
    assert_eq!(t.stuck, 0);
    // From the ceiling up out of the floor.
    for yaw in [0.0, 37.0, 145f64] {
        let (s, c) = yaw.to_radians().sin_cos();
        let mut t = portals(vec![]);
        let up = PortalFrame::from_normal_up(vec3(0.0, 0.0, HEIGHT), vec3(0.0, 0.0, -1.0), vec3(-c, -s, 0.0));
        let a = t.portal(0, up);
        t.portal(1, floor(300.0, 0.0, 0.0));
        t.put(vec3(0.0, 0.0, HEIGHT - 102.0), vec3(0.0, 0.0, 400.0));
        assert_eq!(t.through(1.0).from, a.id);
        assert!(t.v().z >= MIN_FLOOR_EXIT_SPEED_PLAYER);
        t.run(1.0, |_| false);
        assert_eq!(t.stuck, 0);
    }
    // Floor to floor turns the fall round.
    let mut t = portals(vec![]);
    t.portal(0, floor(0.0, 0.0, 37.0));
    t.portal(1, floor(300.0, 100.0, 145.0));
    t.put(vec3(0.0, 0.0, 60.0), vec3(0.0, 0.0, -600.0));
    let tp = t.through(1.0);
    assert!((tp.speed_out - tp.speed_in).abs() < 1e-9 * tp.speed_in);
    assert!(t.v().z > 0.99 * tp.speed_in);
}

#[test]
fn the_way_out_is_never_inside_a_solid() {
    // A crate before the exit.
    let mut t = portals(vec![brush([-HALF + 10.0, -60.0, 0.0], [-HALF + 40.0, 60.0, 40.0])]);
    t.portal(0, floor(0.0, 0.0, 0.0));
    let b = t.portal(1, wall());
    t.put(vec3(0.0, 0.0, 40.0), vec3(0.0, 0.0, -400.0));
    assert_eq!(t.through(1.0).to, b.id);
    t.run(1.0, |_| false);
    assert_eq!(t.stuck, 0);
    // The passage closes while the player is down in the hole.
    let mut t = portals(vec![]);
    t.portal(0, floor(0.0, 0.0, 37.0));
    let b = t.portal(1, wall());
    t.put(on_floor(), Vec3::ZERO);
    assert!(t.run(2.0, |t| t.at().z < -20.0));
    assert_eq!(t.w.portals.last_teleport, None);
    assert!(!t.outside());
    t.w.close_portal(b, false);
    assert!(t.outside() && t.at().z >= 0.0);
    t.stuck = 0;
    t.run(0.5, |_| false);
    assert_eq!(t.stuck, 0);
}
