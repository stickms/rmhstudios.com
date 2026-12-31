//! `sim/movement.test.ts`: movement against the SDK's numbers. Expected values are derived from the SDK
//! formulas, not read back from the implementation.

use source_sim::collision::CollisionWorld;
use source_sim::constants::*;
use source_sim::game::movement::*;
use source_sim::game::testworld::*;
use source_sim::game::v::{length_2d, simple_spline, vec3};
use source_sim::types::{TraceResult, UserCmd};

const DT: f64 = TICK_INTERVAL;
const EPS: f64 = 0.03125;

#[derive(Default)]
struct Ctx {
    world: BoxWorld,
    curtime: f64,
    steps: Vec<(String, f64, usize)>,
    ticks: usize,
    jumps: Vec<bool>,
    lands: Vec<f64>,
    damage: Vec<f64>,
    water: Vec<(i32, i32, bool)>,
    charges_ended: usize,
}

impl MoveHost for Ctx {
    fn world(&self) -> &dyn CollisionWorld {
        &self.world
    }
    fn curtime(&self) -> f64 {
        self.curtime
    }
    fn on_footstep(&mut self, _: &mut MoveState, name: &str, volume: f64) {
        self.steps.push((name.to_owned(), volume, self.ticks));
    }
    fn on_jump(&mut self, _: &mut MoveState, air: bool) {
        self.jumps.push(air);
    }
    fn on_land(&mut self, _: &mut MoveState, speed: f64) {
        self.lands.push(speed);
    }
    fn on_fall_damage(&mut self, _: &mut MoveState, speed: f64) {
        self.damage.push(speed);
    }
    fn on_water_level_change(&mut self, _: &mut MoveState, a: i32, b: i32, splash: bool) {
        self.water.push((a, b, splash));
    }
    fn on_charge_end(&mut self, _: &mut MoveState) {
        self.charges_ended += 1;
    }
}

fn ctx(brushes: Vec<Brush>) -> Ctx {
    Ctx { world: BoxWorld::new(brushes), ..Ctx::default() }
}

fn bx(a: [f64; 3], b: [f64; 3]) -> Brush {
    box_brush(vec3(a[0], a[1], a[2]), vec3(b[0], b[1], b[2]))
}

fn floor() -> Vec<Brush> {
    vec![bx([-8192.0, -8192.0, -64.0], [8192.0, 8192.0, 0.0])]
}

fn tick(s: &mut MoveState, cmd: &mut UserCmd, ctx: &mut Ctx, n: usize, mut each: impl FnMut(&MoveState, usize)) {
    for i in 0..n {
        cmd.command_number += 1;
        player_move(s, cmd, ctx);
        ctx.curtime += DT;
        ctx.ticks += 1;
        each(s, i);
    }
}

fn run(s: &mut MoveState, cmd: &mut UserCmd, ctx: &mut Ctx, n: usize) {
    tick(s, cmd, ctx, n, |_, _| {});
}

fn idle(s: &mut MoveState, ctx: &mut Ctx, n: usize) {
    run(s, &mut UserCmd::default(), ctx, n);
}

/// A player dropped just above (x, y, z) and left to settle.
fn spawn_at(cls: i32, ctx: &mut Ctx, x: f64, y: f64, z: f64) -> MoveState {
    let mut s = MoveState::new(cls, TF_TEAM_RED);
    s.origin = vec3(x, y, z);
    idle(&mut s, ctx, 40);
    s
}

fn spawn(cls: i32, ctx: &mut Ctx) -> MoveState {
    spawn_at(cls, ctx, 0.0, 0.0, 1.0)
}

fn loose(cls: i32, x: f64, y: f64, z: f64) -> MoveState {
    let mut s = MoveState::new(cls, TF_TEAM_RED);
    s.origin = vec3(x, y, z);
    s
}

fn press(buttons: u32, forward: f64, side: f64) -> UserCmd {
    UserCmd { buttons, forward_move: forward, side_move: side, ..UserCmd::default() }
}

#[track_caller]
fn close(a: f64, b: f64, digits: i32) {
    assert!((a - b).abs() < 0.5 * 10f64.powi(-digits), "{a} is not {b}");
}

