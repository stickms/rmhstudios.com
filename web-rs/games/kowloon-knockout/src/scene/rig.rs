//! The other games' skeletons (`render/fighter/{boneMaps,sourceClips,smooth,fingers}.ts` and
//! `tf2-game/render/model-axes.ts`): which bone is which joint, the authored boxing poses solved onto them, and fists.
//!
//! A skeleton is read in its bind pose, under its final transforms (`Scene::settle` done).

use std::collections::{HashMap, HashSet};

use gl::{Clip, Id, Mat3, Mat4, Node, Path, Quat, Scene, Smooth, Track, Vec3, Vec4, vec3};

use super::SCENE;
use super::tables::{ClipDef, Limb, Pose, V};

pub const HIPS: usize = 0;
pub const SPINE: usize = 1;
pub const CHEST: usize = 2;
pub const NECK: usize = 3;
pub const HEAD: usize = 4;
pub const SHOULDER_L: usize = 5;
pub const SHOULDER_R: usize = 6;
pub const UPPER_ARM_L: usize = 7;
pub const FORE_ARM_L: usize = 8;
pub const UPPER_ARM_R: usize = 9;
pub const FORE_ARM_R: usize = 10;
pub const THIGH_L: usize = 11;
pub const SHIN_L: usize = 12;
pub const FOOT_L: usize = 13;
pub const THIGH_R: usize = 14;
pub const SHIN_R: usize = 15;
pub const FOOT_R: usize = 16;
pub const JOINTS: usize = 17;

pub type Rig = [Option<Id<Node>>; JOINTS];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Bip,
    Valve,
    Csgo,
}

impl Family {
    pub fn of(word: &str) -> Option<Self> {
        Some(match word {
            "bip" => Self::Bip,
            "valvebiped" => Self::Valve,
            "csgo" => Self::Csgo,
            _ => return None,
        })
    }

    /// The names a joint goes by, the best first, without the family's prefix.
    fn names(self, joint: usize) -> &'static [&'static str] {
        const BIP: [&[&str]; JOINTS] = [
            &["pelvis", "hip"],
            &["spine_0", "spine_1"],
            &["spine_2", "spine_3", "spine_1"],
            &["neck"],
            &["head"],
            &["collar_L"],
            &["collar_R"],
            &["upperArm_L"],
            &["lowerArm_L"],
            &["upperArm_R"],
            &["lowerArm_R"],
            &["hip_L"],
            &["knee_L"],
            &["foot_L"],
            &["hip_R"],
            &["knee_R"],
            &["foot_R"],
        ];
        const VALVE: [&[&str]; JOINTS] = [
            &["Pelvis"],
            &["Spine", "Spine1"],
            &["Spine2", "Spine4", "Spine1"],
            &["Neck1"],
            &["Head1"],
            &["L_Clavicle"],
            &["R_Clavicle"],
            &["L_UpperArm"],
            &["L_Forearm"],
            &["R_UpperArm"],
            &["R_Forearm"],
            &["L_Thigh"],
            &["L_Calf"],
            &["L_Foot"],
            &["R_Thigh"],
            &["R_Calf"],
            &["R_Foot"],
        ];
        const CSGO: [&[&str]; JOINTS] = [
            &["pelvis"],
            &["spine_0", "spine_1"],
            &["spine_2", "spine_3", "spine_1"],
            &["neck_0"],
            &["head_0"],
            &["clavicle_L"],
            &["clavicle_R"],
            &["arm_upper_L"],
            &["arm_lower_L"],
            &["arm_upper_R"],
            &["arm_lower_R"],
            &["leg_upper_L"],
            &["leg_lower_L"],
            &["ankle_L"],
            &["leg_upper_R"],
            &["leg_lower_R"],
            &["ankle_R"],
        ];
        match self {
            Self::Bip => BIP[joint],
            Self::Valve => VALVE[joint],
            Self::Csgo => CSGO[joint],
        }
    }

    fn prefix(self) -> &'static str {
        match self {
            Self::Bip => "bip_",
            Self::Valve => "ValveBiped.Bip01_",
            Self::Csgo => "",
        }
    }
}

/// Lower-case, letters and digits alone.
pub fn bone_name(name: &str) -> String {
    name.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect()
}

