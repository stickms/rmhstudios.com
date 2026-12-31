//! The 3D renderer of the games in Rust (docs/rust-games.md, "Three dimensions"): WebGL 2, and what our games ask of it.
//!
//! ```ignore
//! use gl::*;
//!
//! // Once. A `Scene` is a store: whatever it makes is named by an `Id`, which is a number and may be copied.
//! let mut scene = Scene::new();
//! let stage = scene.add(None, Node::group());                       // a root; several may live side by side
//! let cube = scene.geometry(shape::cuboid(1.0, 1.0, 1.0));
//! let red = scene.material(Material::standard(hex(0xe8604c)).rough(0.8));
//! let box_ = scene.add(stage, Node::mesh(cube, red).at(0.0, 1.0, 0.0).solid());
//! scene.add(stage, Node::light(Light::sun(hex(0xffffff) * 3.0).shadow(Shadow::square(2048, 20.0))).at(4.0, 9.0, 6.0));
//!
//! // Each frame, in `Game::frame`: change what moves.
//! scene[box_].rot = turn(0.0, time, 0.0);
//!
//! // In `Game::draw`: the view of it.
//! let camera = Camera::new(50.0, 0.1, 200.0).look(vec3(0.0, 3.0, 8.0), vec3(0.0, 1.0, 0.0));
//! self.renderer.draw(on, &mut scene, &Frame::of(View::new(stage, camera)).tone(Tone::Aces, 1.0).bloom(0.4, 0.5, 1.0));
//! ```
//!
//! What it looks like is what three.js's `MeshStandardMaterial` and `MeshBasicMaterial` look like, light units, tone
//! mapping and fog included: numbers are copied from the React page as they are. What differs:
//!
//! - A colour is linear light in a [`Vec3`]; [`hex`] reads `0xrrggbb` as three.js does. A light's or an emissive's
//!   intensity is multiplied into it.
//! - A rotation is a quaternion. [`turn`] is `rotation.set(x, y, z)`; [`turn_yxz`] is the same `'YXZ'`.
//! - Shaders work in world space, are GLSL 300 es, and a game's own are [`Shader`]s.
//! - Nothing is disposed by hand on the graphics card. Take a thing out of the scene and its memory goes too.
//!
//! Everything but [`Renderer`], [`texture::Picture`] and the network works in a plain `cargo test`.

mod anim;
mod camera;
mod geometry;
pub mod gltf;
mod light;
pub mod load;
mod material;
mod math;
mod particles;
mod pool;
mod quality;
mod ray;
mod scene;
pub mod shape;
pub mod texture;
mod view;

#[cfg(target_arch = "wasm32")]
mod render;

pub use anim::{Action, Clip, Mixer, Path, Smooth, Track};
pub use camera::Camera;
pub use geometry::{Attribute, Geometry, Topology};
pub use glam::{self, Mat3, Mat4, Quat, Vec2, Vec3, Vec4, vec2, vec3, vec4};
pub use light::{Light, Shadow};
pub use material::{Blend, Look, Material, Shader, Side, Uniforms, Value};
pub use math::{hex, lerp, place, smoothstep, srgb, turn, turn_yxz};
pub use particles::{Mote, Particles};
pub use pool::Id;
pub use quality::{Governor, Quality};
pub use ray::{Hit, Ray};
#[cfg(target_arch = "wasm32")]
pub use render::{Renderer, Stats};
pub use scene::{Instance, Instances, Node, Scene, Skin, What};
pub use texture::Texture;
pub use view::{Bloom, Clear, Environment, Fog, Frame, Post, Tone, View};