fn ground_accel(max: f64, ticks: usize) -> Vec<f64> {
    let mut v: f64 = 0.0;
    (0..ticks)
        .map(|_| {
            if v >= 0.1 {
                v = (v - v.max(100.0) * 4.0 * DT).max(0.0);
            }
            let add = max - v;
            if add > 0.0 {
                v += add.min(10.0 * DT * max);
            }
            v = v.min(max);
            if v < 1.0 {
                v = 0.0;
            }
            v
        })
        .collect()
}

#[test]
fn class_data() {
    assert_eq!(CLASS_MAX_SPEED[1..], [400.0, 300.0, 240.0, 280.0, 320.0, 230.0, 300.0, 320.0, 300.0]);
    assert_eq!(CLASS_EYE_HEIGHT[1..], [65.0, 75.0, 68.0, 68.0, 75.0, 75.0, 68.0, 75.0, 68.0]);
    for cls in ALL_CLASSES {
        assert_eq!(MoveState::new(cls, 0).view_offset_z, CLASS_EYE_HEIGHT[cls as usize]);
    }
}

#[test]
fn stock_max_speed_rules() {
    let speed = |cls, set: fn(&mut MaxSpeedInput)| {
        let mut i = MaxSpeedInput { class_index: cls, ..Default::default() };
        set(&mut i);
        calculate_max_speed(&i)
    };
    assert_eq!(speed(TF_CLASS_SNIPER, |i| i.aiming = true), 80.0);
    assert_eq!(
        speed(TF_CLASS_SNIPER, |i| {
            i.aiming = true;
            i.aiming_with_bow = true;
        }),
        160.0
    );
    assert_eq!(speed(TF_CLASS_HEAVYWEAPONS, |i| i.aiming = true), 110.0);
    assert_eq!(speed(TF_CLASS_SPY, |i| i.disguise_class = TF_CLASS_HEAVYWEAPONS), 230.0);
    assert_eq!(speed(TF_CLASS_SPY, |i| i.disguise_class = TF_CLASS_SCOUT), 320.0);
    assert_eq!(
        speed(TF_CLASS_SPY, |i| {
            i.disguise_class = TF_CLASS_HEAVYWEAPONS;
            i.stealthed = true;
        }),
        320.0
    );
    assert_eq!(speed(TF_CLASS_DEMOMAN, |i| i.shield_charging = true), 750.0);
    close(speed(TF_CLASS_ENGINEER, |i| i.carrying_object = true), 270.0, 9);
    close(speed(TF_CLASS_PYRO, |i| i.team_win = TeamWin::Winner), 330.0, 9);
    assert_eq!(speed(TF_CLASS_MEDIC, |i| i.heal_target_max_speed = Some(400.0)), 400.0);
    assert_eq!(
        speed(TF_CLASS_SCOUT, |i| {
            i.is_observer = true;
            i.observer_roaming = true;
        }),
        400.0
    );
}

#[test]
fn standing_still_does_not_drift() {
    let mut c = ctx(floor());
    let mut s = spawn_at(TF_CLASS_SOLDIER, &mut c, 10.5, -3.25, 1.0);
    assert!(s.is_on_ground());
    close(s.origin.z, EPS, 9);
    let start = s.origin;
    idle(&mut s, &mut c, 1000);
    assert_eq!(s.origin, start);
    assert_eq!(s.velocity, vec3(0.0, 0.0, 0.0));
}

#[test]
fn every_class_accelerates_by_the_sdk_recurrence() {
    for cls in ALL_CLASSES {
        let mut c = ctx(floor());
        let mut s = spawn(cls, &mut c);
        let max = CLASS_MAX_SPEED[cls as usize];
        let expected = ground_accel(max, 120);
        let mut cmd = press(IN_FORWARD, 450.0, 0.0);
        tick(&mut s, &mut cmd, &mut c, 120, |s, i| {
            let sp = length_2d(s.velocity);
            close(sp, expected[i], 9);
            assert!(sp <= max + 1e-9);
            close(s.velocity.y, 0.0, 9);
        });
        close(length_2d(s.velocity), max, 9);
        assert_eq!(expected.iter().position(|&v| v >= max), Some(8));
    }
}