/// Every named node under `root`, the first of a name.
pub fn index(scene: &Scene, root: Id<Node>) -> HashMap<String, Id<Node>> {
    let mut all = HashMap::new();
    for id in scene.all(root) {
        let name = bone_name(&scene[id].name);
        if !name.is_empty() {
            all.entry(name).or_insert(id);
        }
    }
    all
}

pub fn resolve(scene: &Scene, root: Id<Node>, family: Family) -> Rig {
    let by_name = index(scene, root);
    std::array::from_fn(|joint| {
        let mut names = family.names(joint).iter();
        names.find_map(|name| by_name.get(&bone_name(&[family.prefix(), name].concat())).copied())
    })
}

pub fn world_at(scene: &Scene, id: Id<Node>) -> Vec3 {
    scene[id].world.w_axis.truncate()
}

fn world_turn(scene: &Scene, id: Id<Node>) -> Quat {
    scene[id].world.to_scale_rotation_translation().1
}

/// The yaw that turns a model so that its left side lies on +X.
pub fn lateral_yaw(left: Vec3, right: Vec3) -> f32 {
    let (x, z) = (left.x - right.x, left.z - right.z);
    if x.hypot(z) < 1e-6 { 0.0 } else { z.atan2(x) }
}

// ---- Which way a model is turned ------------------------------------------------------------------------------------

/// Source inches to metres.
const INCH: f32 = 0.01905;
/// GLB = R · Source, rows: the characters' own, and Source axes.
const SOURCE_TO_GL: [f32; 9] = [0., 1., 0., 0., 0., 1., 1., 0., 0.];
const SAME: [f32; 9] = [1., 0., 0., 0., 1., 0., 0., 0., 1.];

/// The turn of a loaded model's GLB space into three's, from the hull its file records.
pub fn model_frame(hull: Option<(Vec3, Vec3)>, skinned: bool, bounds: (Vec3, Vec3)) -> Quat {
    let mut rotation = if skinned { SOURCE_TO_GL } else { SAME };
    if let Some((low, high)) = hull {
        rotation = axis_rotation((low * INCH, high * INCH), bounds);
    }
    // P · Rᵀ.
    let mut m = [0.0; 9];
    for i in 0..3 {
        for j in 0..3 {
            m[i * 3 + j] = (0..3).map(|k| SOURCE_TO_GL[i * 3 + k] * rotation[j * 3 + k]).sum();
        }
    }
    Quat::from_mat3(&Mat3::from_cols(vec3(m[0], m[3], m[6]), vec3(m[1], m[4], m[7]), vec3(m[2], m[5], m[8])))
}

/// The one of the 24 axis turns whose picture of the hull is most like the file's bounds.
fn axis_rotation(hull: (Vec3, Vec3), glb: (Vec3, Vec3)) -> [f32; 9] {
    let (size, drawn) = ((hull.1 - hull.0).length(), (glb.1 - glb.0).length());
    if size <= 1e-6 || drawn <= 1e-6 {
        return SOURCE_TO_GL;
    }
    let (low, high, had) = (hull.0.to_array(), hull.1.to_array(), (glb.0.to_array(), glb.1.to_array()));
    let norm = size.max(drawn);
    let mut best = (f32::INFINITY, SOURCE_TO_GL);
    for p in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        for signs in 0..8 {
            let mut r = [0.0_f32; 9];
            for row in 0..3 {
                r[row * 3 + p[row]] = if signs & (1 << row) != 0 { -1.0 } else { 1.0 };
            }
            let det = r[0] * (r[4] * r[8] - r[5] * r[7]) - r[1] * (r[3] * r[8] - r[5] * r[6])
                + r[2] * (r[3] * r[7] - r[4] * r[6]);
            if det <= 0.0 {
                continue;
            }
            let mut error = 0.0;
            for row in 0..3 {
                let col = p[row];
                let (lo, hi) = if r[row * 3 + col] > 0.0 { (low[col], high[col]) } else { (-high[col], -low[col]) };
                error += (lo - had.0[row]).abs() + (hi - had.1[row]).abs();
            }
            error /= norm;
            if r == SOURCE_TO_GL {
                error -= 0.02;
            } else if r == SAME {
                error -= 0.01;
            }
            if error < best.0 {
                best = (error, r);
            }
        }
    }
    best.1
}

