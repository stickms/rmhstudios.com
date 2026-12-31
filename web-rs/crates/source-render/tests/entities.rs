//! The entity renderer (entities.test.ts): player animation state, blend grids, delta layers, the small rules, and a
//! few frames of the whole renderer onto a `gl::Scene` with a hand-made game.

use source_formats::math::{Vec3, vec3};
use source_formats::model::{Bone, Mesh, Model};
use source_render::entities::animator::*;
use source_render::entities::common::{EntityState, NetValue};
use source_render::entities::game::{GameData, WeaponLook};
use source_render::entities::gl_draw::GlEntities;
use source_render::entities::math::{quat_axis, quat_mul};
use source_render::entities::model_asset::ModelAsset;
use source_render::entities::objects::projectile_trail;
use source_render::entities::player_anim_state::*;
use source_render::entities::player_renderer::*;
use source_render::entities::renderer::{EntityRenderer, FrameInfo};
use source_render::entities::viewmodel::{BobState, ViewModelInput};
use source_render::particles::*;
use source_sim::events::{EffectEvent, EffectKind};
use std::collections::HashMap;

fn close(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() < within, "{a} is not {b} within {within}");
}

struct In {
    time: f64,
    v: [f64; 3],
    ground: bool,
    ducked: bool,
    water: i32,
    yaw: f64,
    minigun: bool,
    sniper: bool,
    suffix: &'static str,
    conds: &'static [u32],
    has: bool,
}

impl Default for In {
    fn default() -> Self {
        In {
            time: 10.0,
            v: [0.0; 3],
            ground: true,
            ducked: false,
            water: 0,
            yaw: 0.0,
            minigun: false,
            sniper: false,
            suffix: "PRIMARY",
            conds: &[],
            has: true,
        }
    }
}

fn with<R>(i: In, f: impl FnOnce(&PlayerAnimInput) -> R) -> R {
    let cond = |c: u32| i.conds.contains(&c);
    let has = |_: &str| i.has;
    f(&PlayerAnimInput {
        time: i.time,
        dt: 1.0 / 60.0,
        vx: i.v[0],
        vy: i.v[1],
        vz: i.v[2],
        on_ground: i.ground,
        ducked: i.ducked,
        water_level: i.water,
        eye_yaw: i.yaw,
        eye_pitch: 0.0,
        in_cond: &cond,
        suffix: i.suffix,
        is_minigun: i.minigun,
        is_sniper_rifle: i.sniper,
        has_activity: &has,
    })
}

const AIMING: &[u32] = &[0];
const ZOOMED: &[u32] = &[1];

fn main(s: &mut TfPlayerAnimState, i: In) -> &'static str {
    with(i, |i| s.calc_main_activity(i))
}

fn event(s: &mut TfPlayerAnimState, e: i32, i: In) {
    with(i, |i| s.do_animation_event(e, i));
}

fn activities(s: &TfPlayerAnimState) -> Vec<&str> {
    s.gestures.iter().map(|g| g.activity.as_str()).collect()
}

#[test]
fn stands_runs_and_crouches() {
    let mut s = TfPlayerAnimState::default();
    assert_eq!(main(&mut s, In::default()), "ACT_MP_STAND_IDLE");
    assert_eq!(main(&mut s, In { v: [300.0, 0.0, 0.0], ..Default::default() }), "ACT_MP_RUN");
    assert_eq!(main(&mut s, In { v: [0.4, 0.0, 0.0], ..Default::default() }), "ACT_MP_STAND_IDLE");
    assert_eq!(main(&mut s, In { ducked: true, ..Default::default() }), "ACT_MP_CROUCH_IDLE");
    assert_eq!(main(&mut s, In { ducked: true, v: [0.0, 100.0, 0.0], ..Default::default() }), "ACT_MP_CROUCHWALK");
}

