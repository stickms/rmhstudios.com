//! What an effect has around it: the points of a model it hangs on, the model's hitboxes and the floor.
//!
//! The model is in the scene's space (glTF's: metres, Y up, matrices by columns), and what an effect asks and is told is
//! in the game's.

use serde::Deserialize;

use super::bundle::Bundle;
use super::sim::Simulation;
use super::{TO_SOURCE, gl_to_source, source_to_gl, to_gl};
use crate::loadout::Placement;
use crate::math::{Bounds, Mat4, Quat, V3, v3};
use crate::named::Named;

/// Where something met something, in the game's space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub position: V3,
    pub normal: V3,
}

/// What a system may ask of what is around it, all of it in the game's space. By itself it answers that nothing is.
pub trait Stage {
    /// A place on the model, at random, its hitboxes sized by `scale`: where, and which hitbox and where on it.
    fn sample(&self, _point: i32, _draw: &mut dyn FnMut() -> f64, _scale: f64) -> Option<(V3, Option<(u32, V3)>)> {
        None
    }
    /// Where a place on a hitbox is now.
    fn place(&self, _hitbox: u32, _on: V3) -> Option<V3> {
        None
    }
    /// Whether a place is in the model.
    fn inside(&self, _at: V3) -> Option<bool> {
        None
    }
    /// What something of this radius meets on its way. `brush_only` leaves models out. The player stands at `player`.
    fn trace(&self, _player: V3, _from: V3, _to: V3, _radius: f64, _brush_only: bool) -> Option<Hit> {
        None
    }
}

/// An effect in empty space.
pub struct Nothing;
impl Stage for Nothing {}

/// A place on a bone of a model, as the converter notes it. The names of bones are in small letters.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Attachment {
    pub bone: String,
    /// Where it is in the model at rest, for a file that has no bones.
    pub bind: Mat4,
    /// Where it is on the bone.
    pub pose: Option<Mat4>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Hitbox {
    pub bone: String,
    pub bind: Mat4,
    pub min: [f64; 3],
    pub max: [f64; 3],
}

/// What a model's file notes for effects (the scene's `extras`).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ModelExtras {
    pub particle_attachments: Named<Attachment>,
    pub particle_root: Option<Attachment>,
    pub particle_hitboxes: Vec<Hitbox>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    /// The item that has the effect.
    Owner,
    /// The player that wears it.
    Body,
}

/// Where the models are in the world at this frame.
pub struct Pose<'a> {
    /// The item, and the player. Either may be missing.
    pub owner: Option<Mat4>,
    pub body: Option<Mat4>,
    /// Around the item as it is now. With no item, around whatever the effect is on.
    pub bounds: Bounds,
    /// A node by its name in small letters. A cosmetic that hangs on the player's own bones has given up its copies of
    /// them, so its attachments are looked for in it first and then on the player.
    pub bone: &'a dyn Fn(Whose, &str) -> Option<Mat4>,
}

#[derive(Clone, Debug)]
struct Volume {
    of: Hitbox,
    local: Bounds,
    world: Mat4,
    back: Mat4,
}

/// Ties an effect to a model. [`update`](Self::update) it once a frame before the simulation goes on.
#[derive(Clone, Debug)]
pub struct Anchor {
    /// For each control point: the attachment it follows. Point 0 may follow the root bone or, with neither, the item.
    points: Vec<(i32, Option<Attachment>)>,
    placement: Placement,
    volumes: Vec<Volume>,
    bounds: Bounds,
}

impl Anchor {
    /// `owner` and `body` are the notes of the item and the player. The hitboxes are the item's, if there is one.
    pub fn new(
        bundle: &Bundle,
        owner: Option<&ModelExtras>,
        body: Option<&ModelExtras>,
        placement: Placement,
    ) -> Self {
        let attached = |name: &str| {
            let place = bundle.said(name).filter(|place| !place.is_empty())?;
            owner?.particle_attachments.get(place.to_lowercase().as_str()).cloned()
        };
        let root = || owner?.particle_root.clone().filter(|_| bundle.said("attach_to_rootbone") == Some("1"));
        let mut points = vec![(0, attached("attachment").or_else(root))];
        points.extend((1..8).filter_map(|i| Some((i, Some(attached(&["control_point_", &i.to_string()].concat())?)))));
        let boxes = owner.or(body).map_or(&[][..], |extras| &extras.particle_hitboxes);
        let volume = |of: &Hitbox| Volume {
            local: Bounds { min: of.min.into(), max: of.max.into() },
            of: of.clone(),
            world: Mat4::IDENTITY,
            back: Mat4::IDENTITY,
        };
        Self { points, placement, volumes: boxes.iter().map(volume).collect(), bounds: Bounds::default() }
    }