// ---- Poses onto bones -----------------------------------------------------------------------------------------------

fn vector(v: V) -> Vec3 {
    vec3(v[0] as f32, v[1] as f32, v[2] as f32)
}

fn euler(v: V) -> Quat {
    gl::turn((v[0] as f32).to_radians(), (v[1] as f32).to_radians(), (v[2] as f32).to_radians())
}

/// Source's left bones are on +X; a mirrored model has its sides changed over.
fn normalize_sides(scene: &Scene, mut rig: Rig) -> Rig {
    let (l, r) = (rig[UPPER_ARM_L].or(rig[THIGH_L]), rig[UPPER_ARM_R].or(rig[THIGH_R]));
    if let (Some(l), Some(r)) = (l, r)
        && world_at(scene, l).x < world_at(scene, r).x
    {
        for (a, b) in [
            (UPPER_ARM_L, UPPER_ARM_R),
            (FORE_ARM_L, FORE_ARM_R),
            (THIGH_L, THIGH_R),
            (SHIN_L, SHIN_R),
            (FOOT_L, FOOT_R),
        ] {
            rig.swap(a, b);
        }
    }
    rig
}

fn limb_of(pose: &Pose, at: usize) -> Option<&Limb> {
    [&pose.arm_l, &pose.arm_r, &pose.leg_l, &pose.leg_r][at].as_ref()
}

/// Upper, lower, foot, which of the pose's limbs, and the joint its directions are relative to.
const LIMBS: [(usize, usize, Option<usize>, usize, usize); 4] = [
    (UPPER_ARM_L, FORE_ARM_L, None, 0, CHEST),
    (UPPER_ARM_R, FORE_ARM_R, None, 1, CHEST),
    (THIGH_L, SHIN_L, Some(FOOT_L), 2, HIPS),
    (THIGH_R, SHIN_R, Some(FOOT_R), 3, HIPS),
];
const TRUNK: [usize; 4] = [SPINE, CHEST, NECK, HEAD];
const SHOULDERS: [usize; 2] = [SHOULDER_L, SHOULDER_R];

fn trunk_of(pose: &Pose, joint: usize) -> Option<V> {
    match joint {
        SPINE => pose.spine,
        CHEST => pose.chest,
        NECK => pose.neck,
        HEAD => pose.head,
        SHOULDER_L => pose.shoulder_l,
        _ => pose.shoulder_r,
    }
}

/// A bone's parent, and its turn in itself and in the world.
type Bone = (Option<Id<Node>>, Quat, Quat);

struct Rest {
    bones: HashMap<Id<Node>, Bone>,
    under: HashSet<Id<Node>>,
}

impl Rest {
    fn local(&self, id: Id<Node>) -> Quat {
        self.bones.get(&id).map_or(Quat::IDENTITY, |had| had.1)
    }
    fn world(&self, id: Id<Node>) -> Quat {
        self.bones.get(&id).map_or(Quat::IDENTITY, |had| had.2)
    }
    /// A bone's turn in the world in the pose being solved.
    fn now(&self, id: Id<Node>, current: &mut HashMap<Id<Node>, Quat>) -> Quat {
        if let Some(had) = current.get(&id) {
            return *had;
        }
        let turn = match self.bones.get(&id) {
            Some((Some(parent), local, _)) if self.under.contains(&id) => self.now(*parent, current) * *local,
            _ => self.world(id),
        };
        current.insert(id, turn);
        turn
    }
}

