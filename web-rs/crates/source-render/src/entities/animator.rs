//! Source-style pose blending over the model channel's clips (render/entities/animator.ts), the renderer's stand-in
//! for bone_setup.cpp: blend grids over pose parameters, AccumulatePose with weightlists, delta sequences and
//! autolayers, cross-faded transitions, gesture slots and animation events. Bones with no track hold the bind pose
//! (absolute) or the identity (delta).

use super::math::{Quat, quat_mul, quat_slerp};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct PoseParamDesc {
    pub name: String,
    pub start: f64,
    pub end: f64,
    #[serde(rename = "loop")]
    pub loop_: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SeqBlend {
    pub groupsize: Vec<usize>,
    pub params: Vec<String>,
    pub start: Vec<f64>,
    pub end: Vec<f64>,
    pub pose_keys: Option<Vec<Vec<f64>>>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SeqLayer {
    pub seq: String,
    pub flags: u32,
    pub pose: Option<String>,
    pub start: f64,
    pub peak: f64,
    pub tail: f64,
    pub end: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SeqEvent {
    pub frame: Option<f64>,
    pub cycle: f64,
    pub event: i32,
    #[serde(rename = "type")]
    pub type_: Option<i32>,
    pub name: Option<String>,
    pub options: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SequenceDesc {
    pub name: String,
    pub flags: Option<u32>,
    pub looping: bool,
    pub delta: bool,
    pub post: bool,
    pub autoplay: bool,
    pub fps: f64,
    pub frames: f64,
    pub fade_in: Option<f64>,
    pub fade_out: Option<f64>,
    pub clips: Vec<String>,
    pub activity: Option<String>,
    pub actweight: Option<f64>,
    pub blend: Option<SeqBlend>,
    pub layers: Option<Vec<SeqLayer>>,
    pub events: Option<Vec<SeqEvent>>,
    pub weightlist: Option<usize>,
    pub hidden: bool,
    pub snap: bool,
    pub realtime: bool,
    pub world: bool,
    pub cycle_pose: Option<String>,
}

pub type Seq = Arc<SequenceDesc>;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ActivityEntry {
    pub seq: String,
    pub weight: f64,
}

/// One bone's keys of one property; `values` is three or four to a key.
#[derive(Clone, Debug, Default)]
pub struct Track {
    pub times: Vec<f32>,
    pub values: Vec<f32>,
}

/// One clip's tracks, in a skeleton's bone order.
#[derive(Clone, Debug, Default)]
pub struct BoundClip {
    pub name: String,
    pub fps: f64,
    pub frames: f64,
    pub delta: bool,
    /// Units/s of root motion the clip was authored with.
    pub ground_speed: f64,
    pub pos: Vec<Option<Track>>,
    pub rot: Vec<Option<Track>>,
}

/// A clip before it is bound: tracks named by bone.
#[derive(Clone, Debug, Default)]
pub struct RawClip {
    pub name: String,
    pub fps: Option<f64>,
    pub frames: Option<f64>,
    pub delta: bool,
    pub ground_speed: f64,
    pub tracks: Vec<RawTrack>,
}

#[derive(Clone, Debug)]
pub struct RawTrack {
    pub bone: String,
    pub property: Property,
    pub track: Track,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Property {
    Position,
    Rotation,
}

// mstudioautolayer_t flags.
pub const STUDIO_AL_POST: u32 = 0x10;
pub const STUDIO_AL_SPLINE: u32 = 0x40;
pub const STUDIO_AL_XFADE: u32 = 0x80;
pub const STUDIO_AL_NOBLEND: u32 = 0x200;
pub const STUDIO_AL_LOCAL: u32 = 0x1000;
pub const STUDIO_AL_POSE: u32 = 0x4000;

// Gesture slots (multiplayer_animstate.h GestureSlot_t).
pub const GESTURE_SLOT_ATTACK_AND_RELOAD: usize = 0;
pub const GESTURE_SLOT_GRENADE: usize = 1;
pub const GESTURE_SLOT_JUMP: usize = 2;
pub const GESTURE_SLOT_SWIM: usize = 3;
pub const GESTURE_SLOT_FLINCH: usize = 4;
pub const GESTURE_SLOT_VCD: usize = 5;
pub const GESTURE_SLOT_CUSTOM: usize = 6;
pub const GESTURE_SLOT_COUNT: usize = 7;

const MAX_DEPTH: usize = 6;

/// What a skeleton's sequences and clips are read from.
#[derive(Clone, Debug, Default)]
pub struct AnimData {
    pub sequences: Vec<SequenceDesc>,
    pub activities: HashMap<String, Vec<ActivityEntry>>,
    pub pose_parameters: Vec<PoseParamDesc>,
    pub weightlists: Vec<HashMap<String, f64>>,
    pub clips: Vec<RawClip>,
}

/// Everything a skeleton can play. Built once per model.
#[derive(Debug, Default)]
pub struct AnimSet {
    pub bone_count: usize,
    pub bone_index: HashMap<String, usize>,
    /// In the order given; a later one of the same name replaces the earlier in place.
    pub sequences: Vec<Seq>,
    by_name: HashMap<String, usize>,
    by_lower: HashMap<String, usize>,
    pub clips: HashMap<String, BoundClip>,
    pub activities: HashMap<String, Vec<ActivityEntry>>,
    pub pose_params: Vec<PoseParamDesc>,
    pub pose_index: HashMap<String, usize>,
    /// Per weightlist, a weight per bone (1 where unlisted).
    pub weightlists: Vec<Vec<f32>>,
    pub autoplay: Vec<Seq>,
    /// Bind pose, local.
    pub rest_pos: Vec<[f32; 3]>,
    pub rest_quat: Vec<[f32; 4]>,
}

/// three's node name cleaning, which the converter's track names follow.
pub fn sanitize_name(name: &str) -> String {
    name.chars()
        .filter_map(|c| match c {
            '[' | ']' | '.' | ':' | '/' => None,
            c if c.is_whitespace() => Some('_'),
            c => Some(c),
        })
        .collect()
}

impl AnimSet {
    pub fn new(bone_names: &[String], rest_pos: &[[f32; 3]], rest_quat: &[[f32; 4]], data: AnimData) -> AnimSet {
        let mut set = AnimSet {
            bone_count: bone_names.len(),
            rest_pos: rest_pos.to_vec(),
            rest_quat: rest_quat.to_vec(),
            activities: data.activities,
            pose_params: data.pose_parameters,
            ..AnimSet::default()
        };
        for (i, n) in bone_names.iter().enumerate() {
            set.bone_index.insert(sanitize_name(n), i);
        }
        for s in data.sequences {
            let s = Arc::new(s);
            if s.autoplay {
                set.autoplay.push(s.clone());
            }
            let at = match set.by_name.get(&s.name) {
                Some(&i) => {
                    set.sequences[i] = s.clone();
                    i
                }
                None => {
                    set.sequences.push(s.clone());
                    set.sequences.len() - 1
                }
            };
            set.by_name.insert(s.name.clone(), at);
            set.by_lower.insert(s.name.to_lowercase(), at);
        }
        for (i, p) in set.pose_params.iter().enumerate() {
            set.pose_index.insert(p.name.clone(), i);
        }
        for w in &data.weightlists {
            let mut out = vec![1.0f32; set.bone_count];
            for (bone, &v) in w {
                if let Some(&i) = set.bone_index.get(&sanitize_name(bone)) {
                    out[i] = v as f32;
                }
            }
            set.weightlists.push(out);
        }
        for c in data.clips {
            let bound = set.bind_clip(c);
            set.clips.insert(bound.name.clone(), bound);
        }
        set
    }

    fn bind_clip(&self, c: RawClip) -> BoundClip {
        let mut pos = vec![None; self.bone_count];
        let mut rot = vec![None; self.bone_count];
        for t in c.tracks {
            let Some(&bone) = self.bone_index.get(&sanitize_name(&t.bone)) else { continue };
            match t.property {
                Property::Rotation => rot[bone] = Some(t.track),
                Property::Position => pos[bone] = Some(t.track),
            }
        }
        BoundClip {
            name: c.name,
            fps: c.fps.unwrap_or(30.0),
            frames: c.frames.unwrap_or(1.0),
            delta: c.delta,
            ground_speed: c.ground_speed,
            pos,
            rot,
        }
    }

    pub fn seq(&self, name: &str) -> Option<&Seq> {
        let at = self.by_name.get(name).or_else(|| self.by_lower.get(&name.to_lowercase()))?;
        self.sequences.get(*at)
    }

    pub fn has_activity(&self, act: &str) -> bool {
        self.activities.get(act).is_some_and(|l| !l.is_empty())
    }

    /// SelectWeightedSequence: an entry of the activity by weight; `roll` is in [0, 1).
    pub fn select_weighted_sequence(&self, act: &str, roll: f64) -> Option<&Seq> {
        let list = self.activities.get(act)?;
        let last = list.last()?;
        let total: f64 = list.iter().map(|e| e.weight.max(0.0)).sum();
        let mut pick = roll * total;
        for e in list {
            pick -= e.weight.max(0.0);
            if pick <= 0.0 {
                return self.seq(&e.seq);
            }
        }
        self.seq(&last.seq)
    }
}

fn wide(q: [f32; 4]) -> Quat {
    [q[0].into(), q[1].into(), q[2].into(), q[3].into()]
}
fn narrow(q: Quat) -> [f32; 4] {
    [q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32]
}

/// QuaternionSlerp on stored rotations.
pub fn slerp(a: [f32; 4], b: [f32; 4], t: f64) -> [f32; 4] {
    narrow(quat_slerp(wide(a), wide(b), t))
}

/// QuaternionScale: the rotation scaled by `s`.
pub fn quat_scale(q: [f32; 4], s: f64) -> [f32; 4] {
    slerp([0.0, 0.0, 0.0, 1.0], q, s)
}

/// QuaternionMA: `p · scale(q, s)`, a `post` delta.
pub fn quat_ma(p: [f32; 4], s: f64, q: [f32; 4]) -> [f32; 4] {
    narrow(quat_mul(wide(p), wide(quat_scale(q, s))))
}

/// QuaternionSM: `scale(p, s) · q`, a pre delta.
pub fn quat_sm(s: f64, p: [f32; 4], q: [f32; 4]) -> [f32; 4] {
    narrow(quat_mul(wide(quat_scale(p, s)), wide(q)))
}

fn find_key(times: &[f32], t: f64) -> usize {
    let mut lo = 0;
    let mut hi = times.len() - 1;
    if t <= times[0].into() {
        return 0;
    }
    if t >= times[hi].into() {
        return hi;
    }
    while hi - lo > 1 {
        let mid = (lo + hi) >> 1;
        if f64::from(times[mid]) <= t { lo = mid } else { hi = mid }
    }
    lo
}

/// The keys around `t` and how far between them.
fn keys(track: &Track, t: f64) -> (usize, usize, f64) {
    let k = find_key(&track.times, t);
    let k1 = (k + 1).min(track.times.len() - 1);
    let span = f64::from(track.times[k1] - track.times[k]);
    let f = if span > 0.0 { ((t - f64::from(track.times[k])) / span).clamp(0.0, 1.0) } else { 0.0 };
    (k, k1, f)
}

fn key3(v: &[f32], k: usize) -> [f32; 3] {
    [v[k * 3], v[k * 3 + 1], v[k * 3 + 2]]
}
fn key4(v: &[f32], k: usize) -> [f32; 4] {
    [v[k * 4], v[k * 4 + 1], v[k * 4 + 2], v[k * 4 + 3]]
}

fn mix3(a: [f32; 3], b: [f32; 3], f: f64) -> [f32; 3] {
    std::array::from_fn(|i| (f64::from(a[i]) + (f64::from(b[i]) - f64::from(a[i])) * f) as f32)
}

/// Samples one clip at time `t` for every bone.
pub fn sample_clip(
    clip: &BoundClip,
    t: f64,
    rest_pos: &[[f32; 3]],
    rest_quat: &[[f32; 4]],
    pos: &mut [[f32; 3]],
    quat: &mut [[f32; 4]],
) {
    for b in 0..clip.rot.len() {
        pos[b] = match &clip.pos[b] {
            Some(tr) if !tr.times.is_empty() => {
                let (k, k1, f) = keys(tr, t);
                mix3(key3(&tr.values, k), key3(&tr.values, k1), f)
            }
            _ if clip.delta => [0.0; 3],
            _ => rest_pos[b],
        };
        quat[b] = match &clip.rot[b] {
            Some(tr) if !tr.times.is_empty() => {
                let (k, k1, f) = keys(tr, t);
                if f <= 0.0 || k1 == k { key4(&tr.values, k) } else { slerp(key4(&tr.values, k), key4(&tr.values, k1), f) }
            }
            _ if clip.delta => [0.0, 0.0, 0.0, 1.0],
            _ => rest_quat[b],
        };
    }
}

/// Studio_SetPoseParameter's wrap and clamp, in the parameter's own units.
pub fn clamp_pose_value(p: &PoseParamDesc, mut v: f64) -> f64 {
    if p.loop_ != 0.0 {
        let wrap = (p.start + p.end) / 2.0 + p.loop_ / 2.0;
        let shift = p.loop_ - wrap;
        v -= p.loop_ * ((v + shift) / p.loop_).floor();
    }
    v.max(p.start.min(p.end)).min(p.start.max(p.end))
}

/// Studio_LocalPoseParameter: the grid cell and the fraction along one blend axis.
pub fn local_pose_parameter(pose: Option<&PoseParamDesc>, value: f64, blend: &SeqBlend, axis: usize) -> (usize, f64) {
    let Some(pose) = pose else { return (0, 0.0) };
    let size = blend.groupsize.get(axis).copied().unwrap_or(1);
    if size <= 1 {
        return (0, 0.0);
    }
    let keys = blend.pose_keys.as_ref().and_then(|k| k.get(axis)).filter(|k| k.len() >= 2);
    let mut index = 0;
    let mut setting;
    match keys {
        None => {
            let range = if pose.end - pose.start != 0.0 { pose.end - pose.start } else { 1.0 };
            let norm = (value - pose.start) / range;
            let ls = (blend.start.get(axis).copied().unwrap_or(pose.start) - pose.start) / range;
            let le = (blend.end.get(axis).copied().unwrap_or(pose.end) - pose.start) / range;
            setting = if le != ls { (norm - ls) / (le - ls) } else { 0.0 };
            setting = setting.clamp(0.0, 1.0);
            if size > 2 {
                index = ((setting * (size - 1) as f64).floor() as usize).min(size - 2);
                setting = setting * (size - 1) as f64 - index as f64;
            }
        }
        Some(keys) => {
            loop {
                let a = keys[index];
                let b = keys.get(index + 1).copied().unwrap_or(a);
                setting = if b != a { (value - a) / (b - a) } else { 0.0 };
                if index < size - 2 && setting > 1.0 {
                    index += 1;
                    continue;
                }
                break;
            }
            setting = setting.clamp(0.0, 1.0);
        }
    }
    (index, setting)
}

/// The clips and weights of a sequence at the current pose (Studio_SeqAnims): how many, and each.
pub fn seq_cells<'a>(set: &AnimSet, seq: &'a SequenceDesc, pose: &[f32]) -> (usize, [(&'a str, f64); 4]) {
    let mut out = [("", 0.0); 4];
    let blend = match &seq.blend {
        Some(b) if seq.clips.len() > 1 => b,
        _ => {
            let Some(first) = seq.clips.first() else { return (0, out) };
            out[0] = (first.as_str(), 1.0);
            return (1, out);
        }
    };
    let axis = |a: usize| {
        let i = blend.params.get(a).and_then(|p| set.pose_index.get(p)).copied();
        let p = i.map(|i| &set.pose_params[i]);
        local_pose_parameter(p, i.map_or(0.0, |i| pose[i].into()), blend, a)
    };
    let (i0, s0) = axis(0);
    let (i1, s1) = axis(1);
    let gx = blend.groupsize.first().copied().unwrap_or(1).max(1);
    let gy = blend.groupsize.get(1).copied().unwrap_or(1).max(1);
    let cell = |x: usize, y: usize| seq.clips[(seq.clips.len() - 1).min((gy - 1).min(y) * gx + (gx - 1).min(x))].as_str();
    out = [
        (cell(i0, i1), (1.0 - s0) * (1.0 - s1)),
        (cell(i0 + 1, i1), s0 * (1.0 - s1)),
        (cell(i0, i1 + 1), (1.0 - s0) * s1),
        (cell(i0 + 1, i1 + 1), s0 * s1),
    ];
    (4, out)
}

/// Seconds of clip time at a cycle (frames run 0 to frames − 1).
pub fn clip_time(clip: &BoundClip, cycle: f64, looping: bool) -> f64 {
    let fps = if clip.fps != 0.0 { clip.fps } else { 30.0 };
    let span = (clip.frames - 1.0).max(0.0) / fps;
    let c = if looping { cycle - cycle.floor() } else { cycle.clamp(0.0, 1.0) };
    c * span
}

/// Cycles per second of a sequence (Studio_CPS).
pub fn cycle_rate(seq: &SequenceDesc) -> f64 {
    let frames = if seq.frames != 0.0 { seq.frames } else { 1.0 };
    let fps = if seq.fps != 0.0 { seq.fps } else { 30.0 };
    fps / (frames - 1.0).max(1.0)
}

fn simple_spline(s: f64) -> f64 {
    3.0 * s * s - 2.0 * s * s * s
}

/// Buffers for one AccumulatePose depth.
#[derive(Default)]
struct Scratch {
    pos: Vec<[f32; 3]>,
    quat: Vec<[f32; 4]>,
    cell_pos: Vec<[f32; 3]>,
    cell_quat: Vec<[f32; 4]>,
}

pub struct PoseBlender {
    pub set: Arc<AnimSet>,
    scratch: Vec<Scratch>,
}

impl PoseBlender {
    pub fn new(set: Arc<AnimSet>) -> PoseBlender {
        PoseBlender { set, scratch: Vec::new() }
    }

    /// The bind pose.
    pub fn init_pose(&self, pos: &mut [[f32; 3]], quat: &mut [[f32; 4]]) {
        pos.copy_from_slice(&self.set.rest_pos);
        quat.copy_from_slice(&self.set.rest_quat);
    }

    /// A sequence's own pose, its blend cells mixed, into `s`.
    fn seq_pose(set: &AnimSet, seq: &SequenceDesc, cycle: f64, pose: &[f32], s: &mut Scratch) -> bool {
        let (count, cells) = seq_cells(set, seq, pose);
        let n = set.bone_count;
        s.pos.resize(n, [0.0; 3]);
        s.quat.resize(n, [0.0; 4]);
        s.cell_pos.resize(n, [0.0; 3]);
        s.cell_quat.resize(n, [0.0; 4]);
        let mut acc = 0.0;
        for &(name, w) in cells.iter().take(count) {
            if w <= 1e-4 {
                continue;
            }
            let Some(clip) = set.clips.get(name) else { continue };
            let t = clip_time(clip, cycle, seq.looping);
            if acc == 0.0 {
                sample_clip(clip, t, &set.rest_pos, &set.rest_quat, &mut s.pos, &mut s.quat);
                acc = w;
                continue;
            }
            sample_clip(clip, t, &set.rest_pos, &set.rest_quat, &mut s.cell_pos, &mut s.cell_quat);
            let f = w / (acc + w);
            for b in 0..n {
                s.pos[b] = mix3(s.pos[b], s.cell_pos[b], f);
                s.quat[b] = slerp(s.quat[b], s.cell_quat[b], f);
            }
            acc += w;
        }
        acc > 0.0
    }

    /// SlerpBones: blends a sequence pose into the running pose.
    pub fn slerp_bones(
        set: &AnimSet,
        pos: &mut [[f32; 3]],
        quat: &mut [[f32; 4]],
        seq: &SequenceDesc,
        seq_pos: &[[f32; 3]],
        seq_quat: &[[f32; 4]],
        weight: f64,
    ) {
        if weight <= 0.0 {
            return;
        }
        let s = weight.min(1.0);
        let wl = seq.weightlist.and_then(|i| set.weightlists.get(i));
        for b in 0..set.bone_count {
            let s2 = wl.map_or(s, |wl| s * f64::from(wl[b]));
            if s2 <= 0.0 {
                continue;
            }
            if seq.delta {
                quat[b] = if seq.post { quat_ma(quat[b], s2, seq_quat[b]) } else { quat_sm(s2, seq_quat[b], quat[b]) };
                for i in 0..3 {
                    pos[b][i] = (f64::from(pos[b][i]) + f64::from(seq_pos[b][i]) * s2) as f32;
                }
            } else {
                quat[b] = slerp(quat[b], seq_quat[b], s2);
                pos[b] = mix3(pos[b], seq_pos[b], s2);
            }
        }
    }

    /// AccumulatePose with AddSequenceLayers.
    pub fn accumulate_pose(
        &mut self,
        pos: &mut [[f32; 3]],
        quat: &mut [[f32; 4]],
        seq: &Seq,
        cycle: f64,
        weight: f64,
        pose: &[f32],
    ) {
        self.accumulate(pos, quat, seq, cycle, weight, pose, 0);
    }

    fn accumulate(
        &mut self,
        pos: &mut [[f32; 3]],
        quat: &mut [[f32; 4]],
        seq: &Seq,
        cycle: f64,
        weight: f64,
        pose: &[f32],
        depth: usize,
    ) {
        if weight <= 0.0 || depth >= MAX_DEPTH || seq.world {
            return;
        }
        if self.scratch.len() <= depth {
            self.scratch.resize_with(depth + 1, Scratch::default);
        }
        let set = self.set.clone();
        let s = &mut self.scratch[depth];
        if Self::seq_pose(&set, seq, cycle, pose, s) {
            Self::slerp_bones(&set, pos, quat, seq, &s.pos, &s.quat, weight);
        }
        for l in seq.layers.iter().flatten() {
            let Some(layer) = set.seq(&l.seq) else { continue };
            if Arc::ptr_eq(layer, seq) {
                continue;
            }
            let Some((c, w)) = autolayer_weight(l, cycle, weight, &set, pose) else { continue };
            self.accumulate(pos, quat, layer, c, w, pose, depth + 1);
        }
    }
}

/// AddSequenceLayers: an autolayer's cycle and weight, `None` when it is not active.
pub fn autolayer_weight(l: &SeqLayer, cycle: f64, weight: f64, set: &AnimSet, pose: &[f32]) -> Option<(f64, f64)> {
    let mut layer_cycle = cycle;
    let mut layer_weight = weight;
    let pi = || l.pose.as_ref().and_then(|p| set.pose_index.get(p)).copied();
    if l.flags & STUDIO_AL_POSE != 0 && l.start == l.end {
        // CS:GO's blend layers: the pose parameter is the weight, 0 to 1 of its range.
        let pi = pi()?;
        let mut v = f64::from(pose[pi]);
        if let Some(d) = set.pose_params.get(pi).filter(|d| d.end != d.start) {
            v = (v - d.start) / (d.end - d.start);
        }
        let mut s = v.clamp(0.0, 1.0);
        if l.flags & STUDIO_AL_SPLINE != 0 {
            s = simple_spline(s);
        }
        layer_weight = if l.flags & STUDIO_AL_NOBLEND != 0 { s } else { weight * s };
    } else if l.start != l.end {
        let mut s = 1.0;
        let index = if l.flags & STUDIO_AL_POSE == 0 { cycle } else { pi().map_or(0.0, |i| pose[i].into()) };
        if index < l.start || index >= l.end {
            return None;
        }
        if index < l.peak && l.start != l.peak {
            s = (index - l.start) / (l.peak - l.start);
        } else if index > l.tail && l.end != l.tail {
            s = (l.end - index) / (l.end - l.tail);
        }
        if l.flags & STUDIO_AL_SPLINE != 0 {
            s = simple_spline(s);
        }
        layer_weight = if l.flags & STUDIO_AL_XFADE != 0 && index > l.tail {
            (s * weight) / (1.0 - weight + s * weight)
        } else if l.flags & STUDIO_AL_NOBLEND != 0 {
            s
        } else {
            weight * s
        };
        layer_cycle = (cycle - l.start) / (l.end - l.start);
    }
    (layer_weight > 0.0).then_some((layer_cycle, layer_weight))
}

/// A sequence's fade when the studio data gives none.
pub const DEFAULT_FADE_TIME: f64 = 0.2;
/// Outgoing sequences one layer keeps blending out at once.
pub const MAX_OUTGOING: usize = 3;
/// A drift from the authority's cycle is bled off over this long, seconds.
pub const CYCLE_CORRECT_TIME: f64 = 0.1;
/// A drift larger than this (cycles) cross-fades the authority's cycle in instead.
pub const CYCLE_SNAP_ERROR: f64 = 0.25;
/// A gesture's blend-in plus blend-out never take more than this share of its length.
pub const GESTURE_RAMP_SHARE: f64 = 0.5;

/// Levels of detail: everything.
pub const ANIM_LOD_FULL: u8 = 0;
/// Distant: one outgoing transition per layer, faint gestures skipped.
pub const ANIM_LOD_REDUCED: u8 = 1;
/// Far: changes cut, no autoplay sequences.
pub const ANIM_LOD_MINIMAL: u8 = 2;
/// Off screen: time runs, the pose is not evaluated.
pub const ANIM_LOD_HIDDEN: u8 = 3;
pub const ANIM_LOD_REDUCED_DISTANCE: f64 = 1200.0;
pub const ANIM_LOD_MINIMAL_DISTANCE: f64 = 3000.0;
const LOD_MIN_GESTURE_WEIGHT: f64 = 0.05;

/// The level of detail for a model `distance` units from the camera.
pub fn anim_lod(distance: f64, on_screen: bool) -> u8 {
    if !on_screen {
        ANIM_LOD_HIDDEN
    } else if distance >= ANIM_LOD_MINIMAL_DISTANCE {
        ANIM_LOD_MINIMAL
    } else if distance >= ANIM_LOD_REDUCED_DISTANCE {
        ANIM_LOD_REDUCED
    } else {
        ANIM_LOD_FULL
    }
}

/// An outgoing layer's weight `age` seconds into its fade: 1 to 0 along 3s² − 2s³.
pub fn fade_weight(age: f64, fade_time: f64) -> f64 {
    if fade_time <= 0.0 {
        return 0.0;
    }
    let s = 1.0 - age / fade_time;
    if s <= 0.0 {
        0.0
    } else if s >= 1.0 {
        1.0
    } else {
        simple_spline(s)
    }
}

/// How long `prev` blends out under `next`.
pub fn transition_time(prev: &SequenceDesc, next: &SequenceDesc, snap_blend: f64) -> f64 {
    if next.snap {
        return snap_blend;
    }
    prev.fade_out.unwrap_or(DEFAULT_FADE_TIME).min(next.fade_in.unwrap_or(DEFAULT_FADE_TIME))
}

#[derive(Clone, Debug)]
pub struct LayerState {
    pub seq: Seq,
    pub cycle: f64,
    pub rate: f64,
    pub weight: f64,
}

/// A sequence blending out.
#[derive(Clone, Debug)]
pub struct TransitionLayer {
    pub layer: LayerState,
    pub fade_time: f64,
    pub age: f64,
    /// Weight when the fade began.
    pub start_weight: f64,
}

#[derive(Clone, Debug)]
pub struct GestureState {
    pub layer: LayerState,
    pub slot: usize,
    pub auto_kill: bool,
    /// The activity it was started for.
    pub activity: String,
    pub age: f64,
    pub fade_in: f64,
    pub fade_out: f64,
}

/// A gesture's weight: a ramp up over `fade_in`, and for a one-shot down over its last `fade_out` seconds.
pub fn gesture_weight(g: &GestureState) -> f64 {
    let mut w: f64 = 1.0;
    if g.fade_in > 0.0 {
        w = w.min(g.age / g.fade_in);
    }
    if g.fade_out > 0.0 {
        let cps = cycle_rate(&g.layer.seq) * g.layer.rate;
        let left = if cps > 0.0 { (1.0 - g.layer.cycle) / cps } else { f64::INFINITY };
        w = w.min(left / g.fade_out);
    }
    w.clamp(0.0, 1.0)
}

/// How a sequence is set.
#[derive(Clone, Copy, Debug)]
pub struct SequenceOptions {
    pub restart: bool,
    pub cycle: f64,
    pub fade: bool,
    pub rate: f64,
}

impl Default for SequenceOptions {
    fn default() -> Self {
        SequenceOptions { restart: false, cycle: 0.0, fade: true, rate: 1.0 }
    }
}

fn wrap_cycle(c: f64, looping: bool) -> f64 {
    if looping { c - c.floor() } else { c.clamp(0.0, 1.0) }
}

fn step(l: &mut LayerState, dt: f64, events: Option<&mut Vec<(SeqEvent, Seq)>>) {
    let before = l.cycle;
    let seq = l.seq.clone();
    let mut after = before + dt * (cycle_rate(&seq) * l.rate);
    let fire = if seq.looping {
        let to = after;
        after -= after.floor();
        Some(to)
    } else {
        after = after.min(1.0);
        (after > before).then_some(after)
    };
    if let (Some(to), Some(out), Some(list)) = (fire, events, seq.events.as_ref()) {
        for ev in list {
            // Events within (before, to], including after a wrap.
            for k in (before.floor() as i64)..=(to.floor() as i64) {
                let c = ev.cycle + k as f64;
                if c > before && c <= to {
                    out.push((ev.clone(), seq.clone()));
                }
            }
        }
    }
    l.cycle = after;
}

/// The per-model playback state: the main sequence and those it is still fading from, gestures, pose parameters.
/// `advance` then `evaluate` each frame; events fired on the way wait in `events`.
pub struct Animator {
    pub blender: PoseBlender,
    pub pose_values: Vec<f32>,
    pub main: Option<LayerState>,
    /// Outgoing main sequences, oldest first.
    pub outgoing: Vec<TransitionLayer>,
    pub gestures: [Option<GestureState>; GESTURE_SLOT_COUNT],
    /// Per slot, the gesture a restart replaced.
    gesture_out: [Option<TransitionLayer>; GESTURE_SLOT_COUNT],
    /// Seconds, for realtime and autoplay sequences.
    pub time: f64,
    pub playback_rate: f64,
    pub snap_blend: f64,
    pub lod: u8,
    /// Set to have `advance` fill `events`; whoever reads them drains the list.
    pub collect_events: bool,
    pub events: Vec<(SeqEvent, Seq)>,
    /// The state of the generator that picks among an activity's sequences.
    pub random: u64,
    cycle_target: f64,
    has_cycle_target: bool,
    target_fresh: bool,
}

impl Animator {
    pub fn new(set: Arc<AnimSet>) -> Animator {
        let pose_values = set.pose_params.iter().map(|p| clamp_pose_value(p, 0.0) as f32).collect();
        Animator {
            blender: PoseBlender::new(set),
            pose_values,
            main: None,
            outgoing: Vec::new(),
            gestures: Default::default(),
            gesture_out: Default::default(),
            time: 0.0,
            playback_rate: 1.0,
            snap_blend: 0.0,
            lod: ANIM_LOD_FULL,
            collect_events: false,
            events: Vec::new(),
            random: 0x9e37_79b9_7f4a_7c15,
            cycle_target: 0.0,
            has_cycle_target: false,
            target_fresh: false,
        }
    }

    pub fn set(&self) -> &Arc<AnimSet> {
        &self.blender.set
    }

    /// A number in [0, 1).
    pub fn roll(&mut self) -> f64 {
        // splitmix64
        self.random = self.random.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.random;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn set_pose_param(&mut self, name: &str, value: f64) {
        if let Some(&i) = self.blender.set.pose_index.get(name) {
            self.pose_values[i] = clamp_pose_value(&self.blender.set.pose_params[i], value) as f32;
        }
    }

    pub fn pose_param(&self, name: &str) -> f64 {
        self.blender.set.pose_index.get(name).map_or(0.0, |&i| self.pose_values[i].into())
    }

    /// Sets the main sequence. A different one transitions in; the same one is left alone unless `restart`.
    pub fn set_sequence(&mut self, seq: Option<&Seq>, opts: SequenceOptions) {
        let Some(seq) = seq else { return };
        let SequenceOptions { restart, cycle, fade, rate } = opts;
        let Some(m) = &self.main else {
            self.main = Some(LayerState { seq: seq.clone(), cycle, rate, weight: 1.0 });
            return;
        };
        if Arc::ptr_eq(&m.seq, seq) && (!restart || m.cycle == cycle) {
            return;
        }
        let t = if !fade || self.lod >= ANIM_LOD_MINIMAL { 0.0 } else { transition_time(&m.seq, seq, self.snap_blend) };
        if t > 0.0 {
            self.push_outgoing(t);
        } else {
            self.outgoing.clear(); // a cut drops every queued transition
        }
        self.main = Some(LayerState { seq: seq.clone(), cycle, rate, weight: 1.0 });
        self.has_cycle_target = false;
    }

    /// `set_sequence` by name.
    pub fn play(&mut self, name: &str, opts: SequenceOptions) -> bool {
        let seq = self.blender.set.seq(name).cloned();
        self.set_sequence(seq.as_ref(), opts);
        seq.is_some()
    }

    fn push_outgoing(&mut self, fade_time: f64) {
        let Some(m) = &self.main else { return };
        let cap = if self.lod >= ANIM_LOD_REDUCED { 1 } else { MAX_OUTGOING };
        while self.outgoing.len() >= cap {
            self.outgoing.remove(0);
        }
        let layer = LayerState { seq: m.seq.clone(), cycle: m.cycle, rate: m.rate * self.playback_rate, weight: 1.0 };
        self.outgoing.push(TransitionLayer { layer, fade_time, age: 0.0, start_weight: 1.0 });
    }

    /// Plays a weighted sequence of the activity unless one of its sequences already plays.
    pub fn set_activity(&mut self, act: &str, restart: bool) -> bool {
        let set = self.blender.set.clone();
        let Some(list) = set.activities.get(act).filter(|l| !l.is_empty()) else { return false };
        if let Some(m) = &self.main
            && !restart
            && list.iter().any(|e| e.seq == m.seq.name)
        {
            return true;
        }
        let roll = self.roll();
        let seq = set.select_weighted_sequence(act, roll);
        self.set_sequence(seq, SequenceOptions { restart, ..Default::default() });
        true
    }

    /// The main sequence again from the start, cross-faded.
    pub fn restart_main(&mut self) {
        if let Some(m) = self.main.clone() {
            self.set_sequence(Some(&m.seq), SequenceOptions { restart: true, rate: m.rate, ..Default::default() });
        }
    }

    /// The authority's cycle for the main sequence now. The difference is bled off, not snapped.
    pub fn sync_cycle(&mut self, target: f64) {
        self.cycle_target = target;
        self.has_cycle_target = true;
        self.target_fresh = true;
    }

    /// RestartGesture: starts, or starts again, a gesture in a slot; `None` clears it.
    pub fn restart_gesture(&mut self, slot: usize, seq: Option<&Seq>, activity: &str, auto_kill: bool, rate: f64) {
        let Some(seq) = seq else {
            self.gestures[slot] = None;
            self.gesture_out[slot] = None;
            return;
        };
        self.gesture_out[slot] = None;
        if let Some(cur) = &self.gestures[slot]
            && cur.layer.weight > 0.0
            && self.lod < ANIM_LOD_MINIMAL
        {
            let t = transition_time(&cur.layer.seq, seq, 0.0);
            if t > 0.0 {
                let layer = cur.layer.clone();
                let start_weight = layer.weight;
                self.gesture_out[slot] = Some(TransitionLayer { layer, fade_time: t, age: 0.0, start_weight });
            }
        }
        // Ramps from the studio fades, never more than GESTURE_RAMP_SHARE of the gesture.
        let mut fi = if seq.snap { 0.0 } else { seq.fade_in.unwrap_or(DEFAULT_FADE_TIME) };
        let mut fo = if seq.looping || !auto_kill { 0.0 } else { seq.fade_out.unwrap_or(DEFAULT_FADE_TIME) };
        let cps = cycle_rate(seq) * rate;
        let cap = if cps > 0.0 { GESTURE_RAMP_SHARE / cps } else { f64::INFINITY };
        if fi + fo > cap {
            let k = cap / (fi + fo);
            fi *= k;
            fo *= k;
        }
        let mut g = GestureState {
            layer: LayerState { seq: seq.clone(), cycle: 0.0, rate, weight: 0.0 },
            slot,
            auto_kill,
            activity: activity.to_owned(),
            age: 0.0,
            fade_in: fi,
            fade_out: fo,
        };
        g.layer.weight = gesture_weight(&g);
        self.gestures[slot] = Some(g);
    }

    pub fn is_gesture_playing(&self, slot: usize, activity: &str) -> bool {
        self.gestures[slot].as_ref().is_some_and(|g| g.activity == activity && g.layer.cycle < 1.0)
    }

    /// Clears every slot; `fade` lets the playing ones blend out first.
    pub fn clear_gestures(&mut self, fade: bool) {
        for i in 0..GESTURE_SLOT_COUNT {
            self.gesture_out[i] = None;
            let Some(g) = self.gestures[i].take() else { continue };
            if !fade || g.layer.weight <= 0.0 {
                continue;
            }
            let fade_time = g.layer.seq.fade_out.unwrap_or(DEFAULT_FADE_TIME);
            let start_weight = g.layer.weight;
            if fade_time > 0.0 {
                self.gesture_out[i] = Some(TransitionLayer { layer: g.layer, fade_time, age: 0.0, start_weight });
            }
        }
    }

    /// Advances cycles and fades, fires events, retires finished gestures and transitions.
    pub fn advance(&mut self, dt: f64) {
        self.time += dt;
        if let Some(m) = &mut self.main {
            step(m, dt * self.playback_rate, self.collect_events.then_some(&mut self.events));
            if self.has_cycle_target {
                self.correct_cycle(dt);
            }
        }
        self.outgoing.retain_mut(|o| {
            o.age += dt;
            if o.age >= o.fade_time {
                return false;
            }
            step(&mut o.layer, dt, None);
            o.layer.weight = fade_weight(o.age, o.fade_time);
            true
        });
        for i in 0..GESTURE_SLOT_COUNT {
            if let Some(o) = &mut self.gesture_out[i] {
                o.age += dt;
                if o.age >= o.fade_time {
                    self.gesture_out[i] = None;
                } else {
                    step(&mut o.layer, dt, None);
                    o.layer.weight = o.start_weight * fade_weight(o.age, o.fade_time);
                }
            }
            let Some(g) = &mut self.gestures[i] else { continue };
            g.age += dt;
            step(&mut g.layer, dt, self.collect_events.then_some(&mut self.events));
            if !g.layer.seq.looping && g.layer.cycle >= 1.0 && g.auto_kill {
                self.gestures[i] = None;
            } else {
                let w = gesture_weight(g);
                g.layer.weight = w;
            }
        }
    }

    /// Bleeds the main cycle toward the authority's, which advances at the same rate.
    fn correct_cycle(&mut self, dt: f64) {
        let Some(m) = &self.main else { return };
        let looping = m.seq.looping;
        if !self.target_fresh {
            let step = dt * self.playback_rate * m.rate * cycle_rate(&m.seq);
            self.cycle_target = wrap_cycle(self.cycle_target + step, looping);
        }
        self.target_fresh = false;
        let mut e = self.cycle_target - m.cycle;
        if looping {
            e -= source_formats::math::js::round(e);
        }
        if e.abs() > CYCLE_SNAP_ERROR {
            let (seq, rate) = (m.seq.clone(), m.rate);
            let opts = SequenceOptions { restart: true, cycle: self.cycle_target, rate, fade: true };
            self.set_sequence(Some(&seq), opts);
            return;
        }
        let k = if dt > 0.0 { (dt / CYCLE_CORRECT_TIME).min(1.0) } else { 0.0 };
        if let Some(m) = &mut self.main {
            m.cycle = wrap_cycle(m.cycle + e * k, looping);
        }
        if (e * (1.0 - k)).abs() < 1e-5 {
            self.has_cycle_target = false;
        }
    }

    /// The current pose, local per bone (left as it was at ANIM_LOD_HIDDEN).
    pub fn evaluate(&mut self, pos: &mut [[f32; 3]], quat: &mut [[f32; 4]]) {
        if self.lod >= ANIM_LOD_HIDDEN {
            return;
        }
        let set = self.blender.set.clone();
        self.blender.init_pose(pos, quat);
        let time = self.time;
        let pose = &self.pose_values;
        let cycle_of = |l: &LayerState| {
            if let Some(&i) = l.seq.cycle_pose.as_ref().and_then(|p| set.pose_index.get(p)) {
                let p = &set.pose_params[i];
                let range = if p.end - p.start != 0.0 { p.end - p.start } else { 1.0 };
                return (f64::from(pose[i]) - p.start) / range;
            }
            if l.seq.realtime { (time * cycle_rate(&l.seq)) % 1.0 } else { l.cycle }
        };
        let blender = &mut self.blender;
        let mut add = |seq: &Seq, cycle: f64, weight: f64| {
            blender.accumulate_pose(pos, quat, seq, cycle, weight, pose);
        };
        if let Some(m) = &self.main {
            add(&m.seq, cycle_of(m), 1.0);
        }
        // MaintainSequenceTransitions: the outgoing sequences, newest first, on top of the current one.
        let take = if self.lod >= ANIM_LOD_REDUCED { 1 } else { self.outgoing.len() };
        for o in self.outgoing.iter().rev().take(take) {
            if o.layer.weight > 0.0 {
                add(&o.layer.seq, cycle_of(&o.layer), o.layer.weight);
            }
        }
        let min_w = if self.lod >= ANIM_LOD_REDUCED { LOD_MIN_GESTURE_WEIGHT } else { 0.0 };
        for i in 0..GESTURE_SLOT_COUNT {
            let out = self.gesture_out[i].as_ref().map(|o| &o.layer);
            let current = self.gestures[i].as_ref().map(|g| &g.layer);
            for l in out.into_iter().chain(current) {
                if l.weight > min_w {
                    add(&l.seq, cycle_of(l), l.weight);
                }
            }
        }
        if self.lod >= ANIM_LOD_MINIMAL {
            return;
        }
        for a in &set.autoplay {
            add(a, (time * cycle_rate(a)) % 1.0, 1.0);
        }
    }

    /// Ground speed (units/s) of a sequence at the current pose: its cells' clip speeds, blended.
    pub fn ground_speed_with(&self, seq: &SequenceDesc, clip_speed: impl Fn(&str) -> f64) -> f64 {
        let (n, cells) = seq_cells(&self.blender.set, seq, &self.pose_values);
        cells.iter().take(n).filter(|c| c.1 > 0.0).map(|c| clip_speed(c.0) * c.1).sum()
    }

    pub fn ground_speed(&self, seq: &SequenceDesc) -> f64 {
        self.ground_speed_with(seq, |c| self.blender.set.clips.get(c).map_or(0.0, |c| c.ground_speed))
    }
}
