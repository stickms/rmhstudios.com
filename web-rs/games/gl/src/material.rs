//! How a surface takes the light, and shaders of a game's own.

use glam::{Mat4, Vec2, Vec3, Vec4};

use crate::pool::Id;
use crate::texture::Texture;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// `MeshStandardMaterial`: lights, shadow, environment.
    #[default]
    Standard,
    /// `MeshBasicMaterial`: its own colour in any light.
    Basic,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Front,
    Back,
    Both,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blend {
    /// Solid. `opacity` does nothing.
    #[default]
    None,
    /// `transparent: true`. Drawn after what is solid, from far to near.
    Alpha,
    /// `AdditiveBlending`.
    Add,
    Multiply,
    /// Adds light and leaves the canvas's opacity: for a canvas that lies over a page.
    Light,
    /// [`Alpha`](Self::Alpha) of a colour that has its opacity in it.
    Over,
    /// [`Add`](Self::Add) of a colour that has its opacity in it.
    Sum,
    /// Twice the product: grey leaves things as they are.
    Double,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    F(f32),
    I(i32),
    V2(Vec2),
    V3(Vec3),
    V4(Vec4),
    M4(Mat4),
    /// `uniform sampler2D` (or `samplerCube`, `sampler2DArray`, as the texture is). One not yet loaded reads as white.
    Tex(Id<Texture>),
    /// `uniform float name[n]` and the like.
    Fs(Vec<f32>),
    V3s(Vec<Vec3>),
    V4s(Vec<Vec4>),
}

macro_rules! from {
    ($($name:ident $of:ty),+) => { $(impl From<$of> for Value { fn from(v: $of) -> Self { Self::$name(v) } })+ };
}
from!(F f32, I i32, V2 Vec2, V3 Vec3, V4 Vec4, M4 Mat4, Tex Id<Texture>, Fs Vec<f32>, V3s Vec<Vec3>, V4s Vec<Vec4>);

