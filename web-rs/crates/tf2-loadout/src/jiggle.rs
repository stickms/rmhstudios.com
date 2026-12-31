//! The bones of a cosmetic that swing by themselves, which the sync notes in the file (`extras.jiggle`). Each has a
//! tip, `length` out along its own X axis: a weight on springs that pull it to where the animation has it, so that it
//! lags behind and swings as the body moves. It is the game's own model without its base spring and its limits of each
//! angle.
//!
//! All of it is in the scene's space, which is glTF's: metres and Y up, the matrices by columns ([`Mat4`]).

use serde::Deserialize;

use crate::math::{Mat4, Quat, V3, clamp};

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JiggleSpec {
    pub bone: String,
    /// From the bone to the tip, in the model's units.
    pub length: f64,
    pub yaw_stiffness: f64,
    pub yaw_damping: f64,
    pub pitch_stiffness: f64,
    pub pitch_damping: f64,
    pub along_stiffness: f64,
    pub along_damping: f64,
    /// The farthest it swings from where the animation has it, in radians. 0 is no limit.
    pub angle_limit: f64,
}

/// `B` is what the scene knows the bone by.
#[derive(Clone, Debug)]
pub struct JiggleBone<B> {
    pub spec: JiggleSpec,
    pub bone: B,
    /// Its turn in its parent, at rest.
    rest: Quat,
    /// The tip, in the world, once it has been put there.
    tip: Option<V3>,
    speed: V3,
}

/// A bone of the scene as [`setup`] is told of it.
pub struct Found<B> {
    pub bone: B,
    /// How many nodes are above it.
    pub depth: usize,
    pub rest: Quat,
}

/// The swinging bones of a cosmetic, those above before those under them. `find` looks a name up in the cosmetic, and
/// then among the bones that were moved out of it ([`crate::skeleton`]).
pub fn setup<B>(specs: &[JiggleSpec], find: impl Fn(&str) -> Option<Found<B>>) -> Vec<JiggleBone<B>> {
    let mut out: Vec<(usize, JiggleBone<B>)> = specs
        .iter()
        .filter(|spec| spec.length > 0.0)
        .filter_map(|spec| {
            let Found { bone, depth, rest } = find(&spec.bone)?;
            Some((depth, JiggleBone { spec: spec.clone(), bone, rest, tip: None, speed: V3::ZERO }))
        })
        .collect();
    out.sort_by_key(|(depth, _)| *depth);
    out.into_iter().map(|(_, bone)| bone).collect()
}

/// Seconds. A frame is cut into steps of this, up to so many.
const STEP: f64 = 1.0 / 120.0;
const MOST_STEPS: f64 = 8.0;

impl<B> JiggleBone<B> {
    /// Forgets the swing, and gives the turn at rest.
    pub fn reset(&mut self) -> Quat {
        self.tip = None;
        self.rest
    }

    /// Goes on by `dt` seconds and gives the bone's turn in its parent. Asked after the frame's animation, for each
    /// bone in the order of [`setup`]: `parent` is where the parent is in the world now, its own swing with it, and
    /// `at` and `scale` are the bone's place and size in it.
    pub fn step(&mut self, dt: f64, parent: &Mat4, at: V3, scale: V3) -> Quat {
        let spec = &self.spec;
        let world = *parent * Mat4::place(at, self.rest, scale);
        let base = world.at();
        let [forward, left, up] = [0, 1, 2].map(|i| world.column(i).normal());
        let size = world.size();
        let length = spec.length * if size == 0.0 { 1.0 } else { size };
        let goal = base + forward * length;
        let Some(mut tip) = self.tip else {
            (self.tip, self.speed) = (Some(goal), V3::ZERO);
            return self.rest;
        };
        let steps = (dt / STEP).ceil().clamp(1.0, MOST_STEPS);
        let h = dt.min(STEP * MOST_STEPS) / steps;
        for _ in 0..steps as u32 {
            let off = tip - goal;
            let pull = |axis: V3, stiffness: f64, damping: f64| {
                axis * (-stiffness * off.dot(axis) - damping * self.speed.dot(axis))
            };
            let pulled = pull(forward, spec.along_stiffness, spec.along_damping)
                + pull(left, spec.yaw_stiffness, spec.yaw_damping)
                + pull(up, spec.pitch_stiffness, spec.pitch_damping);
            self.speed += pulled * h;
            tip += self.speed * h;
        }
        // The tip stays as far out as it was, so the bone swings and is not stretched.
        let away = tip - base;
        let mut way = if away.dot(away) < 1e-12 { forward } else { away }.normal();
        if spec.angle_limit > 0.0 {
            let angle = clamp(forward.dot(way) / (forward.dot(forward) * way.dot(way)).sqrt(), -1.0, 1.0).acos();
            if angle > spec.angle_limit {
                way = way.lerp(forward, 1.0 - spec.angle_limit / angle).normal();
            }
        }
        self.tip = Some(base + way * length);
        parent.turn().back() * (Quat::between(forward, way) * world.turn())
    }
}
