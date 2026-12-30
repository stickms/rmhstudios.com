//! What a frame is drawn with, as data.

use crate::TextureId;
use crate::math::{Color, Mat4, Vec3};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Blend {
    /// Drawn at once.
    #[default]
    Opaque,
    /// Over what is there, by its opacity.
    Alpha,
    /// Added to what is there.
    Additive,
}

/// Which faces are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Side {
    #[default]
    Front,
    Back,
    Both,
}

/// Past a texture's edge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Wrap {
    #[default]
    Clamp,
    Repeat,
}

/// `MeshStandardMaterial` (lit) and `MeshBasicMaterial` (unlit).
#[derive(Clone, Copy, Debug)]
pub struct Material {
    pub lit: bool,
    pub color: Color,
    pub opacity: f32,
    pub roughness: f32,
    pub metalness: f32,
    /// Light it gives itself, its intensity already in it.
    pub emissive: Color,
    /// Adds the instance's (or corner's) colour times this to what it gives itself.
    pub glow_from_color: f32,
    pub map: Option<TextureId>,
    pub emissive_map: Option<TextureId>,
    pub uv_scale: [f32; 2],
    pub uv_offset: [f32; 2],
    pub blend: Blend,
    pub side: Side,
    pub depth_write: bool,
    pub depth_test: bool,
    pub fog: bool,
}

impl Material {
    pub fn lit(color: Color) -> Self {
        Self {
            lit: true,
            color,
            opacity: 1.0,
            roughness: 1.0,
            metalness: 0.0,
            emissive: Color::BLACK,
            glow_from_color: 0.0,
            map: None,
            emissive_map: None,
            uv_scale: [1.0, 1.0],
            uv_offset: [0.0, 0.0],
            blend: Blend::Opaque,
            side: Side::Front,
            depth_write: true,
            depth_test: true,
            fog: true,
        }
    }
    pub fn unlit(color: Color) -> Self {
        Self { lit: false, ..Self::lit(color) }
    }
    pub fn surface(self, roughness: f32, metalness: f32) -> Self {
        Self { roughness, metalness, ..self }
    }
    pub fn glow(self, color: Color, intensity: f32) -> Self {
        Self { emissive: color.scale(intensity), ..self }
    }
    pub fn textured(self, map: TextureId) -> Self {
        Self { map: Some(map), ..self }
    }
    /// Seen through, without hiding what is drawn after it.
    pub fn through(self, blend: Blend, opacity: f32) -> Self {
        Self { blend, opacity, depth_write: false, ..self }
    }
    pub fn both_sides(self) -> Self {
        Self { side: Side::Both, ..self }
    }
}

/// How many numbers one instance is: its matrix and its colour with opacity.
pub const INSTANCE: usize = 20;

/// The places one mesh is drawn at. Kept and filled anew each frame.
#[derive(Clone, Debug, Default)]
pub struct Instances(pub Vec<f32>);

impl Instances {
    pub fn one(matrix: Mat4) -> Self {
        let mut out = Self::default();
        out.push(matrix, Color::WHITE);
        out
    }
    pub fn push(&mut self, matrix: Mat4, color: Color) {
        self.push_faded(matrix, color, 1.0);
    }
    /// The colour and opacity multiply the material's.
    pub fn push_faded(&mut self, matrix: Mat4, color: Color, opacity: f32) {
        self.0.extend_from_slice(&matrix.0);
        self.0.extend([color.r, color.g, color.b, opacity]);
    }
    pub fn len(&self) -> usize {
        self.0.len() / INSTANCE
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Light {
    /// `AmbientLight`.
    Ambient(Color),
    /// `HemisphereLight`: from above and from below.
    Hemisphere(Color, Color),
    /// `DirectionalLight`: its colour times intensity, and where it comes from.
    Sun { color: Color, from: Vec3 },
    /// `PointLight`: `color` times intensity; `reach` is three's `distance`, 0 for none.
    Point { color: Color, at: Vec3, reach: f32, decay: f32 },
    /// `SpotLight`: `angle` in radians from its axis to its edge, `penumbra` as three's.
    Spot { color: Color, at: Vec3, to: Vec3, reach: f32, angle: f32, penumbra: f32, decay: f32 },
}

/// `Fog`: none before `near`, all of it past `far`.
#[derive(Clone, Copy, Debug)]
pub struct Fog {
    pub color: Color,
    pub near: f32,
    pub far: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub roll: f32,
    /// Vertical, in degrees.
    pub fov: f32,
    pub aspect: f32,
    pub near: f32,
    pub far: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            eye: Vec3::ZERO,
            target: Vec3 { x: 0.0, y: 0.0, z: -1.0 },
            up: Vec3::UP,
            roll: 0.0,
            fov: 50.0,
            aspect: 1.0,
            near: 0.1,
            far: 2000.0,
        }
    }
}