#[test]
fn jumps_floats_and_lands() {
    let mut s = TfPlayerAnimState::default();
    event(&mut s, PLAYERANIMEVENT_JUMP, In::default());
    assert!(s.restart_main);
    let air = |time, vz| In { time, ground: false, v: [0.0, 0.0, vz], ..Default::default() };
    assert_eq!(main(&mut s, air(10.1, 200.0)), "ACT_MP_JUMP_START");
    assert_eq!(main(&mut s, air(10.6, -100.0)), "ACT_MP_JUMP_FLOAT");
    let mut early = TfPlayerAnimState::default();
    event(&mut early, PLAYERANIMEVENT_JUMP, In::default());
    assert_eq!(main(&mut early, In { time: 10.1, ..Default::default() }), "ACT_MP_JUMP_START");
    s.gestures.clear();
    assert_eq!(main(&mut s, In { time: 11.0, ..Default::default() }), "ACT_MP_STAND_IDLE");
    assert_eq!(activities(&s), ["ACT_MP_JUMP_LAND_PRIMARY"]);
}

#[test]
fn airwalks_when_launched() {
    let mut s = TfPlayerAnimState::default();
    let air = |vz| In { ground: false, v: [0.0, 0.0, vz], ..Default::default() };
    assert_eq!(main(&mut s, air(600.0)), "ACT_MP_AIRWALK");
    assert_eq!(main(&mut s, air(-200.0)), "ACT_MP_AIRWALK");
    assert_eq!(main(&mut s, In::default()), "ACT_MP_STAND_IDLE");
    assert_eq!(activities(&s)[0], "ACT_MP_JUMP_LAND_PRIMARY");
    let heavy = In { minigun: true, conds: AIMING, ..air(600.0) };
    assert_eq!(main(&mut s, heavy), "ACT_MP_DEPLOYED_IDLE");
}

#[test]
fn swims_deploys_and_holds_the_sniper_deploy() {
    let mut s = TfPlayerAnimState::default();
    let walk = [100.0, 0.0, 0.0];
    let gun = || In { minigun: true, conds: AIMING, ..Default::default() };
    assert_eq!(main(&mut s, In { water: 2, ground: false, ..Default::default() }), "ACT_MP_SWIM");
    assert_eq!(main(&mut s, In { water: 2, ..gun() }), "ACT_MP_SWIM_DEPLOYED");
    assert_eq!(main(&mut s, In { v: walk, ..gun() }), "ACT_MP_DEPLOYED");
    assert_eq!(main(&mut s, In { v: walk, ducked: true, ..gun() }), "ACT_MP_CROUCHWALK");
    let mut s = TfPlayerAnimState::default();
    event(&mut s, PLAYERANIMEVENT_ATTACK_PRIMARY, In { sniper: true, conds: ZOOMED, ..Default::default() });
    assert_eq!(activities(&s), ["ACT_MP_ATTACK_STAND_PRIMARY_DEPLOYED"]);
    assert_eq!(main(&mut s, In { time: 11.0, ..Default::default() }), "ACT_MP_DEPLOYED_IDLE");
    assert_eq!(main(&mut s, In { time: 13.0, ..Default::default() }), "ACT_MP_STAND_IDLE");
}

#[test]
fn gestures_follow_the_stance_and_weapon() {
    let mut s = TfPlayerAnimState::default();
    event(&mut s, PLAYERANIMEVENT_ATTACK_PRIMARY, In { ducked: true, ..Default::default() });
    event(&mut s, PLAYERANIMEVENT_RELOAD, In { suffix: "SECONDARY", ..Default::default() });
    assert_eq!(activities(&s), ["ACT_MP_ATTACK_CROUCH_PRIMARY", "ACT_MP_RELOAD_STAND_SECONDARY"]);
    let mut t = TfPlayerAnimState::default();
    event(&mut t, PLAYERANIMEVENT_ATTACK_PRIMARY, In { has: false, ..Default::default() });
    assert_eq!(activities(&t), ["ACT_MP_ATTACK_STAND_PRIMARYFIRE"]);
}

