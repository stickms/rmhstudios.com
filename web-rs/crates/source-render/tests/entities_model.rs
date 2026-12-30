//! A model animated by an anim pack (model-asset.test.ts) and ragdolls (ragdoll.test.ts), on models made by hand.

use source_formats::math::{Vec3, vec3};
use source_formats::model::{ActivityChoice, Bone, Channel, Clip, Hitbox, HitboxSet, Mesh, Model, SequenceDesc};
use source_render::entities::animator::SequenceOptions;
use source_render::entities::common::{TraceResult, World};
use source_render::entities::loadout_models::{ItemInstance, LoadoutPart};
use source_render::entities::math::{SOURCE_UNIT, position, quat_between, quat_from_mat, three_to_src};
use source_render::entities::model_asset::ModelAsset;
use source_render::entities::model_instance::ModelInstance;
use source_render::entities::ragdoll::*;
use source_render::lighting::AmbientCube;
use source_render::matrix::Mat4;
use std::sync::Arc;

fn box_mesh(half: [f32; 3], joint: impl Fn(usize) -> u16) -> Mesh {
    let mut m = Mesh::default();
    for i in 0..8 {
        let at = |a: usize| if i & (1 << a) != 0 { half[a] } else { -half[a] };
        m.positions.push([at(0), at(1), at(2)]);
        m.joints.push([joint(i), 0, 0, 0]);
        m.weights.push([1.0, 0.0, 0.0, 0.0]);
    }
    m
}

fn bone(name: &str, parent: Option<usize>, translation: [f32; 3], rotation: [f32; 4]) -> Bone {
    Bone { name: name.into(), parent, translation, rotation }
}

const BIND_ROOT: [f32; 4] = [0.707_106_6, 0.0, 0.0, 0.707_106_9];
const IDLE_ROOT: [f32; 4] = [0.0, -0.707_113_86, 0.0, 0.707_113_86];
const IDLE_BLADE: [f32; 4] = [-0.438_581_5, 0.321_237_83, -0.326_456_5, 0.773_247_5];
const IDLE_BLADE_POS: [f32; 3] = [0.373_260_95, -0.087_510_936, 0.094_877_93];

/// The CS:GO knife view model reduced to its root and blade bones, with its pack's idle and a hull of no size.
fn knife(clip_frame: Option<[f64; 9]>) -> Model {
    let mut m = Model {
        bones: vec![
            bone("v_weapon", None, [0.0; 3], BIND_ROOT),
            bone("v_weaponknife", Some(0), [0.0; 3], [0.0, 0.0, 0.0, 1.0]),
        ],
        meshes: vec![box_mesh([0.01, 0.1, 0.01], |_| 1)],
        skinned: true,
        ..Default::default()
    };
    (m.source.hull_min, m.source.hull_max) = (Some(Vec3::default()), Some(Vec3::default()));
    m.source.clip_frame = clip_frame;
    m.sequences = vec![SequenceDesc {
        name: "idle1".into(),
        fps: 30.0,
        frames: 61.0,
        clips: vec!["idle1".into()],
        activity: Some("ACT_VM_IDLE".into()),
        ..Default::default()
    }];
    m.activities.insert("ACT_VM_IDLE".into(), vec![ActivityChoice { seq: "idle1".into(), weight: 1.0 }]);
    let turn = |bone, q| Channel { bone, times: vec![0.0], rotations: vec![q], ..Default::default() };
    m.clips = vec![Clip {
        name: "idle1".into(),
        fps: 30.0,
        frames: 61.0,
        channels: vec![
            turn(0, IDLE_ROOT),
            turn(1, IDLE_BLADE),
            Channel { bone: 1, times: vec![0.0], translations: vec![IDLE_BLADE_POS], ..Default::default() },
        ],
        ..Default::default()
    }];
    m
}

#[test]
fn takes_its_sequences_from_the_pack() {
    let asset = ModelAsset::new("knife", knife(None));
    let anim = asset.anim.as_ref().unwrap();
    assert_eq!(anim.sequences.len(), 1);
    let clip = &anim.clips["idle1"];
    assert_eq!(clip.rot.iter().flatten().count(), 2);
    assert_eq!(clip.pos.iter().flatten().count(), 1);
}

#[test]
fn a_hull_of_no_size_leaves_the_default_frame_and_the_knife_before_the_eye() {
    let asset = Arc::new(ModelAsset::new("knife", knife(None)));
    assert_eq!(asset.frame, Mat4::IDENTITY);
    let mut inst = ModelInstance::new(asset, true);
    let a = inst.animator.as_mut().unwrap();
    a.play("idle1", SequenceOptions { fade: false, ..Default::default() });
    inst.place(Vec3::default(), Vec3::default(), 1.0);
    inst.animate(0.0);
    inst.update_matrices();
    let p = position(&inst.world[inst.bone("v_weaponknife").unwrap()]).map(|v| v / SOURCE_UNIT);
    // The renderer's model space is Source (y, z, x).
    let [left, up, forward] = p;
    assert!((forward - 19.59).abs() < 0.05, "{forward}");
    assert!((left + 4.98).abs() < 0.05, "{left}");
    assert!((up + 4.59).abs() < 0.05, "{up}");
}