/// The clips of the pose library for this skeleton, by the number of their key in `SCENE.clips`. `height` in metres,
/// `scale` the size of the model's units in metres.
pub fn source_clips(scene: &Scene, rig: Rig, height: f32, scale: f32) -> Vec<Option<Clip>> {
    let rig = normalize_sides(scene, rig);
    let Some(hips) = rig[HIPS] else { return SCENE.clips.iter().map(|_| None).collect() };
    let mut rest = Rest { bones: HashMap::new(), under: scene.all(hips).into_iter().collect() };
    let mut seen: Vec<Id<Node>> = rig.iter().flatten().copied().chain(scene.all(hips)).collect();
    let mut above = scene[hips].parent();
    while let Some(id) = above {
        seen.push(id);
        above = scene[id].parent();
    }
    for id in seen {
        rest.bones.insert(id, (scene[id].parent(), scene[id].rot, world_turn(scene, id)));
    }

    // The way each limb segment points at rest.
    let child_of = |joint: usize, lower: Option<usize>| {
        lower.and_then(|lower| rig[lower]).or_else(|| rig[joint].and_then(|id| scene[id].children().first().copied()))
    };
    let mut direction: [Option<Vec3>; JOINTS] = [None; JOINTS];
    let mut aim = |joint: usize, lower: Option<usize>| {
        let (Some(bone), Some(child)) = (rig[joint], child_of(joint, lower)) else { return };
        let way = world_at(scene, child) - world_at(scene, bone);
        if way.length_squared() > 1e-10 {
            direction[joint] = Some(way.normalize());
        }
    };
    for (upper, lower, foot, ..) in LIMBS {
        aim(upper, Some(lower));
        aim(lower, foot);
        if let Some(foot) = foot {
            aim(foot, None);
        }
    }
    aim(SHOULDER_L, Some(UPPER_ARM_L));
    aim(SHOULDER_R, Some(UPPER_ARM_R));

    SCENE.clips.iter().map(|def| solve(scene, &rest, &rig, &direction, def, height, scale)).collect()
}

fn solve(
    scene: &Scene,
    rest: &Rest,
    rig: &Rig,
    direction: &[Option<Vec3>; JOINTS],
    def: &ClipDef,
    height: f32,
    scale: f32,
) -> Option<Clip> {
    let hips = rig[HIPS]?;
    let mut joints = [false; JOINTS];
    for frame in def.frames {
        let pose = &frame.pose;
        if pose.hips.as_ref().is_some_and(|h| h.rot.is_some() || h.pos.is_some()) {
            joints[HIPS] = true;
        }
        for joint in TRUNK.into_iter().chain(SHOULDERS) {
            joints[joint] |= trunk_of(pose, joint).is_some();
        }
        for (upper, lower, foot, at, _) in LIMBS {
            if let Some(limb) = limb_of(pose, at) {
                (joints[upper], joints[lower]) = (true, true);
                if let Some(foot) = foot
                    && limb.foot.is_some()
                {
                    joints[foot] = true;
                }
            }
        }
    }
    for joint in 0..JOINTS {
        joints[joint] &= rig[joint].is_some();
    }
    let times: Vec<f32> = def.frames.iter().map(|f| (f.t * def.duration) as f32).collect();
    let mut turns: [Vec<Vec4>; JOINTS] = std::array::from_fn(|_| Vec::new());
    let mut places: Vec<Vec4> = Vec::new();
    for frame in def.frames {
        let pose = &frame.pose;
        let mut current: HashMap<Id<Node>, Quat> = HashMap::new();
        let mut solved: [Option<Quat>; JOINTS] = [None; JOINTS];
        // Puts a joint `by` away from its rest, in the world.
        let place =
            |joint: usize, by: Quat, current: &mut HashMap<Id<Node>, Quat>, solved: &mut [Option<Quat>; JOINTS]| {
                let Some(bone) = rig[joint] else { return };
                let world = by * rest.world(bone);
                current.insert(bone, world);
                let parent = scene[bone].parent().map_or(Quat::IDENTITY, |parent| rest.now(parent, current));
                solved[joint] = Some(parent.inverse() * world);
            };
        match &pose.hips {
            Some(at) if at.rot.is_some() || at.pos.is_some() => {
                place(HIPS, at.rot.map_or(Quat::IDENTITY, euler), &mut current, &mut solved);
                let moved = at.pos.map_or(Vec3::ZERO, vector) * height;
                let parent = scene[hips].parent().map_or(Quat::IDENTITY, |parent| rest.now(parent, &mut current));
                let local = parent.inverse() * moved / scale;
                places.push((scene[hips].at + local).extend(0.0));
            }
            _ if joints[HIPS] => {
                places.push(scene[hips].at.extend(0.0));
                solved[HIPS] = Some(rest.local(hips));
            }
            _ => {}
        }
        for joint in TRUNK {
            if joints[joint]
                && let Some(v) = trunk_of(pose, joint)
            {
                place(joint, euler(v), &mut current, &mut solved);
            }
        }
        for joint in SHOULDERS {
            if !joints[joint] {
                continue;
            }
            let (Some(v), Some(way)) = (trunk_of(pose, joint), direction[joint]) else { continue };
            let chest = rig[CHEST].or(rig[SPINE]).or(rig[HIPS]);
            let turned = chest.map_or(Quat::IDENTITY, |c| rest.now(c, &mut current) * rest.world(c).inverse());
            let target = turned * vector(v).normalize_or_zero();
            place(joint, Quat::from_rotation_arc(way, target.normalize_or(way)), &mut current, &mut solved);
        }
        for (upper, lower, foot, at, reference) in LIMBS {
            let limb = limb_of(pose, at);
            let base = rig[reference].or(rig[SPINE]).or(rig[HIPS]);
            let turned = base.map_or(Quat::IDENTITY, |c| rest.now(c, &mut current) * rest.world(c).inverse());
            let segments = [
                (Some(upper), limb.and_then(|l| l.upper)),
                (Some(lower), limb.and_then(|l| l.lower)),
                (foot, limb.and_then(|l| l.foot)),
            ];
            for (joint, v) in segments {
                let Some(joint) = joint else { continue };
                if !joints[joint] {
                    continue;
                }
                let (Some(v), Some(way)) = (v, direction[joint]) else { continue };
                let target = (turned * vector(v).normalize_or_zero()).normalize_or(way);
                place(joint, Quat::from_rotation_arc(way, target), &mut current, &mut solved);
            }
        }
        for joint in 0..JOINTS {
            if let (true, Some(bone)) = (joints[joint], rig[joint]) {
                turns[joint].push(Vec4::from(solved[joint].unwrap_or_else(|| rest.local(bone))));
            }
        }
    }

    let mut tracks = Vec::new();
    for (joint, values) in turns.into_iter().enumerate() {
        let (true, Some(bone)) = (!values.is_empty(), rig[joint]) else { continue };
        let (at, baked) = smooth_turns(&times, values, def.loops);
        tracks.push(track(&scene[bone].name, Path::Rot, at, baked));
    }
    if places.len() == times.len() {
        let (at, baked) = catmull_rom(&times, &places, def.loops);
        tracks.push(track(&scene[hips].name, Path::At, at, baked));
    }
    (!tracks.is_empty()).then(|| Clip {
        name: def.key.0.to_owned(),
        duration: def.duration as f32,
        tracks,
        additive: false,
    })
}