#[test]
fn move_blend_and_feet() {
    let mut s = TfPlayerAnimState::default();
    let moved = |s: &mut TfPlayerAnimState, v: [f64; 3], speed: f64| {
        with(In { v, ..Default::default() }, |i| s.compute_move_yaw(i, 0.0, &mut |_, _| speed));
        (s.move_x, s.move_y)
    };
    let m = moved(&mut s, [400.0, 0.0, 0.0], 400.0);
    close(m.0, 1.0, 0.005);
    close(m.1, 0.0, 0.005);
    let m = moved(&mut s, [0.0, 200.0, 0.0], 400.0);
    close(m.0, 0.0, 0.005);
    close(m.1, -0.5, 0.005);
    let m = moved(&mut s, [300.0, -300.0, 0.0], 1000.0);
    close(m.0.abs().max(m.1.abs()), 300f64.hypot(300.0) / 1000.0, 0.005);
    assert_eq!(moved(&mut s, [0.0; 3], 400.0), (0.0, 0.0));

    let mut s = TfPlayerAnimState::default();
    let aim = |s: &mut TfPlayerAnimState, yaw, time, vx| {
        with(In { yaw, time, v: [vx, 0.0, 0.0], ..Default::default() }, |i| s.compute_aim_yaw(i));
    };
    aim(&mut s, 0.0, 10.0, 0.0);
    aim(&mut s, 30.0, 10.1, 0.0);
    close(s.current_feet_yaw, 0.0, 0.005);
    close(s.body_yaw, -30.0, 0.005);
    for i in 0..120 {
        aim(&mut s, 80.0, 10.2 + f64::from(i) / 60.0, 0.0);
    }
    close(s.current_feet_yaw, 45.0, 0.005);
    close(s.body_yaw, -35.0, 0.005);
    for i in 0..60 {
        aim(&mut s, 80.0, 13.0 + f64::from(i) / 60.0, 100.0);
    }
    close(s.body_yaw, 0.0, 0.005);
    close(converge_yaw(170.0, 720.0, 0.01, -170.0), -177.2, 5e-4);
    assert_eq!(converge_yaw(10.0, 720.0, 1.0, 0.0), 10.0);
}

fn pose_params() -> Vec<PoseParamDesc> {
    let p = |name: &str, start, end, loop_| PoseParamDesc { name: name.into(), start, end, loop_ };
    vec![p("body_yaw", -45.0, 45.0, 360.0), p("body_pitch", -45.0, 90.0, 360.0), p("move_x", -1.0, 1.0, 0.0)]
}

fn grid() -> SeqBlend {
    let some = |v: &[f64]| v.iter().map(|v| Some(*v)).collect::<Vec<_>>();
    SeqBlend {
        groupsize: some(&[3.0, 4.0]),
        params: vec![Some("body_yaw".into()), Some("body_pitch".into())],
        start: some(&[45.0, 90.0]),
        end: some(&[-45.0, -45.0]),
        pose_keys: Some(vec![some(&[45.0, 0.0, -45.0]), some(&[90.0, 45.0, 0.0, -45.0])]),
    }
}

