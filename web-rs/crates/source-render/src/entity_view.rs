//! The entities of a match made drawable from bytes a host hands in: models, their animation packs, the loadout's
//! parts, particle bundles and pictures. It draws into a [`MapView`]'s scene and fetches nothing.
//!
//! ```ignore
//! let mut entities = EntityView::new(&mut map);
//! // Each frame:
//! entities.renderer.frame(info, states, view_model, &data, Some(&map.world));   // and `effect`, `death`
//! for file in entities.wanted() { host_fetches(file) }
//! entities.give(&mut map, &file, bytes);
//! entities.draw(&mut map);                                                        // before `map.draw`
//! ```
//!
//! A file is named from the game's asset folder, but for `loadout/<name>.glb`: that is `<name>.glb` of the loadout's
//! model channel (`/api/tf2-loadout/models/`).

use crate::Detail;
use crate::entities::gl_draw::GlEntities;
use crate::entities::loadout_models::LoadoutPart;
use crate::entities::model_asset::{ModelAsset, ModelIndexEntry};
use crate::entities::renderer::EntityRenderer;
use crate::map_view::{MODEL_INDEX, MapView};
use crate::particle_library::ParticleLibrary;
use source_formats::fs::MemorySource;
use source_formats::model::Model;
use std::collections::{HashMap, HashSet};

/// A model whose files are on their way.
#[derive(Default)]
struct Coming {
    glb: String,
    anims: Option<String>,
    got: HashMap<String, Option<Vec<u8>>>,
}

pub struct EntityView {
    pub renderer: EntityRenderer<ParticleLibrary>,
    gl: GlEntities,
    /// By MDL path.
    coming: HashMap<String, Coming>,
    /// Asked for before the index came.
    unnamed: Vec<String>,
    asked: HashSet<String>,
    outstanding: HashSet<String>,
    out: Vec<String>,
}

fn under_mdl(file: &str) -> String {
    if file.starts_with("mdl/") { file.to_owned() } else { format!("mdl/{file}") }
}

impl EntityView {
    pub fn new(map: &mut MapView) -> EntityView {
        EntityView {
            renderer: EntityRenderer::new(Some(ParticleLibrary::default())),
            gl: GlEntities::new(map.world.root, map.world.viewmodel_root, ""),
            coming: HashMap::new(),
            unnamed: Vec::new(),
            asked: HashSet::new(),
            outstanding: HashSet::new(),
            out: Vec::new(),
        }
    }

    /// Holds the entities and their effects to a quality step; the map has its own [`MapView::set_detail`].
    pub fn set_detail(&mut self, map: &mut MapView, detail: &Detail) {
        self.gl.limit_textures(&mut map.scene, detail.max_texture_size, detail.anisotropy);
        self.renderer.effects.budget = detail.particles.max(1);
    }

    fn ask(&mut self, file: String) {
        if self.asked.insert(file.clone()) {
            self.outstanding.insert(file.clone());
            self.out.push(file);
        }
    }

    /// The files not yet asked for. More come as others arrive and as entities appear.
    pub fn wanted(&mut self) -> Vec<String> {
        self.unnamed.extend(self.renderer.models.take_wanted());
        if !self.unnamed.is_empty() {
            if self.renderer.models.index_loaded() {
                for mdl in std::mem::take(&mut self.unnamed) {
                    self.ask_model(mdl);
                }
            } else {
                self.ask(MODEL_INDEX.to_owned());
            }
        }
        for name in self.renderer.loadout.take_wanted() {
            self.ask(format!("loadout/{name}.glb"));
        }
        if let Some(particles) = &mut self.renderer.effects.particles {
            for file in particles.take_wanted() {
                self.ask(file);
            }
        }
        for file in self.gl.take_wanted_textures() {
            self.ask(file);
        }
        std::mem::take(&mut self.out)
    }

    /// How many files were asked for and have not come.
    pub fn waiting(&self) -> usize {
        self.outstanding.len()
    }

    fn ask_model(&mut self, mdl: String) {
        let Some((glb, anims)) = self.renderer.models.entry(&mdl).and_then(|e| Some((e.glb.clone()?, e.anims.clone())))
        else {
            self.renderer.models.insert(&mdl, None);
            return;
        };
        let (glb, anims) = (under_mdl(&glb), anims.as_deref().map(under_mdl));
        // A file another model was already given is asked for anew.
        for file in [Some(&glb), anims.as_ref()].into_iter().flatten() {
            if !self.outstanding.contains(file) {
                self.asked.remove(file);
            }
            self.ask(file.clone());
        }
        self.coming.insert(mdl, Coming { glb, anims, got: HashMap::new() });
    }

    /// The bytes of a file that was wanted; `None` when it could not be had. One that was not is left alone.
    pub fn give(&mut self, map: &mut MapView, file: &str, bytes: Option<&[u8]>) {
        if !self.outstanding.remove(file) {
            return;
        }
        if file == MODEL_INDEX {
            let index: HashMap<String, ModelIndexEntry> =
                bytes.and_then(|b| serde_json::from_slice(b).ok()).unwrap_or_default();
            self.renderer.models.set_index(index);
            return;
        }
        if let Some(name) = file.strip_prefix("loadout/").and_then(|f| f.strip_suffix(".glb")) {
            let part = bytes.and_then(|b| Model::from_glb(b).ok()).map(|m| LoadoutPart::new(name, m));
            self.renderer.loadout.insert(name, part);
            return;
        }
        if self.renderer.effects.particles.as_mut().is_some_and(|p| p.give(file, bytes)) {
            return;
        }
        let mut done = Vec::new();
        for (mdl, coming) in &mut self.coming {
            if coming.glb == file || coming.anims.as_deref() == Some(file) {
                coming.got.insert(file.to_owned(), bytes.map(<[u8]>::to_vec));
                if coming.got.len() == 1 + usize::from(coming.anims.is_some()) {
                    done.push(mdl.clone());
                }
            }
        }
        if done.is_empty() {
            self.gl.give_texture(&mut map.scene, file, bytes);
        }
        for mdl in done {
            let Some(coming) = self.coming.remove(&mdl) else { continue };
            let bytes_of = |file: &str| coming.got.get(file).and_then(Option::as_deref);
            let model = bytes_of(&coming.glb).and_then(|b| Model::from_glb(b).ok()).map(|mut model| {
                if let Some(pack) = coming.anims.as_deref().and_then(bytes_of)
                    && let Err(e) = model.add_anim_pack(pack)
                {
                    // It is drawn in its bind pose.
                    eprintln!("{mdl}: {e:?}");
                }
                ModelAsset::new(&mdl, model)
            });
            self.renderer.models.insert(&mdl, model);
        }
    }

    /// Puts this moment's entities and effects into the map's scene, as seen by its camera.
    pub fn draw(&mut self, map: &mut MapView) {
        self.gl.look(&map.camera);
        self.gl.begin();
        let files = MemorySource::default();
        self.renderer.draw(&mut self.gl.painter(&mut map.scene, &files));
        self.gl.end(&mut map.scene);
    }
}
