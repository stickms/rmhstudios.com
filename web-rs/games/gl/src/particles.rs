//! Dust, sparks, smoke: many small sprites that fly by themselves.

use glam::{Mat4, Quat, Vec3, Vec4};

use crate::material::Material;
use crate::pool::Id;
use crate::scene::{Instance, Instances, Node, Scene};

/// One of them, as it begins.
#[derive(Clone, Copy, Debug)]
pub struct Mote {
    pub at: Vec3,
    pub speed: Vec3,
    pub color: Vec3,
    /// Fades to nothing over its life.
    pub opacity: f32,
    pub size: f32,
    /// How much it grows in a second, as a part of its size.
    pub grows: f32,
    /// Seconds.
    pub life: f32,
    /// Pulls it down, and slows it (a part of its speed each second).
    pub fall: f32,
    pub drag: f32,
    pub angle: f32,
    pub spin: f32,
}

impl Default for Mote {
    fn default() -> Self {
        Self {
            at: Vec3::ZERO,
            speed: Vec3::ZERO,
            color: Vec3::ONE,
            opacity: 1.0,
            size: 0.1,
            grows: 0.0,
            life: 1.0,
            fall: 0.0,
            drag: 0.0,
            angle: 0.0,
            spin: 0.0,
        }
    }
}

struct Live {
    mote: Mote,
    left: f32,
}

/// Up to `most` at once: a new one takes the place of the oldest.
pub struct Particles {
    pub node: Id<Node>,
    instances: Id<Instances>,
    live: Vec<Live>,
    next: usize,
    most: usize,
}

impl Particles {
    /// `material` as a sprite's: basic, blended, with a map that fades to its edge, not writing depth.
    pub fn new(scene: &mut Scene, parent: Id<Node>, material: Id<Material>, most: usize) -> Self {
        let instances = scene.instances(Instances::default());
        let node = scene.add(parent, Node::sprites(material, instances));
        Self { node, instances, live: Vec::new(), next: 0, most }
    }

    pub fn spawn(&mut self, mote: Mote) {
        let new = Live { left: mote.life, mote };
        if self.live.len() < self.most {
            self.live.push(new);
        } else {
            self.next %= self.most;
            self.live[self.next] = new;
            self.next += 1;
        }
    }

    pub fn update(&mut self, scene: &mut Scene, dt: f32) {
        self.live.retain_mut(|live| {
            live.left -= dt;
            let mote = &mut live.mote;
            mote.speed.y -= mote.fall * dt;
            mote.at += mote.speed * dt;
            mote.speed *= (-mote.drag * dt).exp();
            mote.size *= 1.0 + mote.grows * dt;
            mote.angle += mote.spin * dt;
            live.left > 0.0
        });
        if self.live.is_empty() && scene.many(self.instances).is_empty() {
            return;
        }
        let all = &mut scene[self.instances].0;
        all.clear();
        all.extend(self.live.iter().map(|Live { mote, left }| {
            let turned = Quat::from_rotation_z(mote.angle);
            Instance {
                at: Mat4::from_scale_rotation_translation(Vec3::splat(mote.size), turned, mote.at),
                color: mote.color.extend(mote.opacity * left / mote.life),
                data: Vec4::new(1.0 - left / mote.life, 0.0, 0.0, 0.0),
            }
        }));
    }

    pub fn clear(&mut self) {
        self.live.clear();
    }
}