#[test]
fn stops_by_the_friction_recurrence() {
    let mut c = ctx(floor());
    let mut s = spawn(TF_CLASS_SCOUT, &mut c);
    run(&mut s, &mut press(0, 450.0, 0.0), &mut c, 100);
    close(length_2d(s.velocity), 400.0, 9);
    let (mut v, mut dist, mut ticks) = (400.0f64, 0.0, 0);
    while v > 0.0 {
        v = (v - v.max(100.0) * 4.0 * DT).max(0.0);
        if v < 1.0 {
            v = 0.0;
        }
        dist += v * DT;
        ticks += 1;
    }
    let x0 = s.origin.x;
    idle(&mut s, &mut c, ticks + 50);
    close(s.origin.x - x0, dist, 6);
    assert_eq!(s.velocity.x, 0.0);
    assert!(ticks > 35 && ticks < 45);
}

#[test]
fn caps_backpedal_and_conveyor() {
    let mut c = ctx(floor());
    let mut s = spawn(TF_CLASS_SCOUT, &mut c);
    s.max_speed = 600.0;
    run(&mut s, &mut press(0, 450.0, 0.0), &mut c, 200);
    close(length_2d(s.velocity), 520.0, 9);

    let mut s = spawn(TF_CLASS_SOLDIER, &mut c);
    run(&mut s, &mut press(IN_BACK, -450.0, 0.0), &mut c, 200);
    close(s.velocity.x, -240.0 * 0.9, 9);
    let mut s = spawn(TF_CLASS_SOLDIER, &mut c);
    run(&mut s, &mut press(0, 0.0, 450.0), &mut c, 200);
    close(length_2d(s.velocity), 240.0, 9);

    let mut s = spawn(TF_CLASS_MEDIC, &mut c);
    s.base_velocity = vec3(100.0, 0.0, 0.0);
    let x0 = s.origin.x;
    idle(&mut s, &mut c, 10);
    close(s.origin.x - x0, 100.0 * DT * 10.0, 9);
    close(s.velocity.x, 0.0, 9);
}

#[test]
fn footsteps_at_the_tf_interval() {
    let mut c = ctx(floor());
    let mut s = spawn(TF_CLASS_SCOUT, &mut c);
    let from = c.ticks;
    run(&mut s, &mut press(0, 450.0, 0.0), &mut c, 300);
    let late: Vec<_> = c.steps.iter().filter(|x| x.2 > from + 60).collect();
    assert!(late.len() > 5);
    assert!(late.iter().all(|x| x.0 == "concrete" && x.1 == 0.5));
    assert!(late.windows(2).all(|w| w[1].2 - w[0].2 == 16));
}

fn step_world(h: f64) -> Vec<Brush> {
    let mut w = floor();
    w.push(bx([64.0, -512.0, 0.0], [1024.0, 512.0, h]));
    w
}

#[test]
fn an_18_unit_step_is_walked_and_19_blocks() {
    let mut c = ctx(step_world(18.0));
    let mut s = spawn(TF_CLASS_HEAVYWEAPONS, &mut c);
    run(&mut s, &mut press(0, 450.0, 0.0), &mut c, 100);
    assert!(s.origin.x > 200.0 && s.is_on_ground());
    close(s.origin.z, 18.0 + EPS, 9);

    let mut c = ctx(step_world(19.0));
    let mut s = spawn(TF_CLASS_HEAVYWEAPONS, &mut c);
    run(&mut s, &mut press(0, 450.0, 0.0), &mut c, 100);
    close(s.origin.x, 64.0 - 24.0 - EPS, 6);
    close(s.origin.z, EPS, 9);
}

fn ramp_world(deg: f64) -> (Vec<Brush>, f64) {
    let tan = (deg * std::f64::consts::PI / 180.0).tan();
    let mut w = floor();
    w.push(ramp_brush(0.0, 1024.0, -512.0, 512.0, 0.0, 1024.0 * tan));
    (w, tan)
}

