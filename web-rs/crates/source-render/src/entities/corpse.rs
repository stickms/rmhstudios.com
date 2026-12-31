//! A body after death (render/entities/corpse.ts): a death animation where the kill calls for one, then a ragdoll,
//! then a fade. A model with no bodies to simulate tips over.

use super::animator::{Seq, SequenceOptions};
use super::common::LightProbe;
use super::context::Context;
use super::draw::DrawList;
use super::math::{SOURCE_UNIT, V3, mat_from, mul, position, quat_axis, scale, sub};
use super::model_instance::ModelInstance;
use super::ragdoll::{Ragdoll, RagdollOptions, ragdoll_desc_for};
use source_formats::math::Vec3;

/// Seconds a body fades over when its player respawns.
pub const RESPAWN_FADE: f64 = 0.3;

#[derive(Clone, Copy, Debug, Default)]
pub struct CorpseOptions {
    pub origin: Vec3,
    pub yaw: f64,
    /// The player's velocity when they died.
    pub velocity: Vec3,
    /// Seconds before the fade, and the fade's length.
    pub lifetime: f64,
    pub fade: f64,
}

#[derive(Clone, Debug)]
pub struct Push {
    pub force: Vec3,
    pub at: Option<Vec3>,
}

pub struct Corpse {
    pub inst: ModelInstance,
    opts: CorpseOptions,
    pub age: f64,
    pub ragdoll: Option<Ragdoll>,
    fade_at: f64,
    fade_len: f64,
    /// The age at which the death animation hands over to physics.
    anim_until: Option<f64>,
    ragdoll_failed: bool,
    fall: f64,
    push: Option<Push>,
    /// The solids' places last frame, for the animation's velocity at the handover.
    prev: Vec<(String, V3)>,
    prev_dt: f64,
    probe: LightProbe,
}

impl Corpse {
    pub fn new(inst: ModelInstance, opts: CorpseOptions) -> Corpse {
        Corpse {
            inst,
            opts,
            age: 0.0,
            ragdoll: None,
            fade_at: opts.lifetime,
            fade_len: opts.fade,
            anim_until: None,
            ragdoll_failed: false,
            fall: 0.0,
            push: None,
            prev: Vec::new(),
            prev_dt: 0.0,
            probe: LightProbe::default(),
        }
    }

    pub fn play_death(&mut self, seq: &Seq) {
        let Some(a) = &mut self.inst.animator else { return };
        a.set_sequence(Some(seq), SequenceOptions { restart: true, fade: false, ..Default::default() });
        let fps = if seq.fps != 0.0 { seq.fps } else { 30.0 };
        self.anim_until = Some(self.age + ((seq.frames - 1.0) / fps).max(0.1));
    }

    /// Whether a death sequence is still playing.
    pub fn animating(&self) -> bool {
        self.anim_until.is_some() && self.ragdoll.is_none()
    }

    pub fn set_push(&mut self, push: Push) {
        match &mut self.ragdoll {
            Some(r) => {
                if self.age < 0.5 {
                    r.push(push.force, push.at, None);
                }
            }
            None => self.push = Some(push),
        }
    }

    /// The player respawned: fade now, quickly.
    pub fn fade_soon(&mut self) {
        if self.age + RESPAWN_FADE < self.fade_at + self.fade_len {
            self.fade_at = self.fade_at.min(self.age);
            self.fade_len = RESPAWN_FADE;
        }
    }

    /// Ends the body now (it was gibbed).
    pub fn remove(&mut self) {
        self.inst.visible = false;
        self.age = self.fade_at + self.fade_len;
    }

    fn place(&mut self) {
        self.inst.place(self.opts.origin, Vec3 { x: 0.0, y: self.opts.yaw, z: 0.0 }, 1.0);
    }

    /// One frame; false once it has faded.
    pub fn update(&mut self, ctx: &mut Context) -> bool {
        self.age += ctx.dt;
        if self.age >= self.fade_at + self.fade_len {
            return false;
        }
        self.inst.look.alpha =
            if self.age > self.fade_at { (1.0 - (self.age - self.fade_at) / self.fade_len) as f32 } else { 1.0 };
        if let Some(r) = &mut self.ragdoll {
            r.update(&mut self.inst, ctx.world, ctx.dt);
            let c = r.centre();
            self.probe.update(ctx.world, ctx.time, &mut self.inst.look, c, 8.0, false);
            return true;
        }
        if self.anim_until.is_some_and(|until| self.age < until) {
            self.track(ctx.dt);
            self.place();
            self.inst.animate(ctx.dt);
            self.inst.update_matrices();
            self.probe.update(ctx.world, ctx.time, &mut self.inst.look, self.opts.origin, 16.0, false);
            return true;
        }
        if !self.ragdoll_failed {
            self.place();
            self.inst.update_matrices();
            self.start_ragdoll(ctx.gravity.unwrap_or(800.0));
            if self.ragdoll.is_some() {
                return true;
            }
        }
        self.tip_over(ctx);
        true
    }

    fn start_ragdoll(&mut self, gravity: f64) {
        let from_anim = self.anim_until.is_some() && self.prev_dt > 0.0;
        // The solids' velocities are read before the ragdoll takes the instance.
        let velocities: Vec<(String, Vec3)> = if from_anim {
            self.prev
                .iter()
                .filter_map(|(name, was)| {
                    let b = self.inst.bone(name)?;
                    let v = scale(sub(position(&self.inst.world[b]), *was), 1.0 / (self.prev_dt * SOURCE_UNIT));
                    // The renderer's (x, y, z) is Source's (y, z, x).
                    Some((name.clone(), Vec3 { x: v[2], y: v[0], z: v[1] }))
                })
                .collect()
        } else {
            Vec::new()
        };
        // A death animation carries its own motion; an instant ragdoll keeps the player's.
        let velocity = if from_anim { Vec3 { x: 0.0, y: 0.0, z: 0.0 } } else { self.opts.velocity };
        let by_name = |bone: &str| velocities.iter().find(|v| v.0 == bone).map(|v| v.1);
        self.ragdoll = Ragdoll::new(&mut self.inst, RagdollOptions { gravity, velocity }, &by_name);
        match &mut self.ragdoll {
            Some(r) => {
                if let Some(p) = self.push.take() {
                    r.push(p.force, p.at, None);
                }
            }
            None => self.ragdoll_failed = true,
        }
    }

    fn track(&mut self, dt: f64) {
        if self.prev.is_empty()
            && let Some(desc) = ragdoll_desc_for(&self.inst)
        {
            self.prev = desc.solids.into_iter().map(|s| (s.bone, [0.0; 3])).collect();
        }
        for (name, at) in &mut self.prev {
            if let Some(b) = self.inst.bone(name) {
                *at = position(&self.inst.world[b]);
            }
        }
        self.prev_dt = dt;
    }

    /// No ragdoll: tip over and settle, hinged at the feet.
    fn tip_over(&mut self, ctx: &mut Context) {
        self.fall = (self.fall + ctx.dt * (0.6 + self.fall * 3.0)).min(1.0);
        self.place();
        let angle = -std::f64::consts::FRAC_PI_2 * self.fall * self.fall;
        self.inst.root = mul(&self.inst.root, &mat_from([0.0; 3], quat_axis([1.0, 0.0, 0.0], angle)));
        self.inst.update_matrices();
        self.probe.update(ctx.world, ctx.time, &mut self.inst.look, self.opts.origin, 16.0, false);
    }

    pub fn draw(&self, list: &mut dyn DrawList) {
        self.inst.draw(list, false);
    }
}
