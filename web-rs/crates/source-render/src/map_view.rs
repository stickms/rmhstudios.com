//! A map made drawable from bytes a host hands in: it says which files it wants, takes them one by one in any order,
//! and draws from a camera. It fetches nothing.
//!
//! ```ignore
//! let mut view = MapView::new(Arc::new(parse_bsp(&bsp)?), Some(Arc::new(MapManifest::parse(&json)?)));
//! // Each frame:
//! for file in view.wanted() { host_fetches(file) }          // relative to the game's asset folder
//! view.give(&file, bytes);                                  // `None` for one that could not be had
//! view.set_camera(eye, angles, 90.0);
//! view.draw(&mut renderer, canvas, time);
//! ```

use crate::Detail;
use crate::camera::SourceCamera;
use crate::entities::model_asset::ModelIndexEntry;
use crate::manifest::MapManifest;
use crate::world::{WorldOptions, WorldRenderer};
use source_formats::bsp::BspFile;
use source_formats::math::{QAngle, Vec3};
use source_formats::model::Model;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Where the model channel says which GLB a model is.
pub const MODEL_INDEX: &str = "mdl/index.json";

pub struct MapView {
    /// Game things go under `world.root` and `world.viewmodel_root`.
    pub scene: gl::Scene,
    pub world: WorldRenderer,
    pub camera: SourceCamera,
    /// Zero or less: as the camera's.
    pub viewmodel_fov: f64,
    index: Option<HashMap<String, ModelIndexEntry>>,
    /// The prop models a GLB file is, once the index names it.
    glbs: HashMap<String, Vec<String>>,
    asked: HashSet<String>,
    outstanding: HashSet<String>,
    out: Vec<String>,
}

impl MapView {
    pub fn new(bsp: Arc<BspFile>, manifest: Option<Arc<MapManifest>>) -> MapView {
        MapView::with(bsp, manifest, &WorldOptions::default())
    }

    /// The same with options: whether the sun reaches a static prop, for one.
    pub fn with(bsp: Arc<BspFile>, manifest: Option<Arc<MapManifest>>, options: &WorldOptions) -> MapView {
        let mut scene = gl::Scene::default();
        // No address: textures wait for their bytes.
        let world = WorldRenderer::new(&mut scene, bsp, manifest, None, "", options);
        let mut view = MapView {
            scene,
            world,
            camera: SourceCamera::default(),
            viewmodel_fov: 0.0,
            index: None,
            glbs: HashMap::new(),
            asked: HashSet::new(),
            outstanding: HashSet::new(),
            out: Vec::new(),
        };
        if !view.world.props.wanted().is_empty() {
            view.ask(MODEL_INDEX.to_owned());
        }
        view
    }

    fn ask(&mut self, file: String) {
        if self.asked.insert(file.clone()) {
            self.outstanding.insert(file.clone());
            self.out.push(file);
        }
    }

    /// The files not yet asked for, relative to the game's asset folder. More come as others arrive.
    pub fn wanted(&mut self) -> Vec<String> {
        for file in self.world.take_wanted_textures() {
            self.ask(file);
        }
        std::mem::take(&mut self.out)
    }

    /// How many files were asked for and have not come.
    pub fn waiting(&self) -> usize {
        self.outstanding.len()
    }

    /// The bytes of a file that was wanted; `None` when it could not be had.
    pub fn give(&mut self, file: &str, bytes: Option<&[u8]>) {
        if !self.outstanding.remove(file) {
            return;
        }
        if file == MODEL_INDEX {
            let index = bytes.and_then(|b| serde_json::from_slice(b).ok()).unwrap_or_default();
            self.index = Some(index);
            self.ask_models();
        } else if let Some(models) = self.glbs.remove(file) {
            let model = bytes.and_then(|b| Model::from_glb(b).ok());
            for path in models {
                match &model {
                    Some(model) => self.world.add_prop_model(&mut self.scene, None, &path, model),
                    None => self.world.props.fail_model(),
                }
            }
        } else {
            self.world.give_texture(&mut self.scene, file, bytes);
        }
    }

    fn ask_models(&mut self) {
        for path in self.world.props.wanted() {
            let glb = self.index.as_ref().and_then(|i| i.get(&path)).and_then(|e| e.glb.as_deref());
            let Some(glb) = glb else {
                self.world.props.fail_model();
                continue;
            };
            let file = if glb.starts_with("mdl/") { glb.to_owned() } else { format!("mdl/{glb}") };
            self.glbs.entry(file.clone()).or_default().push(path);
            self.ask(file);
        }
    }

    /// The eye: a Source point, view angles and horizontal field of view (at 4:3; zero keeps the last).
    pub fn set_camera(&mut self, eye: Vec3, angles: QAngle, fov: f64) {
        self.camera.set(eye, angles, fov);
    }

    /// Holds the map to a quality step.
    pub fn set_detail(&mut self, detail: &Detail) {
        self.world.set_detail(&mut self.scene, detail);
    }

    /// Where a brush entity (`*model`) is now.
    pub fn set_brush(&mut self, model: usize, origin: Vec3, angles: QAngle, visible: bool) {
        self.world.set_entity_transform(&mut self.scene, model, origin, angles);
        self.world.set_visible(&mut self.scene, model, visible);
    }

    /// The picture of this moment, for a renderer to draw of [`MapView::scene`].
    pub fn frame(&mut self, time: f64) -> gl::Frame {
        self.world.update(&mut self.scene, &self.camera, time);
        self.world.frame(&self.scene, &self.camera, self.viewmodel_fov)
    }

    /// False when nothing could be drawn ([`gl::Renderer::draw`]).
    #[cfg(target_arch = "wasm32")]
    pub fn draw(&mut self, renderer: &mut gl::Renderer, on: &kit::browser::Canvas, time: f64) -> bool {
        self.camera.aspect = on.width / on.height.max(1.0);
        let frame = self.frame(time);
        renderer.draw(on, &mut self.scene, &frame)
    }
}