#[test]
fn a_45_degree_slope_holds_and_46_slides() {
    let (w, tan) = ramp_world(45.0);
    let mut c = ctx(w);
    let mut s = spawn_at(TF_CLASS_SOLDIER, &mut c, 400.0, 0.0, 424.0 * tan + 1.0);
    idle(&mut s, &mut c, 60);
    assert!(s.is_on_ground());
    let at = s.origin;
    idle(&mut s, &mut c, 300);
    close(s.origin.x, at.x, 9);
    close(s.origin.z, at.z, 9);

    let (w, tan) = ramp_world(46.0);
    let mut c = ctx(w);
    let mut s = spawn_at(TF_CLASS_SOLDIER, &mut c, 400.0, 0.0, 424.0 * tan + 1.0);
    let mut grounded = 0;
    tick(&mut s, &mut UserCmd::default(), &mut c, 60, |s, _| {
        if s.is_on_ground() && s.origin.x > 0.0 {
            grounded += 1;
        }
    });
    assert_eq!(grounded, 0);
    assert!(s.origin.x < 300.0);
}

fn apex() -> f64 {
    let (mut h, mut v) = (0.0, 289.0 - 12.0);
    while v > 0.0 {
        h += v * DT;
        v -= 12.0;
    }
    h
}

#[test]
fn standing_and_crouch_jumps() {
    close(apex(), 50.04, 9);
    let mut c = ctx(floor());
    let mut s = spawn(TF_CLASS_SOLDIER, &mut c);
    let z0 = s.origin.z;
    let mut cmd = press(IN_JUMP, 0.0, 0.0);
    run(&mut s, &mut cmd, &mut c, 1);
    close(s.velocity.z, 289.0 - 18.0, 9);
    let mut max_z = s.origin.z;
    c.lands.clear();
    tick(&mut s, &mut cmd, &mut c, 120, |s, _| max_z = max_z.max(s.origin.z));
    close(max_z - z0, apex(), 9);
    assert_eq!(c.jumps, [false], "holding jump does not pogo");
    assert_eq!(c.lands.len(), 1);
    assert!(s.is_on_ground());

    let mut s = spawn(TF_CLASS_SOLDIER, &mut c);
    let z0 = s.origin.z;
    let mut cmd = press(IN_JUMP, 0.0, 0.0);
    run(&mut s, &mut cmd, &mut c, 1);
    cmd.buttons = IN_JUMP | IN_DUCK;
    let mut max_z: f64 = 0.0;
    tick(&mut s, &mut cmd, &mut c, 120, |s, _| max_z = max_z.max(s.origin.z));
    close(max_z - z0, apex() + 20.0, 9);
    assert!(s.flags & FL_DUCKING != 0);
}

#[test]
fn no_ground_jump_while_ducked() {
    let mut c = ctx(floor());
    let mut s = spawn(TF_CLASS_PYRO, &mut c);
    let mut cmd = press(IN_DUCK, 0.0, 0.0);
    run(&mut s, &mut cmd, &mut c, 30);
    assert!(s.ducked);
    cmd.buttons = IN_DUCK | IN_JUMP;
    run(&mut s, &mut cmd, &mut c, 1);
    assert!(s.is_on_ground());
    assert_eq!(s.velocity.z, 0.0);
}