#[test]
fn local_pose_parameters_and_cells() {
    let pose = pose_params();
    let at = |p: usize, v, blend: &SeqBlend, axis| local_pose_parameter(Some(&pose[p]), v, blend, axis);
    for (got, index, setting) in [
        (at(0, 30.0, &grid(), 0), 0, 1.0 / 3.0),
        (at(0, -30.0, &grid(), 0), 1, 2.0 / 3.0),
        (at(1, 0.0, &grid(), 1), 1, 1.0),
    ] {
        assert_eq!(got.0, index);
        close(got.1, setting, 5e-6);
    }
    let linear = SeqBlend {
        groupsize: vec![Some(3.0), Some(3.0)],
        params: vec![Some("move_x".into())],
        start: vec![Some(-1.0)],
        end: vec![Some(1.0)],
        pose_keys: None,
    };
    assert_eq!(at(2, 0.5, &linear, 0), (1, 0.5));
    assert_eq!(at(2, 1.0, &linear, 0), (1, 1.0));
    assert_eq!(at(2, -2.0, &linear, 0), (0, 0.0));

    let set = AnimSet::new(&[], &[], &[], AnimData { pose_parameters: pose.clone(), ..Default::default() });
    let seq = SequenceDesc {
        name: "aim".into(),
        clips: (0..12).map(|i| format!("aim@{i}")).collect(),
        blend: Some(grid()),
        ..Default::default()
    };
    let (n, cells) = seq_cells(&set, &seq, &[-30.0, 20.0, 0.0]);
    assert_eq!(n, 4);
    close(cells.iter().map(|c| c.1).sum(), 1.0, 0.005);
    assert_eq!(cells.map(|c| c.0), ["aim@4", "aim@5", "aim@7", "aim@8"]);
    close(cells[1].1, (2.0 / 3.0) * (1.0 - 25.0 / 45.0), 5e-6);

    assert_eq!(clamp_pose_value(&pose[0], 400.0), 40.0);
    assert_eq!(clamp_pose_value(&pose[0], -100.0), -45.0);
    assert_eq!(clamp_pose_value(&pose[2], 3.0), 1.0);
}

fn turn(axis: [f64; 3], deg: f64) -> [f64; 4] {
    quat_axis(axis, deg.to_radians())
}
fn narrow(q: [f64; 4]) -> [f32; 4] {
    q.map(|v| v as f32)
}
fn apart(a: [f32; 4], b: [f64; 4]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(a, b)| f64::from(*a) * b).sum();
    2.0 * dot.abs().min(1.0).acos()
}

#[test]
fn delta_layers() {
    let (x, y, z) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
    let (base, d) = (turn(z, 40.0), turn(x, 60.0));
    let post = quat_ma(narrow(base), 0.5, narrow(d));
    assert!(apart(post, quat_mul(base, turn(x, 30.0))) < 1e-3);
    let pre = quat_sm(0.5, narrow(d), narrow(base));
    assert!(apart(pre, quat_mul(turn(x, 30.0), base)) < 1e-3);

    let names = ["a".to_owned(), "b".to_owned()];
    let data = AnimData { weightlists: vec![[("b".to_owned(), 0.0)].into()], ..Default::default() };
    let set = AnimSet::new(&names, &[[0.0, 1.0, 0.0], [0.0, 2.0, 0.0]], &[[0.0, 0.0, 0.0, 1.0]; 2], data);
    let (mut pos, mut quat) = (set.rest_pos.clone(), set.rest_quat.clone());
    let dq = narrow(turn(y, 90.0));
    let delta = SequenceDesc { delta: true, post: true, weightlist: Some(0.0), ..Default::default() };
    PoseBlender::slerp_bones(&set, &mut pos, &mut quat, &delta, &[[1.0, 0.0, 0.0]; 2], &[dq; 2], 0.5);
    assert_eq!(pos, [[0.5, 1.0, 0.0], [0.0, 2.0, 0.0]]);
    assert!(apart(quat[0], turn(y, 45.0)) < 1e-3);
    assert_eq!(quat[1], [0.0, 0.0, 0.0, 1.0]);
    let (mut pos, mut quat) = (set.rest_pos.clone(), set.rest_quat.clone());
    let absolute = SequenceDesc::default();
    PoseBlender::slerp_bones(&set, &mut pos, &mut quat, &absolute, &[[2.0, 1.0, 0.0], [0.0; 3]], &[dq; 2], 0.25);
    close(pos[0][0].into(), 0.5, 0.005);
    assert!(apart(quat[1], turn(y, 22.5)) < 1e-3);
}

