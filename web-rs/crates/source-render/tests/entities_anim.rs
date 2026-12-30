//! Animation smoothness (lib/tf2-game/render/entities/anim-smoothing.test.ts): the transitioner, cycle continuity,
//! the view model's parity rules, pose smoothing, gesture ramps, the activity tables and the level of detail.

use source_render::entities::acttables::{PLAYER_ROW_ROLES, player_row, translate_activity, viewmodel_row};
use source_render::entities::animator::*;
use source_render::entities::game::WeaponLook;
use source_render::entities::player_anim_state::*;
use source_render::entities::vm_anim::*;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

const DEG: f64 = std::f64::consts::PI / 180.0;

fn zq(deg: f64) -> [f32; 4] {
    [0.0, 0.0, ((deg * DEG) / 2.0).sin() as f32, ((deg * DEG) / 2.0).cos() as f32]
}

/// A clip turning the one bone from `a0` to `a1` degrees.
fn clip(name: &str, a0: f64, a1: f64, seconds: f64) -> Clip {
    let mut c = Clip { name: name.into(), fps: 30.0, frames: (seconds * 30.0).round() + 1.0, ..Default::default() };
    c.channels.push(Default::default());
    c.channels[0].times = vec![0.0, seconds as f32];
    c.channels[0].rotations = vec![zq(a0), zq(a1)];
    c
}

fn seq(name: &str) -> SequenceDesc {
    SequenceDesc {
        name: name.into(),
        looping: true,
        fps: 30.0,
        frames: 31.0,
        fade_in: Some(0.2),
        fade_out: Some(0.2),
        clips: vec![name.into()],
        ..Default::default()
    }
}

fn rig(seqs: &[(SequenceDesc, f64, f64)], activities: &[(&str, &str)]) -> Arc<AnimSet> {
    let data = AnimData {
        sequences: seqs.iter().map(|s| s.0.clone()).collect(),
        clips: seqs.iter().map(|(s, a0, a1)| clip(&s.name, *a0, *a1, (s.frames - 1.0) / s.fps)).collect(),
        activities: activities
            .iter()
            .map(|(a, s)| ((*a).to_owned(), vec![ActivityEntry { seq: (*s).to_owned(), weight: 1.0 }]))
            .collect::<BTreeMap<_, _>>(),
        ..Default::default()
    };
    Arc::new(AnimSet::new(&["b".to_owned()], &[[0.0; 3]], &[[0.0, 0.0, 0.0, 1.0]], data))
}

/// The bone's Z angle (degrees) after evaluating.
fn angle(a: &mut Animator) -> f64 {
    let mut pos = [[0.0f32; 3]];
    let mut q = [[0.0f32; 4]];
    a.evaluate(&mut pos, &mut q);
    2.0 * f64::from(q[0][2]).atan2(f64::from(q[0][3])) / DEG
}

fn close(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() < within, "{a} is not {b} within {within}");
}

fn statics() -> Arc<AnimSet> {
    rig(&[(seq("A"), 0.0, 0.0), (seq("B"), 90.0, 90.0), (seq("C"), -90.0, -90.0)], &[])
}

fn play(a: &mut Animator, name: &str) {
    assert!(a.play(name, SequenceOptions::default()), "{name}");
}

#[test]
fn fades_along_the_spline_over_the_shorter_fade() {
    assert_eq!(fade_weight(0.0, 0.2), 1.0);
    close(fade_weight(0.1, 0.2), 0.5, 0.005);
    close(fade_weight(0.05, 0.2), 0.84375, 0.005);
    assert_eq!(fade_weight(0.2, 0.2), 0.0);
    assert_eq!(fade_weight(0.1, 0.0), 0.0);
    let with = |fade_in, fade_out, snap| SequenceDesc { fade_in, fade_out, snap, ..seq("x") };
    close(transition_time(&with(None, Some(0.1), false), &with(Some(0.3), None, false), 0.0), 0.1, 1e-9);
    close(transition_time(&seq("x"), &with(Some(0.5), None, false), 0.0), 0.2, 1e-9);
    assert_eq!(transition_time(&seq("x"), &with(None, None, true), 0.0), 0.0);
    assert_eq!(transition_time(&seq("x"), &with(None, None, true), 0.05), 0.05);
}

