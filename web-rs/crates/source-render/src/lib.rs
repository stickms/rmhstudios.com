//! What is drawn (lib/tf2-game/render). The scene and the trait are here and need no browser; the drawing goes on
//! `web-rs/games/gl`, and only for wasm32. See docs/rust-source.md.

pub mod camera;
pub mod coords;
pub mod geometry;
pub mod lighting;
pub mod lightmap;
pub mod manifest;
pub mod matrix;
pub mod model_axes;
pub mod entities;
pub mod particles;
pub mod scene;

use source_formats::bsp::BspFile;
use source_formats::fs::AssetSource;
use source_sim::events::EffectEvent;

/// What the client draws with. A test or a server's spectator needs no canvas to implement it.
pub trait Renderer {
    /// Takes a new map; what the last one held is let go.
    fn load_map(&mut self, map: &BspFile, assets: &dyn AssetSource) -> Result<(), String>;
    /// Starts an effect (particles, tracers, decals, shake).
    fn effect(&mut self, effect: &EffectEvent);
    /// Draws one frame.
    fn render(&mut self, scene: &scene::Scene);
}