/// Values for a shader by the names it has for them. A material, a node and the whole scene may each have some; the
/// nearest one wins (node, material, `shared`, scene).
#[derive(Clone, Debug, Default)]
pub struct Uniforms(pub Vec<(&'static str, Value)>);

impl Uniforms {
    pub fn set(&mut self, name: &'static str, value: impl Into<Value>) {
        let value = value.into();
        match self.0.iter_mut().find(|(had, _)| *had == name) {
            Some(had) => had.1 = value,
            None => self.0.push((name, value)),
        }
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        self.0.iter().find(|(had, _)| *had == name).map(|(_, value)| value)
    }

    pub fn with(mut self, name: &'static str, value: impl Into<Value>) -> Self {
        self.set(name, value);
        self
    }
}

/// GLSL 300 es of a game's own. Either pieces that go into the standard or basic look at the places named here, or
/// the two `main`s whole. No `#version`, no `precision`: they are written before it.
///
/// Every shader may use, without declaring them:
///
/// - `uniform mat4 uView, uProj; uniform vec3 uEye; uniform vec2 uScreen;` (in pixels)
/// - in the vertex shader `in vec3 aPosition, aNormal; in vec2 aUv; in vec4 aColor;`, `uniform mat4 uModel;`, and
///   `mat4 model()`: from the mesh to the world, instance and bones included. `in vec4 aTint, aData;` are the
///   instance's color and data
/// - `vec3 toneAndEncode(vec3 light)`: what a whole fragment shader ends with. Under post effects it gives the light
///   back as it is
/// - `out vec4 outColor;` in the fragment shader
///
/// Its own `in` attributes are [`Geometry::extra`](crate::Geometry), its own uniforms [`Uniforms`]; those it declares.
#[derive(Clone, Debug, Default)]
pub struct Shader {
    /// Lines `#define`d before all else.
    pub defines: Vec<&'static str>,
    /// Both `main`s: (vertex, fragment). The pieces below are then not used.
    pub whole: Option<(String, String)>,
    /// Before `main` in the vertex shader: `in`, `out`, `uniform`, functions.
    pub vertex_head: String,
    /// Changes `vec3 position, normal;` (in the mesh's own space; instance and bones come after). Runs in the shadow
    /// pass too.
    pub vertex: String,
    /// After the corner is placed: `vec3 vWorld;` is where, and may be changed. Runs in the shadow pass too.
    pub vertex_world: String,
    pub fragment_head: String,
    /// Changes `vec4 base;` (colour and opacity), `float rough, metal; vec3 glow;`. Has `vWorld`, `vUv`, `vColor`,
    /// `vTint`, `vData`.
    pub color: String,
    /// Changes `vec3 normal;`, in world space.
    pub normal: String,
    /// Changes `vec3 direct, shine, ambient, mirror;`: diffuse and specular light of the lamps, diffuse and specular
    /// light of the surroundings, each already times the surface's colour.
    pub light: String,
    /// Changes `vec3 light;`, all of it together, before the fog.
    pub output: String,
    /// In place of the fog: changes `vec3 light;`. Has `float depth;` and `uniform vec3 uFogColor; uniform vec4 uFog;`
    /// (density, near, far, and 1 linear, 2 squared, 0 none).
    pub fog: String,
}

impl Shader {
    pub fn whole(vertex: impl Into<String>, fragment: impl Into<String>) -> Self {
        Self { whole: Some((vertex.into(), fragment.into())), ..Self::default() }
    }
}

/// Fields may be set by hand; the methods are for the usual ones.
#[derive(Clone, Debug)]
pub struct Material {
    pub look: Look,
    pub color: Vec3,
    pub opacity: f32,
    pub roughness: f32,
    pub metalness: f32,
    /// With its intensity in it.
    pub emissive: Vec3,
    pub map: Option<Id<Texture>>,
    /// Tangent space, as glTF has it. Its strength in `normal_scale`.
    pub normal_map: Option<Id<Texture>>,
    pub normal_scale: f32,
    /// Heights, by the red channel.
    pub bump_map: Option<Id<Texture>>,
    pub bump_scale: f32,
    /// Roughness in green, metalness in blue, as glTF has it.
    pub rough_map: Option<Id<Texture>>,
    /// Shade in the surroundings' light, in red.
    pub shade_map: Option<Id<Texture>>,
    pub emissive_map: Option<Id<Texture>>,
    /// `repeat` and `offset`: `uv * xy + zw`.
    pub uv: Vec4,
    /// `sheenColor` times `sheen`, of cloth.
    pub sheen: Vec3,
    pub sheen_roughness: f32,
    /// How much of the view's environment it mirrors.
    pub environment: f32,
    pub vertex_colors: bool,
    /// Each triangle flat, whatever its corners' normals are.
    pub flat: bool,
    /// `toneMapped: false` when not.
    pub toned: bool,
    pub fogged: bool,
    pub side: Side,
    pub blend: Blend,
    /// Leaves out what is less opaque than this.
    pub cutoff: f32,
    /// None: only what is solid does.
    pub writes_depth: Option<bool>,
    pub tests_depth: bool,
    /// (factor, units) of `polygonOffset`: for what lies on another surface.
    pub offset: (f32, f32),
    pub shader: Option<Id<Shader>>,
    pub uniforms: Uniforms,
    /// Values it has in common with other materials.
    pub shared: Option<Id<Uniforms>>,
    /// Nothing is drawn with it until the pictures in `uniforms` are there; else they read as white until then.
    pub waits: bool,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            look: Look::Standard,
            color: Vec3::ONE,
            opacity: 1.0,
            roughness: 1.0,
            metalness: 0.0,
            emissive: Vec3::ZERO,
            map: None,
            normal_map: None,
            normal_scale: 1.0,
            bump_map: None,
            bump_scale: 1.0,
            rough_map: None,
            shade_map: None,
            emissive_map: None,
            uv: Vec4::new(1.0, 1.0, 0.0, 0.0),
            sheen: Vec3::ZERO,
            sheen_roughness: 1.0,
            environment: 1.0,
            vertex_colors: false,
            flat: false,
            toned: true,
            fogged: true,
            side: Side::Front,
            blend: Blend::None,
            cutoff: 0.0,
            writes_depth: None,
            tests_depth: true,
            offset: (0.0, 0.0),
            shader: None,
            uniforms: Uniforms::default(),
            shared: None,
            waits: false,
        }
    }
}

impl Material {
    pub fn standard(color: Vec3) -> Self {
        Self { color, ..Self::default() }
    }
    pub fn basic(color: Vec3) -> Self {
        Self { look: Look::Basic, color, ..Self::default() }
    }
    /// A shader of the game's own.
    pub fn custom(shader: Id<Shader>) -> Self {
        Self { shader: Some(shader), ..Self::default() }
    }
    pub fn rough(mut self, roughness: f32) -> Self {
        self.roughness = roughness;
        self
    }
    pub fn metal(mut self, metalness: f32) -> Self {
        self.metalness = metalness;
        self
    }
    pub fn glow(mut self, emissive: Vec3) -> Self {
        self.emissive = emissive;
        self
    }
    pub fn map(mut self, map: Id<Texture>) -> Self {
        self.map = Some(map);
        self
    }
    /// `transparent: true, opacity`.
    pub fn clear(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self.blend = Blend::Alpha;
        self
    }
    pub fn blend(mut self, blend: Blend) -> Self {
        self.blend = blend;
        self
    }
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }
    pub fn flat(mut self) -> Self {
        self.flat = true;
        self
    }
    pub fn vertex_colors(mut self) -> Self {
        self.vertex_colors = true;
        self
    }
    pub fn shader(mut self, shader: Id<Shader>) -> Self {
        self.shader = Some(shader);
        self
    }
    pub fn set(mut self, name: &'static str, value: impl Into<Value>) -> Self {
        self.uniforms.set(name, value);
        self
    }
    /// `depthWrite`.
    pub fn depth(mut self, writes: bool) -> Self {
        self.writes_depth = Some(writes);
        self
    }
}