#[test]
fn autolayers_ramp_and_pose_layers_weigh() {
    let named = |n: &str| PoseParamDesc { name: n.into(), start: 0.0, end: 1.0, loop_: 0.0 };
    let set = |n| AnimSet::new(&[], &[], &[], AnimData { pose_parameters: vec![named(n)], ..Default::default() });
    let layer = |flags: u32, pose: Option<&str>, start, peak, tail, end| SeqLayer {
        seq: "x".into(),
        flags: flags.into(),
        pose: pose.map(Into::into),
        start,
        peak,
        tail,
        end,
    };
    let move_x = set("move_x");
    let run = layer(STUDIO_AL_POSE | STUDIO_AL_SPLINE, Some("move_x"), -0.8, -0.2, 1.0, 2.0);
    let w = |v: f32| autolayer_weight(&run, 0.3, 1.0, &move_x, &[v]).map(|r| r.1);
    close(w(1.0).unwrap(), 1.0, 0.005);
    close(w(-0.5).unwrap(), 0.5, 0.005);
    assert_eq!(w(-0.9), None);
    let r = autolayer_weight(&layer(0, None, 0.0, 0.2, 1.0, 1.0), 0.1, 0.8, &move_x, &[0.0]).unwrap();
    close(r.1, 0.4, 0.005);
    close(r.0, 0.1, 0.005);
    let always = layer(0, None, 0.0, 0.0, 0.0, 0.0);
    assert_eq!(autolayer_weight(&always, 0.7, 1.0, &move_x, &[0.0]), Some((0.7, 1.0)));
    let crouching = set("move_blend_crouch");
    let crouch = layer(STUDIO_AL_POSE, Some("move_blend_crouch"), 0.0, 0.0, 1.0, 0.0);
    let at = |w, v| autolayer_weight(&crouch, 0.4, w, &crouching, &[v]);
    assert_eq!(at(1.0, 0.0), None);
    close(at(1.0, 0.25).unwrap().1, 0.25, 0.005);
    assert_eq!(at(0.5, 1.0), Some((0.4, 0.5)));
}

#[test]
fn small_rules() {
    let mut b = BobState::default();
    let mut t = 0.0;
    while t < 2.0 {
        b.calc(0.0, t);
        t += 1.0 / 60.0;
    }
    assert_eq!(b.vertical_bob, 0.0);
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    while t < 6.0 {
        b.calc(320.0, t);
        (low, high) = (low.min(b.vertical_bob), high.max(b.vertical_bob));
        t += 1.0 / 60.0;
    }
    assert!(high <= 4.0 && low >= -7.0 && high - low > 1.0);
    let (mut o, mut a) = (Vec3::default(), Vec3::default());
    b.apply(&mut o, &mut a);
    close(a.z, b.vertical_bob * 0.5, 1e-9);

    for (surface, system) in [
        ("metal", "impact_metal"),
        ("wood_crate", "impact_wood"),
        ("dirt", "impact_dirt"),
        ("concrete", "impact_concrete"),
    ] {
        assert_eq!(impact_system_for(Some(surface)), system);
    }
    assert_eq!(impact_system_for(None), "impact_concrete");
    let trail = |m: &str, team, crit| projectile_trail(&format!("models/weapons/w_models/{m}.mdl"), team, crit);
    assert_eq!(trail("w_rocket", 2, false).unwrap(), "rockettrail");
    assert_eq!(trail("w_rocket", 3, true).unwrap(), "critical_rocket_blue");
    assert_eq!(trail("w_stickybomb", 2, false).unwrap(), "stickybombtrail_red");
    assert_eq!(trail("w_grenade_grenadelauncher", 3, true).unwrap(), "critical_pipe_blue");
    assert_eq!(trail("w_syringe_proj", 2, false).unwrap(), "nailtrails_medic_red");
    assert_eq!(projectile_trail("models/props/whatever.mdl", 2, false), None);

    let kill = |custom_kill, damage_type| DeathNotice { custom_kill, damage_type, ..Default::default() };
    let ground = |k, d| tf2_death_sequence(&kill(k, d), true);
    assert_eq!(ground(TF_DMG_CUSTOM_HEADSHOT, 0), Some("primary_death_headshot"));
    assert_eq!(ground(TF_DMG_CUSTOM_DECAPITATION, 0), Some("primary_death_headshot"));
    assert_eq!(ground(TF_DMG_CUSTOM_BACKSTAB, 0), Some("primary_death_backstab"));
    assert_eq!(ground(TF_DMG_CUSTOM_BURNING, 0), Some("primary_death_burning"));
    assert_eq!(ground(0, 1 << 3), Some("primary_death_burning"));
    assert_eq!(ground(0, 1 << 6), None);
    assert_eq!(ground(0, 0), None);
    assert_eq!(tf2_death_sequence(&kill(TF_DMG_CUSTOM_HEADSHOT, 0), false), None);
    assert_eq!(class_short_name("models/player/heavy.mdl"), "heavy");
}