#[test]
fn scouts_double_jump_once_and_others_not() {
    let mut c = ctx(floor());
    let mut s = spawn(TF_CLASS_SCOUT, &mut c);
    let mut cmd = press(IN_JUMP, 0.0, 0.0);
    run(&mut s, &mut cmd, &mut c, 1);
    cmd.buttons = 0;
    run(&mut s, &mut cmd, &mut c, 10);
    cmd.buttons = IN_JUMP;
    cmd.forward_move = 450.0;
    run(&mut s, &mut cmd, &mut c, 1);
    close(s.velocity.z, TF_AIRDASH_IMPULSE - 6.0, 9);
    close(s.velocity.x, 400.0, 9);
    assert_eq!(s.air_dash, 1);
    let vz = s.velocity.z;
    cmd.buttons = 0;
    run(&mut s, &mut cmd, &mut c, 1);
    cmd.buttons = IN_JUMP;
    run(&mut s, &mut cmd, &mut c, 1);
    close(s.velocity.z, vz - 24.0, 9);
    assert_eq!(c.jumps, [false, true]);
    idle(&mut s, &mut c, 120);
    assert!(s.is_on_ground());
    assert_eq!(s.air_dash, 0);

    let mut s = spawn(TF_CLASS_SOLDIER, &mut c);
    let mut cmd = press(IN_JUMP, 0.0, 0.0);
    run(&mut s, &mut cmd, &mut c, 1);
    cmd.buttons = 0;
    run(&mut s, &mut cmd, &mut c, 5);
    let vz = s.velocity.z;
    cmd.buttons = IN_JUMP;
    run(&mut s, &mut cmd, &mut c, 1);
    close(s.velocity.z, vz - 12.0, 9);
}

#[test]
fn bunny_hop_cap_and_air_strafe() {
    let mut c = ctx(floor());
    let mut s = spawn(TF_CLASS_SOLDIER, &mut c);
    s.velocity.x = 600.0;
    run(&mut s, &mut press(IN_JUMP, 0.0, 0.0), &mut c, 1);
    close(s.velocity.x, (600.0 * 1.2 * 240.0) / (600.0f64 * 600.0 + 36.0).sqrt(), 9);

    let mut s = loose(TF_CLASS_SCOUT, 0.0, 0.0, 3000.0);
    s.velocity = vec3(400.0, 0.0, 0.0);
    let mut cmd = press(0, 0.0, 450.0);
    let mut expected: f64 = 400.0;
    for _ in 0..100 {
        cmd.view_angles.y = (s.velocity.y.atan2(s.velocity.x) * 180.0) / std::f64::consts::PI;
        run(&mut s, &mut cmd, &mut c, 1);
        expected = (expected * expected + 900.0).sqrt();
        close(length_2d(s.velocity), expected, 6);
    }
    close(length_2d(s.velocity), 500.0, 6);
    assert!(!s.is_on_ground());
}

#[test]
fn ducking_transition_and_crouch_walk() {
    let mut c = ctx(floor());
    let mut s = spawn(TF_CLASS_SNIPER, &mut c);
    let mut cmd = press(IN_DUCK, 0.0, 0.0);
    run(&mut s, &mut cmd, &mut c, 1);
    assert!(s.ducking);
    assert_eq!(s.view_offset_z, 75.0);
    for k in 1..=13 {
        run(&mut s, &mut cmd, &mut c, 1);
        let frac = simple_spline((0.015 * f64::from(k)) / 0.2);
        close(s.view_offset_z, 45.0 * frac + 75.0 * (1.0 - frac), 9);
        assert!(!s.ducked);
    }
    run(&mut s, &mut cmd, &mut c, 1);
    assert!(s.ducked && s.flags & FL_DUCKING != 0);
    assert_eq!(s.view_offset_z, 45.0);
    cmd.forward_move = 450.0;
    run(&mut s, &mut cmd, &mut c, 150);
    close(length_2d(s.velocity), 300.0 * 0.33333333, 6);
    cmd.forward_move = 0.0;
    cmd.buttons = 0;
    run(&mut s, &mut cmd, &mut c, 14);
    assert!(s.ducked);
    run(&mut s, &mut cmd, &mut c, 1);
    assert!(!s.ducked);
    assert_eq!(s.view_offset_z, 75.0);
}