fn track(node: &str, path: Path, times: Vec<f32>, values: Vec<Vec4>) -> Track {
    Track { node: node.to_owned(), path, smooth: Smooth::Linear, times, values }
}

// ---- A smooth curve through the keys --------------------------------------------------------------------------------

/// Keys a second of the baked curve.
const SMOOTH_RATE: f32 = 90.0;

/// Catmull-Rom through the keys; `loops`: the last key is the first again and the curve goes round.
pub fn catmull_rom(times: &[f32], values: &[Vec4], loops: bool) -> (Vec<f32>, Vec<Vec4>) {
    let n = times.len();
    if n < 3 || values.len() != n {
        return (times.to_vec(), values.to_vec());
    }
    let unique = n as isize - isize::from(loops);
    let get = |i: isize| values[if loops { i.rem_euclid(unique) } else { i.clamp(0, n as isize - 1) } as usize];
    let (mut at, mut out) = (Vec::new(), Vec::new());
    for i in 0..n - 1 {
        let span = times[i + 1] - times[i];
        let samples = ((span * SMOOTH_RATE).ceil() as usize).max(3);
        let j = i as isize;
        let (p0, p1, p2, p3) = (get(j - 1), get(j), get(j + 1), get(j + 2));
        for s in 0..samples {
            let u = s as f32 / samples as f32;
            at.push(times[i] + span * u);
            out.push(
                (p1 * 2.0
                    + (p2 - p0) * u
                    + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * (u * u)
                    + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * (u * u * u))
                    * 0.5,
            );
        }
    }
    at.push(times[n - 1]);
    out.push(values[n - 1]);
    (at, out)
}

