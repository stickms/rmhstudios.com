//! Clips and their blending, by the rules of three.js's `AnimationMixer`.

use glam::{Quat, Vec3, Vec4};

use crate::pool::Id;
use crate::scene::{Node, Scene};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    At,
    Rot,
    Scale,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Smooth {
    Step,
    #[default]
    Linear,
    /// Three values a key: the tangent in, the value, the tangent out.
    Cubic,
}

/// What one property of one node does over time.
#[derive(Clone, Debug)]
pub struct Track {
    /// The node, by its name as the file has it (GLTFLoader takes dots and the like out of names; this does not).
    pub node: String,
    pub path: Path,
    pub smooth: Smooth,
    /// Seconds, rising.
    pub times: Vec<f32>,
    /// One for each time: x, y, z, or a quaternion.
    pub values: Vec<Vec4>,
}

#[derive(Clone, Debug, Default)]
pub struct Clip {
    pub name: String,
    pub duration: f32,
    pub tracks: Vec<Track>,
    /// Its values are differences, laid over what the others give (`AdditiveAnimationBlendMode`).
    pub additive: bool,
}

impl Track {
    /// Its value at a time; `near` is where the last one was found, and is changed.
    pub fn sample(&self, time: f32, near: &mut usize) -> Vec4 {
        let last = self.times.len().saturating_sub(1);
        let cubic = self.smooth == Smooth::Cubic;
        let value = |key: usize| self.values.get(if cubic { key * 3 + 1 } else { key }).copied().unwrap_or(Vec4::ZERO);
        if self.times.is_empty() || time <= self.times[0] {
            return value(0);
        }
        if time >= self.times[last] {
            return value(last);
        }
        let mut key = (*near).min(last - 1);
        if self.times[key] > time || self.times.get(key + 2).is_some_and(|next| *next <= time) {
            key = self.times.partition_point(|t| *t <= time) - 1;
        } else if self.times[key + 1] <= time {
            key += 1;
        }
        *near = key;
        let (from, to) = (self.times[key], self.times[key + 1]);
        let span = to - from;
        let k = (time - from) / span;
        let (a, b) = (value(key), value(key + 1));
        match self.smooth {
            Smooth::Step => a,
            Smooth::Linear if self.path == Path::Rot => slerp(a, b, k),
            Smooth::Linear => a.lerp(b, k),
            Smooth::Cubic => {
                let (out, into) = (self.values[key * 3 + 2] * span, self.values[key * 3 + 3] * span);
                let (k2, k3) = (k * k, k * k * k);
                let sum = a * (2.0 * k3 - 3.0 * k2 + 1.0)
                    + out * (k3 - 2.0 * k2 + k)
                    + b * (3.0 * k2 - 2.0 * k3)
                    + into * (k3 - k2);
                if self.path == Path::Rot { sum.normalize_or(Vec4::W) } else { sum }
            }
        }
    }
}

fn slerp(a: Vec4, b: Vec4, k: f32) -> Vec4 {
    Vec4::from(Quat::from_vec4(a).slerp(Quat::from_vec4(b), k))
}

/// A clip being played (`AnimationAction`).
#[derive(Clone, Debug)]
pub struct Action {
    pub playing: bool,
    /// Holds its time and still counts.
    pub paused: bool,
    pub time: f32,
    /// Backwards when below 0.
    pub speed: f32,
    pub weight: f32,
    /// `LoopRepeat`; false for `LoopOnce`.
    pub loops: bool,
    /// `clampWhenFinished`: stays at its last picture, and does not stop counting.
    pub holds: bool,
    /// Reached its end since it was last played.
    pub done: bool,
    /// From, to, seconds, seconds gone.
    fade: Option<(f32, f32, f32, f32)>,
    clip: Clip,
    /// For each track the bound property, and where its last key was.
    bound: Vec<(Option<usize>, usize)>,
}

impl Action {
    pub fn clip(&self) -> &Clip {
        &self.clip
    }
    /// What it counts now, its fade reckoned in.
    pub fn effective(&self) -> f32 {
        self.weight * self.fade.map_or(1.0, |(from, to, secs, gone)| from + (to - from) * (gone / secs).min(1.0))
    }