#[test]
fn reduck_lockout_and_two_air_ducks() {
    let mut c = ctx(floor());
    let mut s = spawn(TF_CLASS_MEDIC, &mut c);
    let mut cmd = press(IN_DUCK, 0.0, 0.0);
    run(&mut s, &mut cmd, &mut c, 3);
    cmd.buttons = 0;
    run(&mut s, &mut cmd, &mut c, 1);
    cmd.buttons = IN_DUCK;
    run(&mut s, &mut cmd, &mut c, 1);
    assert!(!(s.ducking && !s.ducked && s.duck_time == 1000.0));
    assert!(!s.ducked);

    let mut s = spawn(TF_CLASS_SOLDIER, &mut c);
    s.origin.z = 2000.0;
    s.ground_entity = -1;
    s.flags = 0;
    let mut cmd = UserCmd::default();
    for _ in 0..2 {
        cmd.buttons = IN_DUCK;
        run(&mut s, &mut cmd, &mut c, 1);
        assert!(s.ducked);
        cmd.buttons = 0;
        run(&mut s, &mut cmd, &mut c, 1);
        assert!(!s.ducked);
    }
    assert_eq!(s.air_ducked, 2);
    cmd.buttons = IN_DUCK;
    run(&mut s, &mut cmd, &mut c, 1);
    assert!(!s.ducked);
}

#[test]
fn stays_ducked_under_a_low_ceiling() {
    let mut w = floor();
    w.push(bx([-64.0, -64.0, 70.0], [64.0, 64.0, 100.0]));
    let mut c = ctx(w);
    let mut s = loose(TF_CLASS_ENGINEER, 300.0, 0.0, 1.0);
    let mut cmd = press(IN_DUCK, 0.0, 0.0);
    run(&mut s, &mut cmd, &mut c, 40);
    cmd.forward_move = -450.0;
    run(&mut s, &mut cmd, &mut c, 200);
    assert!(s.origin.x < 40.0);
    cmd.buttons = 0;
    cmd.forward_move = 0.0;
    run(&mut s, &mut cmd, &mut c, 60);
    assert!(s.ducked);
    assert_eq!(s.view_offset_z, 45.0);
}

#[test]
fn falling_speeds_and_damage() {
    let mut c = ctx(floor());
    for h in [100.0, 250.0, 400.0] {
        let mut s = loose(TF_CLASS_SOLDIER, 0.0, 0.0, h);
        idle(&mut s, &mut c, 200);
        assert!(s.is_on_ground());
    }
    assert_eq!(c.lands.len(), 3);
    for (i, h) in [100.0f64, 250.0, 400.0].into_iter().enumerate() {
        let (mut z, mut v) = (h, 0.0f64);
        let expected = loop {
            let at_start = -v;
            v -= 6.0;
            z = (z + v * DT).max(EPS);
            if z < 2.0 + EPS {
                break at_start;
            }
            v -= 6.0;
        };
        close(c.lands[i], expected, 9);
        assert!((c.lands[i] - (2.0 * 800.0 * h).sqrt()).abs() < 24.0);
    }
    assert_eq!(c.damage, [c.lands[1], c.lands[2]]);
    assert!(c.lands[1] > 580.0 && c.lands[1] < 650.0);
    assert_eq!(tf_fall_damage(c.lands[1], 200.0, 1.0), 0.0);
    close(tf_fall_damage(c.lands[2], 200.0, 1.0), ((5.0 * c.lands[2]) / 300.0) * 2.0, 9);

    let hp = class_max_health(TF_CLASS_SOLDIER);
    assert_eq!(hp, 200.0);
    assert_eq!(tf_fall_damage(650.0, hp, 1.0), 0.0);
    close(tf_fall_damage(900.0, hp, 1.0), 30.0, 9);
    close(tf_fall_damage(900.0, hp, 1.2), 36.0, 9);
    close(tf_fall_damage(651.0, class_max_health(TF_CLASS_SCOUT), 1.0), ((5.0 * 651.0) / 300.0) * 1.25, 9);
}

#[test]
fn hard_landing_rolls_the_view() {
    let mut c = ctx(floor());
    let mut s = loose(TF_CLASS_SOLDIER, 0.0, 0.0, 400.0);
    let mut peak: f64 = 0.0;
    tick(&mut s, &mut UserCmd::default(), &mut c, 100, |s, _| peak = peak.max(s.punch_angle.z.abs()));
    assert!(peak > 5.0);
    idle(&mut s, &mut c, 300);
    assert_eq!(s.punch_angle.z, 0.0);
}

fn pool() -> Vec<Brush> {
    let mut w = floor();
    w.push(water_brush(vec3(-4096.0, -4096.0, 0.0), vec3(4096.0, 4096.0, 3000.0)));
    w
}