impl Camera {
    pub fn view(&self) -> Mat4 {
        Mat4::view(self.eye, self.target, self.up, self.roll)
    }
    pub fn projection(&self) -> Mat4 {
        Mat4::perspective(self.fov, self.aspect, self.near, self.far)
    }
    /// Where a point of the world is on the picture, from 0 to 1 across and down. None behind the camera.
    pub fn project(&self, p: Vec3) -> Option<(f32, f32)> {
        let (clip, w) = (self.projection() * self.view()).apply(p);
        (w > 0.0).then(|| (clip.x / w * 0.5 + 0.5, 0.5 - clip.y / w * 0.5))
    }
    /// The way from the eye through a place on the picture (0 to 1 across and down).
    pub fn ray(&self, across: f32, down: f32) -> Vec3 {
        let v = self.view().0;
        let right = Vec3 { x: v[0], y: v[4], z: v[8] };
        let up = Vec3 { x: v[1], y: v[5], z: v[9] };
        let back = Vec3 { x: v[2], y: v[6], z: v[10] };
        let half = (self.fov.to_radians() / 2.0).tan();
        (right * ((across * 2.0 - 1.0) * half * self.aspect) + up * ((1.0 - down * 2.0) * half) - back).unit()
    }
}

/// What a whole frame shares.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub camera: Camera,
    pub clear: Color,
    pub fog: Option<Fog>,
    /// Up to two suns, four points and one of each other kind are used.
    pub lights: Vec<Light>,
    /// What shiny things mirror: an equirectangular picture with mipmaps, and how strongly.
    pub environment: Option<(TextureId, f32)>,
}

/// `UnrealBloomPass`.
#[derive(Clone, Copy, Debug)]
pub struct Bloom {
    pub strength: f32,
    pub radius: f32,
    pub threshold: f32,
    /// How large its first level is beside the picture: 0.5 is `UnrealBloomPass`'s own.
    pub scale: f32,
}

/// What happens to the picture once it is drawn.
#[derive(Clone, Copy, Debug, Default)]
pub struct Post {
    pub bloom: Option<Bloom>,
    /// The scene (not the bloom) is tone mapped (ACES) and turned into sRGB, at this exposure. None shows the light as
    /// it is, which is what an `EffectComposer` without an output pass does.
    pub tone: Option<f32>,
    /// `RGBShiftShader`'s amount.
    pub shift: f32,
    /// `VignetteShader`'s offset and darkness.
    pub vignette: Option<(f32, f32)>,
    /// `FilmPass`'s intensity, and the seconds its grain moves by.
    pub grain: Option<(f32, f32)>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::vec3;

    #[test]
    fn a_ray_goes_back_through_the_point_it_came_from() {
        let camera =
            Camera { eye: vec3(4.0, 8.0, 3.0), target: Vec3::ZERO, aspect: 1.6, roll: 0.2, ..Camera::default() };
        let p = vec3(1.0, 0.5, -2.0);
        let (x, y) = camera.project(p).unwrap();
        assert!((camera.ray(x, y) - (p - camera.eye).unit()).length() < 1e-4);
    }
}