#[test]
fn the_outgoing_sequence_keeps_playing_and_blends_out() {
    let mut a = Animator::new(rig(&[(seq("A"), 0.0, 0.0), (seq("B"), 90.0, 90.0), (seq("R"), 0.0, 360.0)], &[]));
    play(&mut a, "R");
    a.advance(0.25);
    play(&mut a, "B");
    assert_eq!(a.outgoing.len(), 1);
    let c0 = a.outgoing[0].layer.cycle;
    a.advance(0.1);
    close(a.outgoing[0].layer.cycle, c0 + 0.1, 0.005);
    close(a.outgoing[0].layer.weight, 0.5, 0.005);
    a.advance(0.11);
    assert!(a.outgoing.is_empty());
    close(angle(&mut a), 90.0, 0.005);
}

#[test]
fn blends_a_to_b_continuously() {
    let mut a = Animator::new(statics());
    play(&mut a, "A");
    a.advance(0.1);
    close(angle(&mut a), 0.0, 0.005);
    play(&mut a, "B");
    close(angle(&mut a), 0.0, 1e-4);
    a.advance(0.1);
    close(angle(&mut a), 45.0, 0.05);
    a.advance(0.1);
    close(angle(&mut a), 90.0, 0.005);
}

#[test]
fn a_change_during_a_change_stacks_without_a_pop() {
    let mut a = Animator::new(statics());
    play(&mut a, "A");
    play(&mut a, "B");
    a.advance(0.07);
    let before = angle(&mut a);
    play(&mut a, "C");
    assert_eq!(a.outgoing.len(), 2);
    close(angle(&mut a), before, 5e-4);
    for i in 0..10 {
        play(&mut a, if i % 2 == 1 { "A" } else { "B" });
        a.advance(0.01);
    }
    assert!(a.outgoing.len() <= MAX_OUTGOING);
}

#[test]
fn snap_sequences_cut_unless_a_snap_blend_is_set() {
    let snap = SequenceDesc { snap: true, ..seq("S") };
    let set = rig(&[(seq("A"), 0.0, 0.0), (snap, 90.0, 90.0), (seq("B"), 45.0, 45.0)], &[]);
    let mut a = Animator::new(set.clone());
    for name in ["A", "B", "S"] {
        play(&mut a, name);
    }
    assert!(a.outgoing.is_empty());
    close(angle(&mut a), 90.0, 0.005);
    let mut v = Animator::new(set);
    v.snap_blend = 0.05;
    play(&mut v, "A");
    play(&mut v, "S");
    assert_eq!(v.outgoing.len(), 1);
    assert_eq!(v.outgoing[0].fade_time, 0.05);
    v.play("A", SequenceOptions { fade: false, ..Default::default() });
    assert!(v.outgoing.is_empty());
}

#[test]
fn a_looping_sequence_is_not_restarted_but_parity_restarts_it() {
    let mut a = Animator::new(rig(&[(seq("R"), 0.0, 360.0)], &[("ACT_RUN", "R")]));
    a.set_activity("ACT_RUN", false);
    a.advance(0.4);
    a.set_activity("ACT_RUN", false);
    play(&mut a, "R");
    close(a.main.as_ref().unwrap().cycle, 0.4, 0.005);
    assert!(a.outgoing.is_empty());
    a.restart_main();
    assert_eq!(a.main.as_ref().unwrap().cycle, 0.0);
    assert_eq!(a.outgoing.len(), 1);
    close(a.outgoing[0].layer.cycle, 0.4, 0.005);
    a.restart_main();
    assert_eq!(a.outgoing.len(), 1);
}

#[test]
fn bleeds_off_drift_from_jittered_cycles() {
    let mut a = Animator::new(rig(&[(seq("R"), 0.0, 360.0)], &[]));
    play(&mut a, "R");
    let mut seed: u32 = 7;
    let mut r = move || {
        seed = (u64::from(seed) * 1_664_525 + 1_013_904_223) as u32;
        f64::from(seed) / 4_294_967_296.0
    };
    let (mut server, mut next_snap, mut prev) = (0.0f64, 0.03, 0.0);
    let (mut max_step, mut min_step) = (0.0f64, f64::INFINITY);
    for i in 0..600 {
        let dt = 0.012 + r() * 0.008;
        server += dt;
        if server >= next_snap {
            a.sync_cycle((server + (r() - 0.5) * 0.02) % 1.0);
            next_snap = server + 0.025 + r() * 0.02;
        }
        a.advance(dt * 0.98);
        let cycle = a.main.as_ref().unwrap().cycle;
        let mut step = cycle - prev;
        step -= step.floor();
        prev = cycle;
        if i > 0 {
            max_step = max_step.max(step / dt);
            min_step = min_step.min(step / dt);
        }
        assert!(a.outgoing.is_empty(), "never a restart");
    }
    assert!(min_step > 0.5 && max_step < 1.6, "{min_step} {max_step}");
    let mut err = (server % 1.0) - a.main.as_ref().unwrap().cycle;
    err -= err.round();
    assert!(err.abs() < 0.03);
}

