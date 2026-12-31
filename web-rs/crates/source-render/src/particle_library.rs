//! The game's particle bundles from bytes a host hands in (`ParticleLibrary` of render/entities/effects.ts), played by
//! the loadout's simulation. Files are named from the game's asset folder: `particles/index.json`,
//! `particles/effects/<sha>.json`; a bundle's pictures are asked for by whoever draws them.

use crate::particles::{CardBatch, CardInstance, ControlPoint, Loaded, ParticleSim, ParticleSource};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use tf2_loadout::math::{V3, quat, v3};
use tf2_loadout::particles::draw::{Layer, STRIDE, layers};
use tf2_loadout::particles::{Bundle, Eye, Nothing, Simulation};

pub const INDEX: &str = "particles/index.json";

#[derive(serde::Deserialize)]
struct Index {
    systems: HashMap<String, String>,
}

#[derive(Default)]
pub struct ParticleLibrary {
    /// `None` until it came; empty when it could not be had.
    index: Option<HashMap<String, String>>,
    /// By file; `None` for one that could not be had.
    bundles: HashMap<String, Option<Rc<Bundle>>>,
    asked: HashSet<String>,
    wanted: Vec<String>,
}

impl ParticleLibrary {
    fn ask(&mut self, file: &str) {
        if self.asked.insert(file.to_owned()) {
            self.wanted.push(file.to_owned());
        }
    }

    pub fn take_wanted(&mut self) -> Vec<String> {
        std::mem::take(&mut self.wanted)
    }

    /// Takes a file it asked for; false for one that is not its own.
    pub fn give(&mut self, file: &str, bytes: Option<&[u8]>) -> bool {
        if !self.asked.contains(file) {
            return false;
        }
        if file == INDEX {
            let index: Option<Index> = bytes.and_then(|b| serde_json::from_slice(b).ok());
            self.index = Some(index.map(|i| i.systems).unwrap_or_default());
        } else {
            let bundle =
                bytes.and_then(|b| std::str::from_utf8(b).ok()).and_then(kit::json::read::<Bundle>).map(Rc::new);
            self.bundles.insert(file.to_owned(), bundle);
        }
        true
    }
}

impl ParticleSource for ParticleLibrary {
    type Sim = Sim;

    fn create(&mut self, system: &str) -> Loaded<Sim> {
        let Some(index) = &self.index else {
            self.ask(INDEX);
            return Loaded::Loading;
        };
        let Some(path) = index.get(system) else { return Loaded::Missing };
        let file = format!("particles/{path}");
        match self.bundles.get(&file) {
            None => {
                self.ask(&file);
                Loaded::Loading
            }
            Some(None) => Loaded::Missing,
            Some(Some(bundle)) => Sim::new(bundle.clone()).map_or(Loaded::Missing, Loaded::Ready),
        }
    }
}

/// One running system.
pub struct Sim {
    bundle: Rc<Bundle>,
    play: Simulation,
    layers: RefCell<Vec<Layer>>,
    /// The points as the entities set them; handed on before each step.
    points: Vec<(usize, ControlPoint)>,
}

impl Sim {
    fn new(bundle: Rc<Bundle>) -> Option<Sim> {
        let play = Simulation::new(&bundle).ok()?;
        let layers = RefCell::new(layers(&bundle, &play));
        Some(Sim { bundle, play, layers, points: Vec::new() })
    }

    fn texture(&self, layer: &Layer) -> Option<String> {
        let material = self.bundle.materials.get(layer.material.as_str())?;
        let texture = material.textures.get(layer.look.base?)?;
        let path = texture.frame(layer.moving.frame)?;
        tf2_loadout::particles::bundle::is_safe(path).then(|| format!("particles/{path}"))
    }
}

impl ParticleSim for Sim {
    fn point(&mut self, index: usize) -> &mut ControlPoint {
        let at = self.points.iter().position(|p| p.0 == index).unwrap_or_else(|| {
            self.points.push((index, ControlPoint::default()));
            self.points.len() - 1
        });
        &mut self.points[at].1
    }

    fn schema(&self, key: &str) -> Option<&str> {
        self.bundle.said(key)
    }

    fn advance(&mut self, dt: f64) {
        let at = |p: [f64; 3]| v3(p[0], p[1], p[2]);
        let turn = |q: [f64; 4]| quat(q[0], q[1], q[2], q[3]);
        for (index, from) in &self.points {
            let to = self.play.point(*index as i32);
            (to.position, to.rotation) = (at(from.position), turn(from.rotation));
        }
        self.play.advance(dt, &Nothing);
    }

    fn cards(&self, eye_at: [f64; 3], eye_turn: [f64; 4], out: &mut Vec<CardBatch>) {
        let [x, y, z, w] = eye_turn;
        let eye = Eye { at: V3::from(eye_at), turn: quat(x, y, z, w) };
        for layer in self.layers.borrow_mut().iter_mut() {
            layer.update(&self.play, &eye);
            if layer.cards.is_empty() {
                continue;
            }
            let over = layer.look.overbright as f32;
            let tint = layer.look.color.array().map(|c| c as f32);
            let instances = layer
                .cards
                .as_chunks::<STRIDE>()
                .0
                .iter()
                .map(|c| CardInstance {
                    middle: [c[0], c[1], c[2]],
                    right: [c[3], c[4], c[5]],
                    up: [c[6], c[7], c[8]],
                    // sRGB to linear light.
                    color: [
                        c[9].max(0.0).powf(2.2) * tint[0] * over,
                        c[10].max(0.0).powf(2.2) * tint[1] * over,
                        c[11].max(0.0).powf(2.2) * tint[2] * over,
                        c[12],
                    ],
                    uv: [c[13], c[14], c[15], c[16]],
                })
                .collect();
            out.push(CardBatch { texture: self.texture(layer), additive: layer.look.additive, instances });
        }
    }

    fn stop_emission(&mut self) {
        self.play.stop();
    }

    fn live_particles(&self) -> usize {
        self.play.live()
    }

    fn emitters_finished(&self) -> bool {
        self.play.ended()
    }

    fn reset(&mut self) {
        self.play.reset();
        self.points.clear();
    }
}