/// Each on the same side of the sphere as the one before, so that a blend goes the short way.
fn same_side(values: &mut [Vec4]) {
    for i in 1..values.len() {
        if values[i].dot(values[i - 1]) < 0.0 {
            values[i] = -values[i];
        }
    }
}

fn smooth_turns(times: &[f32], mut values: Vec<Vec4>, loops: bool) -> (Vec<f32>, Vec<Vec4>) {
    same_side(&mut values);
    let (at, mut out) = catmull_rom(times, &values, loops);
    for v in &mut out {
        *v = v.normalize_or(Vec4::W);
    }
    same_side(&mut out);
    (at, out)
}

// ---- Fists ----------------------------------------------------------------------------------------------------------

/// Index, middle, ring, little.
const FINGERS: [&str; 4] = ["index", "middle", "ring", "pinky"];
const CURL: [f32; 3] = [80.0, 100.0, 62.0];
const FINGER_CURL: [f32; 4] = [1.0, 1.0, 0.96, 0.9];
const META: [f32; 4] = [0.0, 3.0, 8.0, 13.0];
const LAG: [f64; 4] = [0.0, 0.012, 0.024, 0.04];
const THUMB_MOST: [f32; 3] = [70.0, 85.0, 65.0];
const THUMB_CLEARANCE: f32 = 0.45;
const THUMB_PASSES: usize = 14;
const KEY_RATE: f64 = 30.0;

struct Hand {
    right: bool,
    fingers: [Vec<Id<Node>>; 4],
    metas: [Option<Id<Node>>; 4],
    thumb: Vec<Id<Node>>,
}

/// One finger's bones, knuckle to tip, and the bone before the knuckle where there is one.
fn finger_names(family: Family, side: char, finger: usize) -> ([String; 3], Option<String>) {
    // 0 to 3 the fingers, 4 the thumb.
    let word = FINGERS.get(finger).copied().unwrap_or("thumb");
    match family {
        Family::Bip => (std::array::from_fn(|i| format!("bip_{word}_{i}_{side}")), None),
        Family::Csgo => (
            std::array::from_fn(|i| format!("finger_{word}_{i}_{side}")),
            (finger < 4).then(|| format!("finger_{word}_meta_{side}")),
        ),
        Family::Valve => {
            let n = if finger < 4 { finger + 1 } else { 0 };
            (["", "1", "2"].map(|part| format!("valvebiped.bip01_{side}_finger{n}{part}")), None)
        }
    }
}

fn find_hand(by_name: &HashMap<String, Id<Node>>, family: Family, right: bool) -> Option<Hand> {
    let side = if right { 'r' } else { 'l' };
    let get = |name: &str| by_name.get(&bone_name(name)).copied();
    let chain = |finger: usize| {
        let bones: Vec<_> = finger_names(family, side, finger).0.iter().filter_map(|name| get(name)).collect();
        if bones.len() == 3 { bones } else { Vec::new() }
    };
    let fingers: [Vec<Id<Node>>; 4] = std::array::from_fn(chain);
    let metas = std::array::from_fn(|i| finger_names(family, side, i).1.and_then(|name| get(&name)));
    let (index, middle, little) = (!fingers[0].is_empty(), !fingers[1].is_empty(), !fingers[3].is_empty());
    (index && middle && little).then(|| Hand { right, fingers, metas, thumb: chain(4) })
}

/// The hinge the fingers curl about, the palm's way out, and the way the hand points, in the world.
fn hand_frame(scene: &Scene, hand: &Hand) -> Option<(Vec3, Vec3, Vec3)> {
    let f = world_at(scene, hand.fingers[1][2]) - world_at(scene, hand.fingers[1][0]);
    if f.length_squared() < 1e-12 {
        return None;
    }
    let f = f.normalize();
    let s = world_at(scene, hand.fingers[0][0]) - world_at(scene, hand.fingers[3][0]);
    let s = s - f * s.dot(f);
    if s.length_squared() < 1e-12 {
        return None;
    }
    let s = s.normalize();
    let n = if hand.right { s.cross(f) } else { f.cross(s) };
    Some((f.cross(n).normalize(), n, f))
}

struct Joint {
    bone: Id<Node>,
    rest: Quat,
    /// A hinge: the curl's axis in the bone's own frame and the full fist's angle. Else the thumb's full turn.
    turn: Result<(Vec3, f32), Quat>,
    right: bool,
    /// 0 to 3 the fingers, 4 the thumb.
    finger: usize,
}

