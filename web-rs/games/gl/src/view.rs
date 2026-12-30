//! What is drawn, from where, and what happens to the picture after.

use glam::{Vec3, Vec4};

use crate::camera::Camera;
use crate::material::Shader;
use crate::pool::Id;
use crate::scene::Node;
use crate::texture::Texture;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Fog {
    #[default]
    None,
    /// `Fog(color, near, far)`.
    Linear { color: Vec3, near: f32, far: f32 },
    /// `FogExp2(color, density)`.
    Dense { color: Vec3, density: f32 },
}

/// What light the surroundings throw on standard materials, and what they mirror.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Environment {
    #[default]
    None,
    /// Everything under this node, seen once from the world's middle (three.js's `PMREMGenerator.fromScene`, drei's
    /// `Lightformer`s). It need not be under the view's root. It is drawn again when `Renderer::surroundings_changed`
    /// is called.
    Of(Id<Node>),
    /// A picture of the whole sphere, twice as wide as high.
    Round(Id<Texture>),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Clear {
    /// Nothing: drawn over the view before it, its depth too.
    None,
    /// Over the view before, in front of all of it: a weapon in the hand, a scene after a sky of its own.
    Depth,
    #[default]
    Black,
    Color(Vec3),
    /// To see the page behind the canvas.
    Transparent,
}

#[derive(Clone, Copy, Debug)]
pub struct View {
    /// What of the scene: this node and all under it.
    pub root: Id<Node>,
    pub camera: Camera,
    pub clear: Clear,
    pub fog: Fog,
    pub environment: Environment,
    pub environment_strength: f32,
    /// Only nodes that share a bit with it (`Node::layers`).
    pub layers: u32,
    /// Left, bottom, width, height of the canvas, 0 to 1. None: all of it.
    pub part: Option<Vec4>,
    /// Draws into a `Texture::target` and not on the canvas: a mirror, a mini map. Such views come first.
    pub into: Option<Id<Texture>>,
    /// A plane (normal and distance) in front of which all is left out: for a mirror.
    pub cut: Option<Vec4>,
}

impl View {
    pub fn new(root: Id<Node>, camera: Camera) -> Self {
        Self {
            root,
            camera,
            clear: Clear::Black,
            fog: Fog::None,
            environment: Environment::None,
            environment_strength: 1.0,
            layers: 1,
            part: None,
            into: None,
            cut: None,
        }
    }
    pub fn clear(mut self, clear: Clear) -> Self {
        self.clear = clear;
        self
    }
    pub fn fog(mut self, fog: Fog) -> Self {
        self.fog = fog;
        self
    }
    pub fn environment(mut self, of: Environment, strength: f32) -> Self {
        (self.environment, self.environment_strength) = (of, strength);
        self
    }
    pub fn into(mut self, target: Id<Texture>) -> Self {
        self.into = Some(target);
        self
    }
}

/// How light becomes a screen's colours. All but `None` as three.js has them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    None,
    /// `ACESFilmicToneMapping`, which React Three Fiber sets by itself.
    Aces,
    Reinhard,
    AgX,
    Neutral,
}

/// `UnrealBloomPass(size, strength, radius, threshold)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bloom {
    pub strength: f32,
    pub radius: f32,
    pub threshold: f32,
}

/// What is done to the whole picture. With all of it off, the picture goes straight to the canvas, which is the
/// quickest and what a weak device should have.
#[derive(Clone, Debug, Default)]
pub struct Post {
    pub bloom: Option<Bloom>,
    /// Darkness in corners and folds: strength, and reach in the world's units.
    pub corners: Option<(f32, f32)>,
    /// Darker towards the edges, 0 to 1.
    pub vignette: f32,
    /// Red and blue drawn apart towards the edges, in parts of the width.
    pub fringe: f32,
    /// Noise of film, 0 to 1.
    pub grain: f32,
    /// Smooths edges in the finished picture; for when `Quality::samples` is 0.
    pub fxaa: bool,
    /// Passes of a game's own, in light, before tone mapping: `Shader::whole("", fragment)`, whose fragment shader
    /// has `uniform sampler2D uPicture, uDepth; in vec2 vUv;`, and values from the scene's uniforms.
    pub passes: Vec<Id<Shader>>,
}

/// One picture on the canvas.
#[derive(Clone, Debug)]
pub struct Frame {
    /// Drawn in this order.
    pub views: Vec<View>,
    pub tone: Tone,
    /// `toneMappingExposure`.
    pub exposure: f32,
    pub post: Post,
}

impl Frame {
    pub fn of(view: View) -> Self {
        Self { views: vec![view], tone: Tone::None, exposure: 1.0, post: Post::default() }
    }
    pub fn and(mut self, view: View) -> Self {
        self.views.push(view);
        self
    }
    pub fn tone(mut self, tone: Tone, exposure: f32) -> Self {
        (self.tone, self.exposure) = (tone, exposure);
        self
    }
    pub fn bloom(mut self, strength: f32, radius: f32, threshold: f32) -> Self {
        self.post.bloom = Some(Bloom { strength, radius, threshold });
        self
    }
}
