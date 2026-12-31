//! Lights, in three.js's units: a colour times its intensity.

use glam::Vec3;

/// The part of the world a sun's shadow covers, seen along its rays, and how it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// Pixels on a side.
    pub size: u32,
    pub left: f32,
    pub right: f32,
    pub bottom: f32,
    pub top: f32,
    pub near: f32,
    pub far: f32,
    pub bias: f32,
    pub normal_bias: f32,
    /// `shadow.radius`: how soft its edge is.
    pub radius: f32,
}

impl Shadow {
    /// A square of the world, `half` to each side of the target.
    pub fn square(size: u32, half: f32) -> Self {
        Self {
            size,
            left: -half,
            right: half,
            bottom: -half,
            top: half,
            near: 0.5,
            far: 500.0,
            bias: 0.0,
            normal_bias: 0.0,
            radius: 1.0,
        }
    }
    pub fn depth(mut self, near: f32, far: f32) -> Self {
        (self.near, self.far) = (near, far);
        self
    }
    pub fn bias(mut self, bias: f32, normal: f32) -> Self {
        (self.bias, self.normal_bias) = (bias, normal);
        self
    }
}

/// Of a view's lights the first 4 suns, 8 lamps and 4 spots shine, and the first sun and the first spot that have a
/// shadow cast it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Light {
    Ambient(Vec3),
    /// `HemisphereLight`.
    Sky {
        sky: Vec3,
        ground: Vec3,
    },
    /// `DirectionalLight`: shines from where its node is towards `target` (in the world), everywhere alike.
    Sun {
        color: Vec3,
        target: Vec3,
        shadow: Option<Shadow>,
    },
    /// `PointLight`: nothing beyond `distance` (0: no end), weaker by `decay`.
    Lamp {
        color: Vec3,
        distance: f32,
        decay: f32,
    },
    /// `SpotLight`: half its cone in radians, and how much of the edge is soft (0 to 1).
    Spot {
        color: Vec3,
        target: Vec3,
        distance: f32,
        decay: f32,
        angle: f32,
        penumbra: f32,
        shadow: Option<Shadow>,
    },
}

impl Light {
    pub fn sun(color: Vec3) -> Self {
        Self::Sun { color, target: Vec3::ZERO, shadow: None }
    }
    pub fn lamp(color: Vec3, distance: f32) -> Self {
        Self::Lamp { color, distance, decay: 2.0 }
    }
    pub fn spot(color: Vec3, target: Vec3, angle: f32) -> Self {
        Self::Spot { color, target, distance: 0.0, decay: 2.0, angle, penumbra: 0.0, shadow: None }
    }
    pub fn shadow(mut self, how: Shadow) -> Self {
        if let Self::Sun { shadow, .. } | Self::Spot { shadow, .. } = &mut self {
            *shadow = Some(how);
        }
        self
    }
    pub fn target(mut self, at: Vec3) -> Self {
        if let Self::Sun { target, .. } | Self::Spot { target, .. } = &mut self {
            *target = at;
        }
        self
    }
}