    fn step(&mut self, dt: f32) {
        if let Some((_, to, secs, gone)) = &mut self.fade {
            *gone += dt;
            if *gone >= *secs {
                if *to == 0.0 {
                    self.playing = false;
                }
                self.fade = (*to == 0.0).then_some((0.0, 0.0, 1.0, 1.0));
            }
        }
        if self.paused || self.done {
            return;
        }
        let (length, time) = (self.clip.duration, self.time + dt * self.speed);
        self.time = if self.loops && length > 0.0 {
            time.rem_euclid(length)
        } else {
            if time > length || (self.speed < 0.0 && time < 0.0) {
                self.done = true;
                self.playing &= self.holds;
            }
            time.clamp(0.0, length)
        };
    }
}

struct Property {
    node: Id<Node>,
    path: Path,
    /// As it was before anything played.
    rest: Vec4,
    sum: Vec4,
    weight: f32,
    over: Vec4,
    over_weight: f32,
}

/// Plays clips on the nodes under one root.
pub struct Mixer {
    root: Id<Node>,
    actions: Vec<Action>,
    properties: Vec<Property>,
}

impl Mixer {
    pub fn new(root: Id<Node>) -> Self {
        Self { root, actions: Vec::new(), properties: Vec::new() }
    }

    /// Makes a clip ready to be played, and gives the number it has here. Tracks of nodes that are not there are left
    /// out.
    pub fn add(&mut self, scene: &Scene, clip: Clip) -> usize {
        let bound = clip.tracks.iter().map(|track| {
            let node = scene.find(self.root, &track.node)?;
            let had = self.properties.iter().position(|p| p.node == node && p.path == track.path);
            Some(had.unwrap_or_else(|| {
                let of = &scene[node];
                let rest = match track.path {
                    Path::At => of.at.extend(0.0),
                    Path::Rot => Vec4::from(of.rot),
                    Path::Scale => of.scale.extend(0.0),
                };
                let (path, zero) = (track.path, Vec4::ZERO);
                self.properties.push(Property {
                    node,
                    path,
                    rest,
                    sum: zero,
                    weight: 0.0,
                    over: zero,
                    over_weight: 0.0,
                });
                self.properties.len() - 1
            }))
        });
        let bound = bound.map(|at| (at, 0)).collect();
        self.actions.push(Action {
            playing: false,
            paused: false,
            time: 0.0,
            speed: 1.0,
            weight: 1.0,
            loops: true,
            holds: false,
            done: false,
            fade: None,
            clip,
            bound,
        });
        self.actions.len() - 1
    }

    pub fn named(&self, clip: &str) -> Option<usize> {
        self.actions.iter().position(|action| action.clip.name == clip)
    }
    pub fn get(&self, action: usize) -> &Action {
        &self.actions[action]
    }
    pub fn get_mut(&mut self, action: usize) -> &mut Action {
        &mut self.actions[action]
    }
    pub fn len(&self) -> usize {
        self.actions.len()
    }
    pub fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }

    /// `play()`: goes on from where it is.
    pub fn play(&mut self, action: usize) -> &mut Action {
        let action = &mut self.actions[action];
        action.playing = true;
        action
    }

    /// `reset().play()`: from the beginning, its fade forgotten.
    pub fn restart(&mut self, action: usize) -> &mut Action {
        let action = &mut self.actions[action];
        (action.playing, action.paused, action.done, action.fade) = (true, false, false, None);
        action.time = if action.speed < 0.0 { action.clip.duration } else { 0.0 };
        action
    }

    pub fn stop(&mut self, action: usize) {
        self.restart(action).playing = false;
    }

    pub fn stop_all(&mut self) {
        for action in 0..self.actions.len() {
            self.stop(action);
        }
    }

    /// `fadeIn` (to 1) and `fadeOut` (to 0): from what it counts now.
    pub fn fade(&mut self, action: usize, to: f32, secs: f32) {
        let action = &mut self.actions[action];
        let from = if action.weight == 0.0 { 0.0 } else { action.effective() / action.weight };
        action.fade = Some((from, to, secs.max(1e-4), 0.0));
    }

    /// `crossFadeTo`: one goes as the other comes, from its beginning.
    pub fn cross(&mut self, from: usize, to: usize, secs: f32) {
        self.fade(from, 0.0, secs);
        self.restart(to);
        self.actions[to].fade = Some((0.0, 1.0, secs.max(1e-4), 0.0));
    }

    /// Moves time on and puts every bound node where the clips say, together. What they do not fill up to a weight
    /// of 1 is as it was at rest.
    pub fn update(&mut self, scene: &mut Scene, dt: f32) {
        for property in &mut self.properties {
            (property.weight, property.over_weight) = (0.0, 0.0);
            property.over = if property.path == Path::Rot { Vec4::W } else { Vec4::ZERO };
        }
        for action in &mut self.actions {
            if !action.playing {
                continue;
            }
            action.step(dt);
            let weight = action.effective();
            if weight <= 0.0 || !action.playing {
                continue;
            }
            for (track, (at, near)) in action.clip.tracks.iter().zip(&mut action.bound) {
                let Some(property) = at.map(|at| &mut self.properties[at]) else { continue };
                let value = track.sample(action.time, near);
                let turns = property.path == Path::Rot;
                if action.clip.additive {
                    property.over_weight += weight;
                    property.over = if turns {
                        let part = Quat::IDENTITY.slerp(Quat::from_vec4(value), weight);
                        Vec4::from(Quat::from_vec4(property.over) * part)
                    } else {
                        property.over + value * weight
                    };
                    continue;
                }
                property.weight += weight;
                let k = weight / property.weight;
                property.sum = match (k >= 1.0, turns) {
                    (true, _) => value,
                    (_, true) => slerp(property.sum, value, k),
                    _ => property.sum.lerp(value, k),
                };
            }
        }
        for property in &self.properties {
            let Some(node) = scene.nodes.get_mut(property.node) else { continue };
            let turns = property.path == Path::Rot;
            let mut value = if property.weight <= 0.0 { property.rest } else { property.sum };
            if property.weight > 0.0 && property.weight < 1.0 {
                let k = 1.0 - property.weight;
                value = if turns { slerp(value, property.rest, k) } else { value.lerp(property.rest, k) };
            }
            if property.over_weight > 0.0 {
                value = if turns {
                    Vec4::from(Quat::from_vec4(value) * Quat::from_vec4(property.over))
                } else {
                    value + property.over
                };
            }
            match property.path {
                Path::At => node.at = value.truncate(),
                Path::Scale => node.scale = value.truncate(),
                Path::Rot => node.rot = Quat::from_vec4(value).normalize(),
            }
        }
    }
}