/// No further from no turn than `most`.
fn limit(mut q: Quat, most: f32) -> Quat {
    if q.w < 0.0 {
        q = -q;
    }
    let angle = 2.0 * q.w.min(1.0).acos();
    if angle <= most || angle < 1e-9 {
        return q;
    }
    let s = (most / 2.0).sin() / (angle / 2.0).sin();
    Quat::from_xyzw(q.x * s, q.y * s, q.z * s, (most / 2.0).cos())
}

/// With the fingers curled, the thumb's three joints are swung until its tip rests outside the curled first finger.
fn solve_thumb(scene: &mut Scene, hand: &Hand, frame: (Vec3, Vec3, Vec3), fingers: &[Joint]) -> Option<[Quat; 3]> {
    let [a, b, c] = hand.thumb[..] else { return None };
    let thumb = [a, b, c];
    let base = scene[hand.fingers[0][0]].parent().unwrap_or(hand.fingers[0][0]);
    let rest = thumb.map(|bone| scene[bone].rot);
    for joint in fingers {
        if let Ok((axis, full)) = joint.turn {
            scene[joint.bone].rot = joint.rest * Quat::from_axis_angle(axis, full);
        }
    }
    resettle(scene, base);
    let (_, n, f) = frame;
    let (p, q) = (world_at(scene, hand.fingers[0][1]), world_at(scene, hand.fingers[0][2]));
    let phalanx = p.distance(q);
    let mid = (p + q) * 0.5;
    let palm = world_at(scene, hand.fingers[1][0]) - f * (phalanx * 1.2) + n * (phalanx * 0.4);
    let goal = mid + (mid - palm).normalize_or_zero() * (phalanx * THUMB_CLEARANCE);
    let mut deltas = [Quat::IDENTITY; 3];
    for _ in 0..THUMB_PASSES {
        for j in (0..3).rev() {
            let bone = thumb[j];
            let pivot = world_at(scene, bone);
            let tip = world_at(scene, thumb[2]) * 2.0 - world_at(scene, thumb[1]);
            let (to_tip, to_goal) = (tip - pivot, goal - pivot);
            if to_tip.length_squared() < 1e-14 || to_goal.length_squared() < 1e-14 {
                continue;
            }
            let world = Quat::from_rotation_arc(to_tip.normalize(), to_goal.normalize());
            let parent = scene[bone].parent().map_or(Quat::IDENTITY, |parent| world_turn(scene, parent));
            let new = parent.inverse() * world * parent * scene[bone].rot;
            deltas[j] = limit(rest[j].inverse() * new, THUMB_MOST[j].to_radians());
            scene[bone].rot = rest[j] * deltas[j];
            resettle(scene, bone);
        }
    }
    for joint in fingers {
        scene[joint.bone].rot = joint.rest;
    }
    for (bone, rest) in thumb.into_iter().zip(rest) {
        scene[bone].rot = rest;
    }
    resettle(scene, base);
    Some(deltas)
}

/// `updateMatrixWorld` of a bone and what hangs on it, its parents' places as they are.
fn resettle(scene: &mut Scene, from: Id<Node>) {
    let above = scene[from].parent().map_or(Mat4::IDENTITY, |parent| scene[parent].world);
    let mut left = vec![(from, above)];
    while let Some((id, above)) = left.pop() {
        let node = &mut scene[id];
        node.world = above * Mat4::from_scale_rotation_translation(node.scale, node.rot, node.at);
        let world = node.world;
        left.extend(node.children().iter().map(|child| (*child, world)));
    }
}

fn eased(v: f64) -> f64 {
    let c = v.clamp(0.0, 1.0);
    c * c * (3.0 - 2.0 * c)
}

