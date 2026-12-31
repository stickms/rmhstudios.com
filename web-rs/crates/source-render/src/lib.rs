//! What is drawn (lib/tf2-game/render). The frame as the game gives it and the trait are in [`scene`] and here; the map
//! becomes a `gl::Scene` of `web-rs/games/gl`, which needs no browser until a `gl::Renderer` puts it on a canvas. See
//! docs/rust-source.md.

pub mod camera;
pub mod coords;
pub mod entities;
pub mod entity_view;
pub mod geometry;
pub mod lighting;
pub mod lightmap;
pub mod manifest;
pub mod map_view;
pub mod materials;
pub mod matrix;
pub mod model_axes;
pub mod panels;
pub mod particle_library;
pub mod particles;
pub mod props;
pub mod scene;
pub mod sky;
pub mod textures;
pub mod world;

use camera::SourceCamera;
use manifest::MapManifest;
use source_formats::bsp::BspFile;
use source_formats::fs::AssetSource;
use source_sim::events::EffectEvent;
use std::sync::Arc;

/// What a quality step holds the picture to (`tf2_client::quality::Plan`). Give it to [`map_view::MapView`] and
/// [`entity_view::EntityView`] before their first files are asked for, or at any time after: textures already sent are
/// sent again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Detail {
    /// The longest side of a texture from a file; 0: as it is.
    pub max_texture_size: u32,
    pub anisotropy: f32,
    /// Particle systems at once.
    pub particles: usize,
    /// Static props farther off (Source units) are not drawn; 0 leaves it to the map.
    pub prop_distance: f64,
}

impl Default for Detail {
    fn default() -> Self {
        Detail { max_texture_size: 0, anisotropy: 8.0, particles: particles::MAX_LIVE_SYSTEMS, prop_distance: 0.0 }
    }
}

/// What the client draws with. A test or a server's spectator needs no canvas to implement it.
pub trait Renderer {
    /// Takes a new map; what the last one held is let go.
    fn load_map(&mut self, map: &BspFile, assets: &dyn AssetSource) -> Result<(), String>;
    /// Starts an effect (particles, tracers, decals, shake).
    fn effect(&mut self, effect: &EffectEvent);
    /// Draws one frame.
    fn render(&mut self, scene: &scene::Scene);
}

/// The [`Renderer`] of the game: it keeps a `gl::Scene` and the frame to draw of it. The page then calls
/// `gl::Renderer::draw(canvas, &mut self.scene, frame)`.
#[derive(Default)]
pub struct SourceRenderer {
    pub scene: gl::Scene,
    pub world: Option<world::WorldRenderer>,
    pub camera: SourceCamera,
    pub frame: Option<gl::Frame>,
    /// The manifest of the map about to be loaded.
    pub manifest: Option<Arc<MapManifest>>,
    /// The address of the game's asset folder, ending in a slash.
    pub asset_url: String,
    /// Effects not yet taken by the particle systems.
    pub effects: Vec<EffectEvent>,
}

impl Renderer for SourceRenderer {
    fn load_map(&mut self, map: &BspFile, assets: &dyn AssetSource) -> Result<(), String> {
        if let Some(old) = self.world.take() {
            old.dispose(&mut self.scene);
        }
        self.frame = None;
        self.effects.clear();
        self.world = Some(world::WorldRenderer::new(
            &mut self.scene,
            Arc::new(map.clone()),
            self.manifest.clone(),
            Some(assets),
            &self.asset_url,
            &world::WorldOptions::default(),
        ));
        Ok(())
    }

    fn effect(&mut self, effect: &EffectEvent) {
        self.effects.push(effect.clone());
    }

    fn render(&mut self, scene: &scene::Scene) {
        let Some(world) = &mut self.world else { return };
        let view = &scene.view;
        self.camera.set(view.origin, view.angles, view.fov);
        for b in &scene.brushes {
            world.set_entity_transform(&mut self.scene, b.model, b.origin, b.angles);
            world.set_visible(&mut self.scene, b.model, b.visible);
        }
        world.update(&mut self.scene, &self.camera, scene.time);
        self.frame = Some(world.frame(&self.scene, &self.camera, view.viewmodel_fov));
    }
}