/// A clip of one node's place, for tests and for what is made by hand.
impl Clip {
    pub fn moving(name: &str, node: &str, keys: &[(f32, Vec3)]) -> Self {
        Self {
            name: name.into(),
            duration: keys.last().map_or(0.0, |key| key.0),
            tracks: vec![Track {
                node: node.into(),
                path: Path::At,
                smooth: Smooth::Linear,
                times: keys.iter().map(|key| key.0).collect(),
                values: keys.iter().map(|key| key.1.extend(0.0)).collect(),
            }],
            additive: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage() -> (Scene, Id<Node>, Mixer) {
        let mut scene = Scene::new();
        let root = scene.add(None, Node::group().named("it"));
        let mut mixer = Mixer::new(root);
        mixer.add(&scene, Clip::moving("x", "it", &[(0.0, Vec3::ZERO), (1.0, Vec3::X)]));
        mixer.add(&scene, Clip::moving("y", "it", &[(0.0, Vec3::Y), (2.0, Vec3::Y)]));
        (scene, root, mixer)
    }

    #[test]
    fn clips_loop_and_blend() {
        let (mut scene, root, mut mixer) = stage();
        mixer.play(0);
        mixer.update(&mut scene, 1.25);
        assert!((scene[root].at - Vec3::new(0.25, 0.0, 0.0)).length() < 1e-6);
        mixer.cross(0, 1, 0.5);
        mixer.update(&mut scene, 0.25);
        assert!((scene[root].at - Vec3::new(0.25, 0.5, 0.0)).length() < 1e-6, "{}", scene[root].at);
        mixer.update(&mut scene, 0.25);
        mixer.update(&mut scene, 0.25);
        assert_eq!(scene[root].at, Vec3::Y);
        assert!(!mixer.get(0).playing);
    }

    #[test]
    fn once_ends_or_holds_and_half_a_weight_leaves_half_the_rest() {
        let (mut scene, root, mut mixer) = stage();
        let action = mixer.play(0);
        (action.loops, action.holds, action.weight) = (false, true, 0.5);
        mixer.update(&mut scene, 9.0);
        assert!(mixer.get(0).done && (scene[root].at.x - 0.5).abs() < 1e-6);
        mixer.get_mut(0).holds = false;
        mixer.restart(0);
        mixer.update(&mut scene, 9.0);
        assert_eq!(scene[root].at, Vec3::ZERO);
    }
}