#[test]
fn sinking_and_swimming() {
    let mut c = ctx(pool());
    let mut s = loose(TF_CLASS_SCOUT, 0.0, 0.0, 1500.0);
    idle(&mut s, &mut c, 200);
    assert_eq!(s.water_level, WL_EYES);
    close(s.velocity.z, -48.0, 9);
    run(&mut s, &mut press(0, 450.0, 0.0), &mut c, 200);
    close(s.velocity.x, 320.0, 9);
    close(s.velocity.z, 0.0, 3);

    let mut s = loose(TF_CLASS_SCOUT, 0.0, 0.0, 1500.0);
    idle(&mut s, &mut c, 20);
    run(&mut s, &mut press(IN_JUMP, 0.0, 0.0), &mut c, 5);
    assert_eq!(s.surface_friction, 0.25);
    close(s.velocity.z, 110.5, 9);
}

#[test]
fn water_levels_and_the_splash() {
    let mut c = ctx(pool());
    let mut s = loose(TF_CLASS_SCOUT, 0.0, 0.0, 3200.0);
    idle(&mut s, &mut c, 100);
    assert_eq!(c.water[0], (WL_NOTINWATER, WL_FEET, true));
    for level in [WL_FEET, WL_WAIST, WL_EYES] {
        assert!(c.water.iter().any(|w| w.1 == level));
    }
}

#[test]
fn water_jump_onto_a_ledge() {
    let mut w = floor();
    w.push(water_brush(vec3(-512.0, -512.0, 0.0), vec3(0.0, 512.0, 60.0)));
    w.push(bx([0.0, -512.0, 0.0], [1024.0, 512.0, 64.0]));
    let mut c = ctx(w);
    let mut s = spawn_at(TF_CLASS_SOLDIER, &mut c, -100.0, 0.0, 1.0);
    assert_eq!(s.water_level, WL_WAIST);
    let mut jumped = false;
    tick(&mut s, &mut press(0, 450.0, 0.0), &mut c, 150, |s, _| jumped |= s.water_jump_time > 0.0);
    assert!(jumped && s.origin.x > 24.0 && s.is_on_ground());
    close(s.origin.z, 64.0 + EPS, 6);
}

#[test]
fn noclip_spectator_and_charge() {
    let mut c = ctx(room_brushes(256.0, 256.0, 32.0));
    let mut s = loose(TF_CLASS_SPY, 0.0, 0.0, 100.0);
    s.move_type = MOVETYPE_NOCLIP;
    run(&mut s, &mut press(0, 450.0, 0.0), &mut c, 100);
    assert!(s.origin.x > 400.0);
    close(s.origin.z, 100.0, 9);

    let mut c = ctx(floor());
    let mut s = loose(TF_CLASS_SPY, 0.0, 0.0, 100.0);
    s.move_type = MOVETYPE_OBSERVER;
    s.observer_mode = OBS_MODE_ROAMING;
    run(&mut s, &mut press(0, 450.0, 0.0), &mut c, 300);
    close(s.velocity.x, 960.0 * 0.94, 6);

    let mut w = floor();
    w.push(bx([2000.0, -512.0, 0.0], [2100.0, 512.0, 200.0]));
    let mut c = ctx(w);
    let mut s = spawn(TF_CLASS_DEMOMAN, &mut c);
    s.max_speed = 750.0;
    s.conds |= MOVE_COND_SHIELD_CHARGE;
    s.velocity.x = 300.0;
    let mut cmd = press(IN_JUMP, 0.0, 450.0);
    run(&mut s, &mut cmd, &mut c, 60);
    close(s.velocity.x, 750.0, 6);
    close(s.velocity.y, 0.0, 9);
    assert!(s.is_on_ground());
    run(&mut s, &mut cmd, &mut c, 200);
    assert_eq!(c.charges_ended, 1);
}