#[test]
fn keeps_advancing_between_updates_and_cross_fades_a_desync() {
    let mut a = Animator::new(rig(&[(seq("R"), 0.0, 360.0)], &[]));
    play(&mut a, "R");
    a.sync_cycle(0.1);
    for _ in 0..30 {
        a.advance(1.0 / 60.0);
    }
    let now = 0.1 + 29.0 / 60.0;
    close(a.main.as_ref().unwrap().cycle, now, 0.005);
    let far = now + 1.0 / 60.0 + CYCLE_SNAP_ERROR + 0.1;
    a.sync_cycle(far);
    a.advance(1.0 / 60.0);
    assert_eq!(a.outgoing.len(), 1);
    close(a.main.as_ref().unwrap().cycle, far, 1e-5);
}

fn weapon(role: &str, own: &[(&str, &str)]) -> WeaponLook {
    WeaponLook {
        role: role.into(),
        vm_activities: own.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect::<HashMap<_, _>>(),
        ..Default::default()
    }
}

/// viewmodel.rs's rule: play when the activity, its counter or the weapon changed.
struct Driver {
    last: Option<(i32, &'static str, i32)>,
    parity_changed: bool,
}

impl Driver {
    fn update(&mut self, a: &mut Animator, act: &'static str, n: i32, def: i32, w: &WeaponLook) -> VmPlayResult {
        self.parity_changed = self.last.is_none_or(|l| l.0 != n);
        if !self.parity_changed && self.last.is_some_and(|l| l.1 == act && l.2 == def) {
            return VmPlayResult::None;
        }
        self.last = Some((n, act, def));
        play_vm_activity(a, act, Some(w), self.parity_changed)
    }
}

fn arms() -> Arc<AnimSet> {
    let s = |name: &str, looping: bool, frames: f64, snap: bool| SequenceDesc { looping, frames, snap, ..seq(name) };
    rig(
        &[
            (s("m_idle", true, 51.0, false), 0.0, 10.0),
            (s("m_spool_up", false, 31.0, true), 10.0, 40.0),
            (s("m_spool_idle", true, 10.0, true), 40.0, 50.0),
            (s("m_fire", true, 18.0, true), 40.0, 60.0),
            (s("m_spool_down", false, 41.0, true), 40.0, 0.0),
            (s("fire", false, 26.0, true), 0.0, 30.0),
        ],
        &[
            ("ACT_PRIMARY_VM_IDLE", "m_idle"),
            ("ACT_PRIMARY_ATTACK_STAND_PREFIRE", "m_spool_up"),
            ("ACT_PRIMARY_VM_SECONDARYATTACK", "m_spool_idle"),
            ("ACT_PRIMARY_VM_PRIMARYATTACK", "m_fire"),
            ("ACT_PRIMARY_ATTACK_STAND_POSTFIRE", "m_spool_down"),
            ("ACT_SECONDARY_VM_PRIMARYATTACK", "fire"),
        ],
    )
}

#[test]
fn translates_through_the_item_table_then_the_role() {
    let minigun = weapon("PRIMARY", &[]);
    assert_eq!(
        vm_activity_candidates("ACT_MP_ATTACK_STAND_PREFIRE", Some(&minigun)),
        ["ACT_PRIMARY_ATTACK_STAND_PREFIRE", "ACT_MP_ATTACK_STAND_PREFIRE"]
    );
    assert_eq!(vm_activity_candidates("ACT_VM_PRIMARYATTACK", Some(&minigun))[0], "ACT_PRIMARY_VM_PRIMARYATTACK");
    let fists = weapon("MELEE", &[("ACT_VM_HITLEFT", "ACT_FISTS_VM_HITLEFT")]);
    assert_eq!(vm_activity_candidates("ACT_VM_HITLEFT", Some(&fists))[0], "ACT_FISTS_VM_HITLEFT");
    assert_eq!(viewmodel_row("SECONDARY", "ACT_RELOAD_START"), Some("ACT_SECONDARY_RELOAD_START"));
}

#[test]
fn wind_up_spin_fire_and_wind_down() {
    let mut anim = Animator::new(arms());
    let mut vm = Driver { last: None, parity_changed: false };
    let minigun = weapon("PRIMARY", &[]);
    let mut counter = 0;
    let mut send = |anim: &mut Animator, vm: &mut Driver, act| {
        counter = (counter + 1) & 255;
        vm.update(anim, act, counter, 15, &minigun)
    };
    let name = |a: &Animator| a.main.as_ref().unwrap().seq.name.clone();
    send(&mut anim, &mut vm, "ACT_VM_IDLE");
    assert_eq!(name(&anim), "m_idle");
    anim.advance(0.3);
    assert_eq!(send(&mut anim, &mut vm, "ACT_MP_ATTACK_STAND_PREFIRE"), VmPlayResult::Change);
    assert_eq!(name(&anim), "m_spool_up");
    assert_eq!(anim.outgoing[0].fade_time, VM_SNAP_BLEND);
    anim.advance(0.75);
    assert_eq!(send(&mut anim, &mut vm, "ACT_VM_SECONDARYATTACK"), VmPlayResult::Change);
    let mut last = anim.main.as_ref().unwrap().cycle;
    let mut total = 0.0;
    for _ in 0..40 {
        anim.advance(0.015);
        assert_eq!(send(&mut anim, &mut vm, "ACT_VM_SECONDARYATTACK"), VmPlayResult::Continue);
        let cycle = anim.main.as_ref().unwrap().cycle;
        let d: f64 = cycle - last;
        total += d - d.floor();
        last = cycle;
    }
    assert_eq!(name(&anim), "m_spool_idle");
    close(total, 0.6 * (30.0 / 9.0), 5e-4);
    assert_eq!(send(&mut anim, &mut vm, "ACT_VM_PRIMARYATTACK"), VmPlayResult::Change);
    anim.advance(0.05);
    let c = anim.main.as_ref().unwrap().cycle;
    anim.advance(0.05);
    assert_eq!(send(&mut anim, &mut vm, "ACT_VM_PRIMARYATTACK"), VmPlayResult::Continue);
    assert!(anim.main.as_ref().unwrap().cycle > c);
    assert!(vm.parity_changed);
    assert_eq!(send(&mut anim, &mut vm, "ACT_MP_ATTACK_STAND_POSTFIRE"), VmPlayResult::Change);
    assert_eq!(name(&anim), "m_spool_down");
}

#[test]
fn a_one_shot_restarts_only_when_the_counter_moves() {
    let mut anim = Animator::new(arms());
    let shotgun = weapon("SECONDARY", &[]);
    let mut vm = Driver { last: None, parity_changed: false };
    vm.update(&mut anim, "ACT_VM_PRIMARYATTACK", 1, 9, &shotgun);
    assert_eq!(anim.main.as_ref().unwrap().seq.name, "fire");
    anim.advance(0.3);
    assert_eq!(vm.update(&mut anim, "ACT_VM_PRIMARYATTACK", 1, 9, &shotgun), VmPlayResult::None);
    assert!(anim.main.as_ref().unwrap().cycle > 0.3);
    assert_eq!(vm.update(&mut anim, "ACT_VM_PRIMARYATTACK", 2, 9, &shotgun), VmPlayResult::Restart);
    assert_eq!(anim.main.as_ref().unwrap().cycle, 0.0);
    assert_eq!(anim.outgoing.len(), 1);
}

#[test]
fn replays_that_re_derive_the_counter_never_restart_a_loop() {
    let mut anim = Animator::new(arms());
    let minigun = weapon("PRIMARY", &[]);
    let mut vm = Driver { last: None, parity_changed: false };
    vm.update(&mut anim, "ACT_VM_IDLE", 10, 15, &minigun);
    anim.advance(0.5);
    let c = anim.main.as_ref().unwrap().cycle;
    for n in [11, 10, 12, 11, 13] {
        assert_eq!(vm.update(&mut anim, "ACT_VM_IDLE", n, 15, &minigun), VmPlayResult::Continue);
    }
    assert_eq!(anim.main.as_ref().unwrap().cycle, c);
    assert!(anim.outgoing.is_empty());
    assert_eq!(play_vm_activity(&mut anim, "ACT_VM_PULLBACK", Some(&minigun), true), VmPlayResult::None);
    assert_eq!(anim.main.as_ref().unwrap().seq.name, "m_idle");
}

fn gesture(a: &mut Animator, slot: usize, name: &str) {
    let seq = a.set().seq(name).cloned().unwrap();
    a.restart_gesture(slot, Some(&seq), name, true, 1.0);
}

fn weight(a: &Animator, slot: usize) -> f64 {
    a.gestures[slot].as_ref().unwrap().layer.weight
}

#[test]
fn gestures_ramp_in_and_out_then_retire() {
    let g = SequenceDesc { looping: false, frames: 61.0, ..seq("G") };
    let mut a = Animator::new(rig(&[(seq("A"), 0.0, 0.0), (g, 90.0, 90.0)], &[]));
    play(&mut a, "A");
    gesture(&mut a, 0, "G");
    assert_eq!(weight(&a, 0), 0.0);
    a.advance(0.1);
    close(weight(&a, 0), 0.5, 0.005);
    close(angle(&mut a), 45.0, 0.5);
    a.advance(0.9);
    assert_eq!(weight(&a, 0), 1.0);
    a.advance(0.9);
    close(weight(&a, 0), 0.5, 0.05);
    a.advance(0.2);
    assert!(a.gestures[0].is_none());
}

#[test]
fn short_gestures_keep_their_ramps_short_and_snaps_start_full() {
    let short = SequenceDesc { looping: false, frames: 10.0, ..seq("Q") };
    let snap = SequenceDesc { looping: false, snap: true, ..seq("P") };
    let mut a = Animator::new(rig(&[(seq("A"), 0.0, 0.0), (short, 30.0, 30.0), (snap, 30.0, 30.0)], &[]));
    play(&mut a, "A");
    gesture(&mut a, 0, "Q");
    let g = a.gestures[0].as_ref().unwrap();
    close(g.fade_in + g.fade_out, GESTURE_RAMP_SHARE * 0.3, 0.005);
    gesture(&mut a, 1, "P");
    assert_eq!(weight(&a, 1), 1.0);
}

#[test]
fn a_gesture_restarted_while_playing_fades_under_the_new_one() {
    let g = SequenceDesc { looping: false, frames: 61.0, ..seq("G") };
    let h = SequenceDesc { looping: false, frames: 61.0, ..seq("H") };
    let mut a = Animator::new(rig(&[(seq("A"), 0.0, 0.0), (g, 60.0, 60.0), (h, -60.0, -60.0)], &[]));
    play(&mut a, "A");
    gesture(&mut a, 0, "G");
    a.advance(0.5);
    let before = angle(&mut a);
    gesture(&mut a, 0, "H");
    close(angle(&mut a), before, 5e-4);
    a.advance(0.25);
    close(angle(&mut a), -60.0, 0.5);
}

#[test]
fn pose_parameters_approach_their_goals() {
    let no = |_: u32| false;
    let yes = |_: &str| true;
    let inp = |vx: f64, time: f64, pitch: f64| PlayerAnimInput {
        time,
        dt: 1.0 / 60.0,
        vx,
        vy: 0.0,
        vz: 0.0,
        on_ground: true,
        ducked: false,
        water_level: 0,
        eye_yaw: 0.0,
        eye_pitch: pitch,
        in_cond: &no,
        suffix: "PRIMARY",
        is_minigun: false,
        is_sniper_rifle: false,
        has_activity: &yes,
    };
    let speed = &mut |_: f64, _: f64| 300.0;
    let mut s = TfPlayerAnimState::default();
    s.update(&inp(0.0, 10.0, 0.0), 0.0, speed);
    assert_eq!(s.move_x, 0.0);
    s.update(&inp(300.0, 10.0 + 1.0 / 60.0, 0.0), 0.0, speed);
    close(s.move_x, MOVE_POSE_RATE / 60.0, 0.005);
    for i in 2..=12 {
        s.update(&inp(300.0, 10.0 + f64::from(i) / 60.0, 0.0), 0.0, speed);
    }
    close(s.move_x, 1.0, 0.005);
    s.update(&inp(0.0, 11.0, 0.0), 0.0, speed);
    close(s.move_x, 1.0 - MOVE_POSE_RATE / 60.0, 0.005);
    let mut p = TfPlayerAnimState::default();
    p.update(&inp(0.0, 10.0, 0.0), 0.0, speed);
    p.update(&inp(0.0, 10.0, 60.0), 0.0, speed);
    close(p.body_pitch, -AIM_POSE_RATE / 60.0, 0.005);
    for _ in 0..10 {
        p.update(&inp(0.0, 10.0, 60.0), 0.0, speed);
    }
    close(p.body_pitch, -60.0, 0.005);
}

#[test]
fn each_role_translates_through_its_own_table() {
    for (base, role, want) in [
        ("ACT_MP_STAND_IDLE", "PRIMARY", "ACT_MP_STAND_PRIMARY"),
        ("ACT_MP_DEPLOYED_IDLE", "PRIMARY", "ACT_MP_DEPLOYED_IDLE"),
        ("ACT_MP_RUN", "SECONDARY", "ACT_MP_RUN_SECONDARY"),
        ("ACT_MP_ATTACK_STAND_PRIMARYFIRE", "MELEE", "ACT_MP_ATTACK_STAND_MELEE"),
        ("ACT_MP_ATTACK_STAND_SECONDARYFIRE", "MELEE", "ACT_MP_ATTACK_STAND_MELEE_SECONDARY"),
        ("ACT_MP_JUMP_START", "PDA", "ACT_MP_JUMP_START_PDA"),
        ("ACT_MP_ATTACK_CROUCH_GRENADE", "BUILDING", "ACT_MP_ATTACK_STAND_GRENADE_BUILDING"),
        ("ACT_MP_DEPLOYED_IDLE", "ITEM1", "ACT_MP_DEPLOYED_IDLE_ITEM1"),
        ("ACT_MP_STAND_IDLE", "ITEM2", "ACT_MP_STAND_ITEM2"),
        ("ACT_MP_RUN", "MELEE_ALLCLASS", "ACT_MP_RUN_MELEE_ALLCLASS"),
        ("ACT_MP_ATTACK_STAND_SECONDARYFIRE", "MELEE_ALLCLASS", "ACT_MP_ATTACK_STAND_MELEE_SECONDARY"),
        ("ACT_MP_DOUBLEJUMP_CROUCH", "MELEE_ALLCLASS", "ACT_MP_DOUBLEJUMP_CROUCH_MELEE"),
        ("ACT_MP_STAND_IDLE", "SECONDARY2", "ACT_MP_STAND_SECONDARY2"),
        ("ACT_MP_STAND_IDLE", "PRIMARY2", "ACT_MP_STAND_PRIMARY"),
        ("ACT_MP_ATTACK_STAND_PREFIRE", "PRIMARY", "ACT_MP_ATTACK_STAND_PREFIRE"),
        ("ACT_MP_STAND_IDLE", "HEAD", "ACT_MP_STAND_PRIMARY"),
        ("ACT_MP_STAND_IDLE", "", "ACT_MP_STAND_IDLE"),
    ] {
        assert_eq!(translate_activity(base, role), want, "{role} {base}");
    }
    assert_eq!(PLAYER_ROW_ROLES.len(), 12);
    for role in PLAYER_ROW_ROLES {
        assert!(player_row(role, "ACT_MP_STAND_IDLE").is_some(), "{role}");
    }
}

#[test]
fn the_level_of_detail_trims_transitions_and_skips_off_screen() {
    assert_eq!(anim_lod(100.0, true), ANIM_LOD_FULL);
    assert_eq!(anim_lod(ANIM_LOD_REDUCED_DISTANCE + 1.0, true), ANIM_LOD_REDUCED);
    assert_eq!(anim_lod(5000.0, true), ANIM_LOD_MINIMAL);
    assert_eq!(anim_lod(10.0, false), ANIM_LOD_HIDDEN);
    let mut a = Animator::new(statics());
    play(&mut a, "A");
    a.lod = ANIM_LOD_REDUCED;
    play(&mut a, "B");
    play(&mut a, "C");
    assert_eq!(a.outgoing.len(), 1);
    a.lod = ANIM_LOD_MINIMAL;
    play(&mut a, "A");
    assert!(a.outgoing.is_empty());
    a.lod = ANIM_LOD_HIDDEN;
    let mut pos = [[0.0f32; 3]];
    let mut q = [[1.0f32, 2.0, 3.0, 4.0]];
    a.evaluate(&mut pos, &mut q);
    assert_eq!(q, [[1.0, 2.0, 3.0, 4.0]]);
}
