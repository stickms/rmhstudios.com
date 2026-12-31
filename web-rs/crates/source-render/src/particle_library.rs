//! The game's particle bundles from bytes a host hands in (`ParticleLibrary` of render/entities/effects.ts), played by
//! the loadout's simulation. Files are named from the game's asset folder: `particles/index.json`,
//! `particles/effects/<sha>.json`; a bundle's pictures are asked for by whoever draws them.

use crate::particles::{CardBatch, CardPicture, ControlPoint, Loaded, ParticleSim, ParticleSource, UNUSUAL_PREFIX};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use tf2_loadout::math::{V3, quat, v3};
use tf2_loadout::particles::bundle::{Manifest, Texture, is_safe};
use tf2_loadout::particles::draw::{Layer, layers};
use tf2_loadout::particles::{Bundle, Eye, Nothing, Simulation};

pub const INDEX: &str = "particles/index.json";
/// Files of the loadout's particle channel (`/api/tf2-loadout/particles/`) are named so.
pub const LOADOUT: &str = "unusual/";
const MANIFEST: &str = "unusual/manifest.json";

#[derive(serde::Deserialize)]
struct Index {
    systems: HashMap<String, String>,
}

#[derive(Default)]
pub struct ParticleLibrary {
    /// `None` until it came; empty when it could not be had.
    index: Option<HashMap<String, String>>,
    /// The unusual effects', the same way.
    manifest: Option<Manifest>,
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
        } else if file == MANIFEST {
            self.manifest = Some(bytes.and_then(|b| serde_json::from_slice(b).ok()).unwrap_or_default());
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
        let (folder, path) = if let Some(effect) = system.strip_prefix(UNUSUAL_PREFIX) {
            let Some(manifest) = &self.manifest else {
                self.ask(MANIFEST);
                return Loaded::Loading;
            };
            (LOADOUT, manifest.effects.get(effect).filter(|path| is_safe(path)))
        } else {
            let Some(index) = &self.index else {
                self.ask(INDEX);
                return Loaded::Loading;
            };
            ("particles/", index.get(system))
        };
        let Some(path) = path else { return Loaded::Missing };
        let file = [folder, path].concat();
        match self.bundles.get(&file) {
            None => {
                self.ask(&file);
                Loaded::Loading
            }
            Some(None) => Loaded::Missing,
            Some(Some(bundle)) => Sim::new(bundle.clone(), folder).map_or(Loaded::Missing, Loaded::Ready),
        }
    }
}

/// One running system.
pub struct Sim {
    /// Where its pictures are.
    folder: &'static str,
    bundle: Rc<Bundle>,
    play: Simulation,
    layers: RefCell<Vec<Layer>>,
    /// The points as the entities set them; handed on before each step.
    points: Vec<(usize, ControlPoint)>,
}

impl Sim {
    fn new(bundle: Rc<Bundle>, folder: &'static str) -> Option<Sim> {
        let play = Simulation::new(&bundle).ok()?;
        let layers = RefCell::new(layers(&bundle, &play));
        Some(Sim { folder, bundle, play, layers, points: Vec::new() })
    }

    fn picture(&self, of: &Texture, path: &str, data: bool) -> Option<CardPicture> {
        is_safe(path).then(|| CardPicture {
            file: [self.folder, path].concat(),
            data,
            repeats: of.repeats(),
            nearest: of.nearest(),
            mips: of.mipmaps(),
        })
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
            // As in the TypeScript, what bends the picture behind it is not drawn.
            if layer.cards.is_empty() || layer.look.refract {
                continue;
            }
            let Some(material) = self.bundle.materials.get(layer.material.as_str()) else { continue };
            let look = &layer.look;
            let picture = |name: Option<&str>, frame: f64, data: bool| {
                let texture = material.textures.get(name?)?;
                self.picture(texture, texture.frame(frame)?, data)
            };
            let base = look.base.and_then(|name| material.textures.get(name));
            let frames = base.filter(|of| of.frames.len() > 1).into_iter();
            out.push(CardBatch {
                pictures: [
                    picture(look.base, layer.moving.frame, look.green_alpha),
                    picture(look.second, 0.0, false),
                    picture(look.ramp, 0.0, false),
                ],
                ahead: frames
                    .flat_map(|of| of.frames.iter().filter_map(|path| self.picture(of, path, look.green_alpha)))
                    .collect(),
                look: look.clone(),
                scroll: layer.moving.scroll,
                alpha: layer.moving.alpha,
                cards: layer.cards.clone(),
            });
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