/// How closed a hand is, 0 open to 1 a fist, at `u` of the clip.
pub fn tightness(clip: &str, right: bool, u: f64) -> f64 {
    let flutter = |cycles: f64, amp: f64, phase: f64| ((u * cycles + phase) * std::f64::consts::TAU).sin() * amp;
    let shift = |by: f64| if right { by } else { 0.0 };
    let strike = |peak: f64, by_right: bool| {
        if by_right != right {
            return 0.9 + flutter(1.0, 0.015, 0.0);
        }
        let rise = eased((u - 0.05) / (peak - 0.05).max(0.05));
        0.82 + 0.18 * rise - 0.1 * eased((u - peak - 0.05) / 0.4)
    };
    match clip {
        "idle" => 0.92 + flutter(2.0, 0.03, shift(0.25)),
        "block" => 0.97 + flutter(1.0, 0.015, shift(0.5)),
        "walk" | "strafe" => 0.72 + flutter(2.0, 0.05, shift(0.5)),
        "jab" => strike(0.45, false),
        "cross" => strike(0.45, true),
        "hook" => strike(0.62, false),
        "uppercut" => strike(0.55, true),
        "hit" => {
            0.62 - 0.4 * ((u / 0.45).min(1.0) * std::f64::consts::PI).sin() * (1.0 - u * 0.3)
                + flutter(5.0, 0.05 * (1.0 - u), 0.0)
        }
        "stunned" => 0.34 + flutter(3.0, 0.09, shift(0.37)),
        "ko" => 0.62 - 0.52 * eased(u / 0.7),
        "dance" => 0.55 + flutter(2.0, 0.1, shift(0.5)),
        _ => 0.8,
    }
}

/// Finger tracks onto every clip. The model is in its bind pose and settled.
pub fn apply_fists(scene: &mut Scene, clips: &mut [Option<Clip>], model: Id<Node>, family: Family) {
    let by_name = index(scene, model);
    let mut joints = Vec::new();
    for right in [false, true] {
        let Some(hand) = find_hand(&by_name, family, right) else { continue };
        let Some(frame) = hand_frame(scene, &hand) else { continue };
        let mut own = Vec::new();
        for finger in 0..4 {
            let meta = hand.metas[finger].filter(|_| META[finger] > 0.0).map(|bone| (bone, META[finger]));
            let chain = hand.fingers[finger].iter().zip(CURL).map(|(bone, deg)| (*bone, deg * FINGER_CURL[finger]));
            for (bone, degrees) in chain.chain(meta) {
                let axis = (world_turn(scene, bone).inverse() * frame.0).normalize();
                let turn = Ok((axis, degrees.to_radians()));
                own.push(Joint { bone, rest: scene[bone].rot, turn, right, finger });
            }
        }
        if let Some(deltas) = solve_thumb(scene, &hand, frame, &own) {
            for (bone, delta) in hand.thumb.iter().zip(deltas) {
                own.push(Joint { bone: *bone, rest: scene[*bone].rot, turn: Err(delta), right, finger: 4 });
            }
        }
        joints.append(&mut own);
    }
    if joints.is_empty() {
        return;
    }
    for (clip, def) in clips.iter_mut().zip(SCENE.clips) {
        let Some(clip) = clip else { continue };
        if clip.duration <= 0.0 {
            continue;
        }
        let n = ((f64::from(clip.duration) * KEY_RATE).ceil() as usize + 1).max(3);
        let times: Vec<f32> = (0..n).map(|i| i as f32 / (n - 1) as f32 * clip.duration).collect();
        for joint in &joints {
            let name = &scene[joint.bone].name;
            if clip.tracks.iter().any(|t| t.path == Path::Rot && &t.node == name) {
                continue;
            }
            let lag = LAG.get(joint.finger).copied().unwrap_or(0.02);
            let values = (0..n).map(|i| {
                let u = i as f64 / (n - 1) as f64;
                // A lagging finger reads the hand a little earlier.
                let at = if !def.loops {
                    (u - lag).max(0.0)
                } else if i == n - 1 {
                    (-lag).rem_euclid(1.0)
                } else {
                    (u - lag).rem_euclid(1.0)
                };
                let t = tightness(&def.key, joint.right, at).clamp(0.0, 1.0) as f32;
                let q = match joint.turn {
                    Ok((axis, full)) => Quat::from_axis_angle(axis, full * t),
                    Err(delta) => Quat::IDENTITY.slerp(delta, t),
                };
                Vec4::from(joint.rest * q)
            });
            let mut values: Vec<Vec4> = values.collect();
            same_side(&mut values);
            clip.tracks.push(track(name, Path::Rot, times.clone(), values));
        }
    }
}
