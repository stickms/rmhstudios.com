//! An unusual effect on a model: when it moves and what it draws.

use std::rc::Rc;

use gl::{Camera, Ray, Scene};
use tf2_loadout::math::V3;
use tf2_loadout::particles::draw::{Layer, grown, layers};
use tf2_loadout::particles::stage::{ModelExtras, OnModel, Pose, Whose};
use tf2_loadout::particles::{Anchor, Bundle, Eye, Simulation};
use tf2_loadout::worn::EffectSpec;

use crate::dress::Figure;
use crate::space::{m, q, v, vec};

/// How long it may take, in milliseconds, to run an effect ahead to what it looks like after a while.
const AHEAD_MS: f64 = 150.0;

pub struct Effect {
    pub spec: EffectSpec,
    pub bundle: Rc<Bundle>,
    pub layers: Vec<Layer>,
    /// Its cards are drawn at `scale * card + shift`.
    pub shift: V3,
    pub scale: f64,
    sim: Simulation,
    anchor: Anchor,
    began: bool,
}

impl Effect {
    /// None when the file cannot be played.
    pub fn new(
        bundle: Rc<Bundle>,
        spec: EffectSpec,
        owner: Option<&ModelExtras>,
        body: Option<&ModelExtras>,
    ) -> Option<Self> {
        let sim = Simulation::new(&bundle).ok()?;
        let anchor = Anchor::new(&bundle, owner, body, spec.placement);
        let (layers, scale) = (layers(&bundle, &sim), spec.placement.s);
        Some(Self { spec, layers, shift: V3::ZERO, scale, sim, anchor, began: false, bundle })
    }

    /// Goes on by `dt` seconds with the models where they are now, and writes its cards as the camera sees them. The
    /// first time it runs ahead, so that it opens as the game shows it. `now` is a clock in milliseconds.
    pub fn step(
        &mut self,
        dt: f64,
        scene: &Scene,
        owner: &Figure,
        body: Option<&Figure>,
        camera: &Camera,
        now: &dyn Fn() -> f64,
    ) {
        let root = |figure: &Figure| scene.get(figure.actor.root).map(|node| m(node.world));
        let bone = |whose: Whose, name: &str| {
            let figure = match whose {
                Whose::Owner => Some(owner),
                Whose::Body => body,
            };
            Some(m(scene.get(figure?.node(scene, name)?)?.world))
        };
        let extent = owner.extent(scene);
        let pose = Pose { owner: root(owner), body: body.and_then(root), bounds: extent.bounds(), bone: &bone };
        self.anchor.update(&mut self.sim, &pose);

        // What moves with its bones is not where its mesh is at rest, so only what is stiff can be hit.
        let ray = |from: V3, way: V3, far: f64| {
            let ray = Ray { from: vec(from), way: vec(way) };
            ray.cuboid(extent.low, extent.high).filter(|at| f64::from(*at) <= far)?;
            let hit = scene.hits(&ray, owner.actor.root).into_iter().find(|hit| f64::from(hit.distance) <= far)?;
            Some((v(hit.point), v(hit.normal)))
        };
        let stage = OnModel { anchor: &self.anchor, ray: (!owner.is_skinned()).then_some(&ray) };
        if self.began {
            self.sim.advance(dt, &stage);
        } else {
            self.began = true;
            self.sim.settle();
            let (seconds, until) = (self.sim.steady_seconds(), now() + AHEAD_MS);
            self.sim.warm_up(seconds, &stage, || now() < until);
        }
        let eye = Eye { at: v(camera.at), turn: q(camera.rot) };
        self.layers.iter_mut().for_each(|layer| layer.update(&self.sim, &eye));
        self.shift = grown(&self.sim, self.scale);
    }

    /// Whether it needs a picture of what is behind it: how far that is, and how it looks.
    pub fn needs(&self) -> [bool; 2] {
        [self.layers.iter().any(|layer| layer.look.soft), self.layers.iter().any(|layer| layer.look.refract)]
    }
}
