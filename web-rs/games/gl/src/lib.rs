//! A small WebGL 2 renderer for the games that drew with three.js (docs/rust-games.md, "Three dimensions").
//!
//! - [`math`]: vectors, matrices, the camera, colours. Plain Rust.
//! - [`geo`]: the shapes three.js has by name. Plain Rust.
//! - [`scene`]: what a frame is drawn with: materials, lights, fog, instances, the effects over it. Plain data, so a
//!   game can decide all of it (and test it) without a browser.
//! - `render` (wasm only): the [`Renderer`].
//!
//! A frame, with nothing kept between frames but meshes, textures and programs:
//!
//! ```ignore
//! let gl = Renderer::new(&canvas.gl(&[("alpha", false), ("antialias", false)])?)?;  // once per canvas element
//! let cube = gl.mesh(&geo::cuboid(1.0, 1.0, 1.0));                                 // once
//! gl.begin(width_px, height_px, &frame);                                            // each frame
//! gl.draw(cube, &Material::lit(Color::hex(0x2b6cff)), &instances);
//! gl.end(&post);
//! ```
//!
//! Draws with [`Blend::Opaque`] happen as they are asked for; the others are kept and drawn after them, the farthest
//! first (by the first instance's place). Colours are linear: [`math::Color::hex`] reads a `0xrrggbb` as three.js does.

pub mod geo;
pub mod math;
#[cfg(target_arch = "wasm32")]
mod render;
pub mod scene;
#[cfg(target_arch = "wasm32")]
mod shaders;

#[cfg(target_arch = "wasm32")]
pub use render::{MeshId, ProgramId, Renderer, TextureId};
pub use scene::{Blend, Bloom, Camera, Fog, Frame, Instances, Light, Material, Post, Side, Wrap};
#[cfg(not(target_arch = "wasm32"))]
mod ids {
    /// A mesh the renderer holds.
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct MeshId(pub usize);
    /// A texture it holds.
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct TextureId(pub usize);
    /// A program a game wrote.
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct ProgramId(pub usize);
}
#[cfg(not(target_arch = "wasm32"))]
pub use ids::{MeshId, ProgramId, TextureId};