// --- the whole renderer --------------------------------------------------------------

struct Game;

impl GameData for Game {
    fn class_model(&self, cls: i32) -> Option<String> {
        (cls == 1).then(|| "models/player/scout.mdl".to_owned())
    }
    fn hands_model(&self, cls: i32) -> Option<String> {
        (cls == 1).then(|| "models/weapons/c_models/c_scout_arms.mdl".to_owned())
    }
    fn weapon_look(&self, defindex: i32, _cls: i32) -> Option<WeaponLook> {
        (defindex == 13).then(|| WeaponLook {
            defindex,
            role: "PRIMARY".into(),
            world_model: Some("models/weapons/c_models/c_scattergun.mdl".into()),
            view_model: Some("models/weapons/c_models/c_scattergun.mdl".into()),
            attach_to_hands: true,
            ..Default::default()
        })
    }
    fn class_weapon(&self, _cls: i32, _slot: usize) -> Option<i32> {
        Some(13)
    }
    fn vm_activity_name(&self, _id: i32) -> Option<String> {
        Some("ACT_VM_IDLE".into())
    }
}

#[derive(Default)]
struct Sim {
    points: HashMap<usize, ControlPoint>,
    age: f64,
    stopped: bool,
}

impl ParticleSim for Sim {
    fn point(&mut self, index: usize) -> &mut ControlPoint {
        self.points.entry(index).or_default()
    }
    fn schema(&self, _key: &str) -> Option<&str> {
        None
    }
    fn advance(&mut self, dt: f64) {
        self.age += dt;
    }
    fn stop_emission(&mut self) {
        self.stopped = true;
    }
    fn live_particles(&self) -> usize {
        usize::from(!self.stopped && self.age < 1.0)
    }
    fn emitters_finished(&self) -> bool {
        self.age > 1.0
    }
    fn reset(&mut self) {
        *self = Sim::default();
    }
}

struct Source;

impl ParticleSource for Source {
    type Sim = Sim;
    fn create(&mut self, _system: &str) -> Loaded<Sim> {
        Loaded::Ready(Sim::default())
    }
}

fn model(skinned: bool) -> Model {
    let mesh = Mesh {
        material: Some(0),
        positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        joints: if skinned { vec![[0; 4]; 3] } else { Vec::new() },
        weights: if skinned { vec![[1.0, 0.0, 0.0, 0.0]; 3] } else { Vec::new() },
        indices: vec![0, 1, 2],
        ..Default::default()
    };
    let bone = Bone { name: "root".into(), rotation: [0.0, 0.0, 0.0, 1.0], ..Default::default() };
    let bones = if skinned { vec![bone] } else { Vec::new() };
    Model { bones, meshes: vec![mesh], materials: vec![Default::default()], skinned, ..Default::default() }
}