#[test]
fn the_recorded_clip_frame_places_the_model() {
    let turned = ModelAsset::new("knife", knife(Some([0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, -1.0])));
    assert_ne!(turned.frame, Mat4::IDENTITY);
    let default = ModelAsset::new("knife", knife(Some([0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0])));
    assert_eq!(default.frame, Mat4::IDENTITY);
}

const NAMES: [&str; 3] = ["pelvis", "spine", "head"];

/// A chain pelvis → spine → head, 0.2 apart up +y, a hitbox on each.
fn body(ragdoll: bool, bend: f64) -> ModelInstance {
    let mut m = Model {
        bones: (0..3)
            .map(|i| {
                let at = if i == 0 { [0.0; 3] } else { [0.0, 0.2, 0.0] };
                bone(NAMES[i], i.checked_sub(1), at, [0.0, 0.0, 0.0, 1.0])
            })
            .collect(),
        meshes: vec![box_mesh([0.05, 0.3, 0.05], |i| (i % 3) as u16)],
        skinned: true,
        ..Default::default()
    };
    let hitboxes = NAMES
        .iter()
        .map(|n| Hitbox {
            bone_name: (*n).into(),
            min: vec3(-0.05, 0.0, -0.05),
            max: vec3(0.05, 0.2, 0.05),
            ..Default::default()
        })
        .collect();
    m.hitbox_sets = vec![HitboxSet { name: "default".into(), hitboxes }];
    if ragdoll {
        let c = |parent: usize, deg: f64| {
            serde_json::json!({
                "parent": parent, "child": parent + 1,
                "x": [-deg, deg], "y": [-deg, deg], "z": [-deg, deg],
            })
        };
        m.extras = serde_json::json!({ "ragdoll": {
            "solids": [
                { "bone": "pelvis", "mass": 15 },
                { "bone": "spine", "mass": 15 },
                { "bone": "head", "mass": 5 },
            ],
            "constraints": [c(0, 20.0), c(1, 10.0)],
        }});
    }
    let mut inst = ModelInstance::new(Arc::new(ModelAsset::new("body.mdl", m)), false);
    if bend != 0.0 {
        inst.quat[2] = [0.0, 0.0, (bend / 2.0).sin() as f32, (bend / 2.0).cos() as f32];
    }
    inst.place(vec3(0.0, 0.0, 60.0), Vec3::default(), 1.0);
    inst.update_matrices();
    inst
}

/// The floor at z = 0, as a box trace.
struct Floor;

impl World for Floor {
    fn sample_ambient(&self, _: Vec3) -> AmbientCube {
        [0.0; 18]
    }
    fn trace_box(&self, from: Vec3, to: Vec3, r: f64) -> Option<TraceResult> {
        let normal = vec3(0.0, 0.0, 1.0);
        let hit = |fraction, end_pos, start_solid| Some(TraceResult { fraction, end_pos, normal, start_solid });
        if from.z - r < -1e-3 {
            return hit(0.0, from, true);
        }
        if to.z - r >= 0.0 {
            return hit(1.0, to, false);
        }
        let f = (from.z - r) / (from.z - to.z);
        hit(f, vec3(from.x + (to.x - from.x) * f, from.y + (to.y - from.y) * f, r), false)
    }
}

fn source_pos(inst: &ModelInstance) -> Vec<Vec3> {
    inst.world.iter().map(|m| three_to_src(position(m))).collect()
}

fn ragdoll(inst: &mut ModelInstance, gravity: f64) -> Ragdoll {
    Ragdoll::new(inst, RagdollOptions { gravity, velocity: Vec3::default() }, &|_| None).unwrap()
}

#[test]
fn extracts_the_rotation_of_a_stretched_matrix() {
    let want = quat_between([1.0, 0.0, 0.0], [1.0 / 14f64.sqrt(), 2.0 / 14f64.sqrt(), 3.0 / 14f64.sqrt()]);
    let m = source_render::entities::math::mat_from([0.0; 3], want).0;
    // A = R · diag(2, 3, 4), row major.
    let a: [[f64; 3]; 3] = std::array::from_fn(|r| std::array::from_fn(|c| m[c * 4 + r] * (c as f64 + 2.0)));
    let mut q = [0.0, 0.0, 0.0, 1.0];
    extract_rotation(&mut q, &a, 40);
    let dot: f64 = q.iter().zip(want).map(|(a, b)| a * b).sum();
    assert!((dot.abs() - 1.0).abs() < 5e-5, "{dot}");
}