#[test]
fn survives_100k_random_commands_in_a_closed_room() {
    let (half, height) = (512.0, 384.0);
    let mut w = room_brushes(half, height, 32.0);
    w.push(bx([100.0, -100.0, 0.0], [200.0, 100.0, 18.0]));
    w.push(bx([-300.0, 100.0, 0.0], [-200.0, 300.0, 60.0]));
    w.push(ramp_brush(-400.0, -150.0, -400.0, -200.0, 0.0, 150.0));
    w.push(bx([200.0, 200.0, 70.0], [400.0, 400.0, 90.0]));
    let mut c = ctx(w);
    let mut seed: u32 = 12345;
    // Math.imul then an unsigned add, as the TypeScript does it.
    let mut rand = move || {
        seed = (f64::from((seed as i32).wrapping_mul(1_664_525)) + 1_013_904_223.0).rem_euclid(4_294_967_296.0) as u32;
        f64::from(seed) / 4_294_967_296.0
    };
    let classes = [TF_CLASS_SCOUT, TF_CLASS_SOLDIER, TF_CLASS_HEAVYWEAPONS];
    let mut s = spawn(TF_CLASS_SCOUT, &mut c);
    let mut cmd = UserCmd::default();
    let round = |x: f64| (x + 0.5).floor();
    for i in 0..100_000 {
        if i % 20_000 == 0 {
            let x = (rand() - 0.5) * 600.0;
            let y = (rand() - 0.5) * 600.0;
            s = spawn_at(classes[(i / 20_000) % 3], &mut c, x, y, 120.0);
        }
        if rand() < 0.15 {
            cmd.forward_move = round(rand() * 2.0 - 1.0) * 450.0;
            cmd.side_move = round(rand() * 2.0 - 1.0) * 450.0;
            cmd.view_angles.x = (rand() - 0.5) * 178.0;
            cmd.view_angles.y = rand() * 360.0 - 180.0;
            let jump = if rand() < 0.3 { IN_JUMP } else { 0 };
            cmd.buttons = jump | if rand() < 0.2 { IN_DUCK } else { 0 };
        }
        if rand() < 0.002 {
            s.velocity.x += (rand() - 0.5) * 3000.0;
            s.velocity.y += (rand() - 0.5) * 3000.0;
            s.velocity.z += rand() * 1500.0;
        }
        c.steps.clear();
        run(&mut s, &mut cmd, &mut c, 1);
        let (o, v) = (s.origin, s.velocity);
        assert!([o.x, o.y, o.z, v.x, v.y, v.z, s.view_offset_z].iter().all(|n| n.is_finite()), "tick {i}");
        let (mins, maxs) = if s.ducked { (VEC_DUCK_HULL_MIN, VEC_DUCK_HULL_MAX) } else { (VEC_HULL_MIN, VEC_HULL_MAX) };
        assert!(
            o.x.abs() <= half - 24.0 + 1e-6
                && o.y.abs() <= half - 24.0 + 1e-6
                && o.z >= -1e-6
                && o.z + maxs.z <= height + 1e-6,
            "left the room at tick {i}: {o:?}"
        );
        let mut tr = TraceResult::default();
        c.world.trace_hull(o, o, mins, maxs, MASK_PLAYERSOLID, None, &mut tr);
        assert!(!tr.start_solid, "stuck in solid at tick {i}: {o:?}");
    }
}

#[test]
fn a_copied_state_replays_the_same() {
    let mut a_ctx = ctx(floor());
    let mut b_ctx = ctx(floor());
    let mut a = spawn(TF_CLASS_SCOUT, &mut a_ctx);
    let mut cmd = press(0, 450.0, 200.0);
    cmd.view_angles.y = 33.0;
    run(&mut a, &mut cmd, &mut a_ctx, 37);
    let mut b = a.clone();
    b_ctx.curtime = a_ctx.curtime;
    let mut cmd2 = cmd;
    for i in 0..200 {
        let buttons = if i % 37 == 0 {
            IN_JUMP
        } else if i % 53 < 20 {
            IN_DUCK
        } else {
            0
        };
        cmd.buttons = buttons;
        cmd2.buttons = buttons;
        run(&mut a, &mut cmd, &mut a_ctx, 1);
        run(&mut b, &mut cmd2, &mut b_ctx, 1);
    }
    assert_eq!(a, b);
}