fn state(id: i32, kind: &str, fields: &[(&str, f64)], model: Option<&str>) -> EntityState {
    let mut fields: HashMap<String, NetValue> =
        fields.iter().map(|(k, v)| ((*k).to_owned(), NetValue::Number(*v))).collect();
    if let Some(m) = model {
        fields.insert("model".into(), NetValue::Text(m.to_owned()));
    }
    EntityState { id, kind: kind.into(), fields, origin: None, angles: None }
}

fn states(life: f64) -> Vec<EntityState> {
    let rocket = "models/weapons/w_models/w_rocket.mdl";
    vec![
        state(
            1,
            "player",
            &[
                ("cls", 1.0),
                ("team", 2.0),
                ("lifeState", life),
                ("activeWeapon", 13.0),
                ("onGround", 1.0),
                ("cond0", (1 << 22) as f64),
            ],
            None,
        ),
        state(2, "projectile", &[("team", 2.0), ("ox", 100.0)], Some(rocket)),
        state(
            3,
            "sentrygun",
            &[("team", 3.0), ("health", 20.0), ("maxHealth", 150.0)],
            Some("models/buildables/sentry1.mdl"),
        ),
        state(4, "flag", &[("team", 3.0), ("status", 1.0), ("carrier", 1.0)], None),
    ]
}

#[test]
fn a_few_frames_of_a_match_reach_the_scene() {
    let data = Game;
    let mut r = EntityRenderer::new(Some(Source));
    let mut scene = gl::Scene::new();
    let stage = scene.add(None, gl::Node::group());
    let view = scene.add(None, gl::Node::group());
    let mut drawn = GlEntities::new(stage, view, "/assets/tf2/");
    let files = source_formats::fs::MemorySource::default();
    let frame = |time| FrameInfo { time, dt: 0.02, local_player: 9, local_team: 2, ..Default::default() };
    let hands = ViewModelInput { cls: 1, team: 2, defindex: 13, visible: true, ..Default::default() };
    for i in 0..60 {
        let life = if i < 30 { 0.0 } else { 2.0 };
        if i == 30 {
            r.death(&DeathNotice { victim: 1, attacker: 9, ..Default::default() }, &data);
        }
        r.frame(frame(f64::from(i) * 0.02), states(life), Some(&hands), &data, None);
        for path in r.models.take_wanted() {
            let skinned = !path.contains("w_rocket");
            r.models.insert(&path, Some(ModelAsset::new(&path, model(skinned))));
        }
        drawn.begin();
        r.draw(&mut drawn.painter(&mut scene, &files));
        drawn.end(&mut scene);
        if i == 20 {
            assert_eq!(r.count(), 4);
            assert!(r.effects.is_looping("trail:2"));
            assert!(r.effects.is_looping("burn:1"));
            assert!(r.effects.is_looping("smoke:3"));
            assert!(r.effects.is_looping("flag:4"));
            assert!(r.attachment(1, "").is_some());
            assert!(r.view_model.instance().is_some());
        }
    }
    assert!(!r.effects.is_looping("burn:1"), "the dead do not burn");
    let (on_stage, in_view) = (scene.all(stage).len(), scene.all(view).len());
    assert!(on_stage > 3 && in_view > 1, "{on_stage} {in_view}");
    r.effect(&EffectEvent { kind: EffectKind::Impact, normal: Some(vec3(0.0, 0.0, 1.0)), ..Default::default() });
    r.effect(&EffectEvent { kind: EffectKind::Tracer, end: Some(vec3(500.0, 0.0, 0.0)), ..Default::default() });
    assert_eq!((r.effects.decals().len(), r.effects.tracer_count()), (1, 1));
    r.frame(frame(2.0), Vec::new(), None, &data, None);
    assert_eq!(r.count(), 0);
    assert!(!r.effects.is_looping("trail:2"));
}