#[test]
fn falls_onto_the_floor_in_one_piece_and_sleeps() {
    let mut inst = body(true, 0.0);
    let before = source_pos(&inst);
    let mut r = ragdoll(&mut inst, 800.0);
    for _ in 0..600 {
        if r.asleep {
            break;
        }
        r.update(&mut inst, Some(&Floor), 1.0 / 60.0);
    }
    assert!(r.asleep);
    let after = source_pos(&inst);
    for p in &after {
        assert!(p.z > 0.5 && p.z < 20.0, "{}", p.z);
    }
    for i in 0..2 {
        assert!((after[i].distance(after[i + 1]) - before[i].distance(before[i + 1])).abs() < 0.5);
    }
}

#[test]
fn pulls_a_joint_back_inside_its_limits() {
    let mut inst = body(true, 1.2);
    let mut r = ragdoll(&mut inst, 0.0);
    let bend = |inst: &ModelInstance| {
        let a = quat_from_mat(&inst.world[1]);
        let b = quat_from_mat(&inst.world[2]);
        let w: f64 = a.iter().zip(b).map(|(a, b)| a * b).sum();
        2.0 * w.abs().min(1.0).acos()
    };
    assert!(bend(&inst) > 1.1);
    for _ in 0..30 {
        r.update(&mut inst, None, 1.0 / 60.0);
    }
    assert!(bend(&inst) < 3f64.sqrt() * 10f64.to_radians() + 0.05, "{}", bend(&inst));
}

#[test]
fn joins_the_hitbox_bones_without_phy_data() {
    let desc = ragdoll_desc_for(&body(false, 0.0)).unwrap();
    assert_eq!(desc.solids.iter().map(|s| s.bone.as_str()).collect::<Vec<_>>(), NAMES);
    assert_eq!(desc.constraints.iter().map(|c| (c.parent, c.child)).collect::<Vec<_>>(), [(0, 1), (1, 2)]);
}

#[test]
fn a_killing_blow_pushes_the_way_it_hit() {
    let mut inst = body(true, 0.0);
    let mut r = ragdoll(&mut inst, 0.0);
    let head = source_pos(&inst)[2];
    r.push(vec3(600.0, 0.0, 0.0), Some(head), None);
    for _ in 0..6 {
        r.update(&mut inst, None, 1.0 / 60.0);
    }
    assert!(source_pos(&inst)[2].x - head.x > 20.0);
}

#[test]
fn only_so_many_simulate_at_once() {
    let mut list: Vec<Ragdoll> = (0..MAX_AWAKE + 3).map(|_| ragdoll(&mut body(true, 0.0), 800.0)).collect();
    limit_awake(list.iter_mut());
    assert_eq!(list.iter().filter(|r| !r.asleep).count(), MAX_AWAKE);
    assert!(list[0].asleep && !list.last().unwrap().asleep);
}

fn worn(names: &[&str], extras: serde_json::Value) -> Model {
    Model {
        bones: names
            .iter()
            .enumerate()
            .map(|(i, n)| bone(n, i.checked_sub(1), [0.0, 0.1, 0.0], [0.0, 0.0, 0.0, 1.0]))
            .collect(),
        meshes: vec![Mesh { material: Some(0), ..box_mesh([0.1; 3], |_| 0) }],
        materials: vec![Default::default()],
        skinned: true,
        extras,
        ..Default::default()
    }
}

#[test]
fn a_merged_item_follows_the_wearers_bones_and_a_rigid_one_hangs_on_its_bone() {
    let body = Arc::new(ModelAsset::new("body.mdl", worn(&["pelvis", "foot_l"], serde_json::Value::Null)));
    let mut body = ModelInstance::new(body, false);
    body.place(vec3(100.0, 0.0, 0.0), Vec3::default(), 1.0);
    let boots = LoadoutPart::new("boots", worn(&["pelvis", "foot_l"], serde_json::json!({ "boneMerge": true })));
    assert!(boots.bone_merge);
    let boots = ItemInstance::attach_to(Arc::new(boots), &mut body, 16).unwrap();
    body.pos[1] = [0.0, 0.5, 0.0];
    body.update_matrices();
    let foot = position(&body.world[1]);
    assert_eq!(position(&body.child_mut(boots.tag).unwrap().world[1]), foot);

    let pose: [f64; 16] = Mat4::translation(0.0, 0.2, 0.0).0;
    let hat = serde_json::json!({ "attach": { "bone": "head", "pose": pose, "fallbacks": [{ "bone": "foot_l", "pose": pose }] } });
    let hat = ItemInstance::attach_to(Arc::new(LoadoutPart::new("hat", worn(&[], hat))), &mut body, 17).unwrap();
    body.update_matrices();
    let at = position(&body.child_mut(hat.tag).unwrap().root);
    assert!((at[1] - foot[1] - 0.2).abs() < 1e-9, "{at:?} {foot:?}");
    let lost = serde_json::json!({ "attach": { "bone": "head", "pose": pose } });
    assert!(ItemInstance::attach_to(Arc::new(LoadoutPart::new("lost", worn(&[], lost))), &mut body, 18).is_none());
}