    /// Moves the effect's points to where the models are. The first time [`Simulation::settle`] has to follow, or the
    /// effect starts as if it had come from the middle of the world.
    pub fn update(&mut self, sim: &mut Simulation, pose: &Pose) {
        self.bounds = pose.bounds;
        if let Some(player) = pose.body.or(pose.owner) {
            sim.player = gl_to_source(player.at());
        }
        let queried = if pose.owner.is_some() { Whose::Owner } else { Whose::Body };
        let whole = pose.owner.or(pose.body).unwrap_or_default();
        for volume in &mut self.volumes {
            volume.world = (pose.bone)(queried, &volume.of.bone).unwrap_or_else(|| whole * volume.of.bind);
            volume.back = volume.world.back();
        }
        let offset = v3(self.placement.x, self.placement.y, self.placement.z) * self.bounds.size();
        for (index, attachment) in &self.points {
            let place = pose.owner.map(|owner| match attachment {
                None => owner,
                Some(at) => {
                    let bone = (pose.bone)(Whose::Owner, &at.bone).or_else(|| (pose.bone)(Whose::Body, &at.bone));
                    bone.map_or_else(|| owner * at.bind, |bone| at.pose.map_or(bone, |pose| bone * pose))
                }
            });
            let point = sim.point(*index);
            point.position = gl_to_source(place.map_or_else(|| self.bounds.middle(), |place| place.at()) + offset);
            point.rotation = match (&place, attachment) {
                (Some(place), Some(_)) => TO_SOURCE * place.turn(),
                _ => Quat::IDENTITY,
            };
        }
    }
}

/// Where a line from `from` along `way` (of length 1) first meets the models, up to `far`: the place and the way out of
/// what it meets, in the scene's space. `gl::ray` can say.
pub type Ray<'a> = &'a dyn Fn(V3, V3, f64) -> Option<(V3, V3)>;

/// The stage of an effect that is on a model. The floor is where the player stands: a preview has no map.
#[derive(Clone, Copy)]
pub struct OnModel<'a> {
    pub anchor: &'a Anchor,
    pub ray: Option<Ray<'a>>,
}

impl Stage for OnModel<'_> {
    fn sample(&self, _point: i32, draw: &mut dyn FnMut() -> f64, scale: f64) -> Option<(V3, Option<(u32, V3)>)> {
        let volumes = &self.anchor.volumes;
        if volumes.is_empty() {
            let bounds = &self.anchor.bounds;
            let part = v3(draw(), draw(), draw());
            return Some((gl_to_source(part * bounds.size() + bounds.min), None));
        }
        let at = ((draw() * volumes.len() as f64) as usize).min(volumes.len() - 1);
        let Volume { local, world, .. } = &volumes[at];
        let middle = local.middle();
        let on = (v3(draw(), draw(), draw()) * local.size() + local.min - middle) * scale + middle;
        Some((gl_to_source(world.point(on)), Some((at as u32, on))))
    }

    fn place(&self, hitbox: u32, on: V3) -> Option<V3> {
        self.anchor.volumes.get(hitbox as usize).map(|volume| gl_to_source(volume.world.point(on)))
    }

    fn inside(&self, at: V3) -> Option<bool> {
        let at = source_to_gl(at);
        let volumes = &self.anchor.volumes;
        Some(if volumes.is_empty() {
            self.anchor.bounds.has(at)
        } else {
            volumes.iter().any(|volume| volume.local.has(volume.back.point(at)))
        })
    }

    fn trace(&self, player: V3, from: V3, to: V3, radius: f64, brush_only: bool) -> Option<Hit> {
        let floor = player.z + radius;
        if from.z >= floor && to.z < floor {
            let t = (from.z - floor) / (from.z - to.z).max(1e-9);
            return Some(Hit { position: from.lerp(to, t), normal: V3::Z });
        }
        let ray = self.ray.filter(|_| !brush_only)?;
        let start = source_to_gl(from);
        let way = source_to_gl(to) - start;
        let far = way.length();
        if far < 1e-9 {
            return None;
        }
        let (at, out) = ray(start, way.over(far), far)?;
        // From the scene's axes to the game's: once more round than back.
        let normal = to_gl(to_gl(out)).normal();
        Some(Hit { position: gl_to_source(at) + normal * radius, normal })
    }
}
