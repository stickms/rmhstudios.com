//! The sand. The height function is baked once into a float texture (height, slope x, slope z, coral); a grid that
//! follows the camera is displaced from it on the graphics card, so the whole sea floor is one draw call.
//!
//! Cost of a frame: one mesh of 48,000 triangles, and for a pixel of sand one height, the ripples and (high quality) a
//! march of 12 steps toward the sun for the dunes' shadows.

use gl::{Geometry, Id, Material, Node, Scene, Shader, Texture, Vec2, Vec3, Vec4, vec3};

use crate::engine::sum::hypot;
use crate::engine::terrain::{REEFS, height_at, smooth};

const SIZE: usize = 1024;
const EXTENT: f64 = 2400.0;
const GRID: u32 = 156;

/// Works the heights out row by row, so that the page can say how far it is.
pub struct Bake {
    heights: Vec<f32>,
}

impl Default for Bake {
    fn default() -> Self {
        Self::new()
    }
}

impl Bake {
    pub fn new() -> Self {
        Self { heights: Vec::with_capacity(SIZE * SIZE) }
    }

    /// 0 to 1.
    pub fn done(&self) -> f64 {
        self.heights.len() as f64 / (SIZE * SIZE) as f64
    }

    pub fn row(&mut self) {
        let step = EXTENT / SIZE as f64;
        let place = |i: usize| (i as f64 + 0.5) * step - EXTENT / 2.0;
        let z = place(self.heights.len() / SIZE);
        self.heights.extend((0..SIZE).map(|i| height_at(place(i), z) as f32));
    }

    fn texture(&self) -> Texture {
        let step = (EXTENT / SIZE as f64) as f32;
        let h = |i: usize, j: usize| self.heights[j.min(SIZE - 1) * SIZE + i.min(SIZE - 1)];
        let mut data = Vec::with_capacity(SIZE * SIZE * 4);
        for j in 0..SIZE {
            for i in 0..SIZE {
                let place = |i: usize| (i as f64 + 0.5) * EXTENT / SIZE as f64 - EXTENT / 2.0;
                let (x, z) = (place(i), place(j));
                let mut coral = 0.0f64;
                for r in &REEFS {
                    let far = (x - r.x).abs().max((z - r.z).abs());
                    if far < r.r * 1.5 {
                        coral = coral.max(1.0 - smooth(r.r * 0.82, r.r * 1.12, hypot(&[x - r.x, z - r.z])));
                    }
                }
                data.extend([
                    h(i, j),
                    (h(i + 1, j) - h(i.saturating_sub(1), j)) / (2.0 * step),
                    (h(i, j + 1) - h(i, j.saturating_sub(1))) / (2.0 * step),
                    coral as f32,
                ]);
            }
        }
        Texture::floats(SIZE as u32, SIZE as u32, &data)
    }
}

pub struct Sand {
    pub node: Id<Node>,
    material: Id<Material>,
    shader: Id<Shader>,
    /// Where the keelback's wake is (x, z, yaw, strength), and the hole it makes (x, z, radius, depth).
    pub keel: Vec4,
    pub pit: Vec4,
}

/// What changes with the light and the hour.
pub struct Now {
    pub foot: Vec2,
    pub time: f32,
    pub sun: Vec3,
    pub tint: Vec3,
    pub squall: f32,
    pub day: f32,
}

impl Sand {
    pub fn new(scene: &mut Scene, heights: &Bake, high: bool) -> Self {
        let shared = kit::shader!("sand.shared.glsl");
        let shader = scene.shader(Shader {
            defines: if high { vec!["DUNE_SHADOWS"] } else { Vec::new() },
            vertex_head: shared.into(),
            vertex: "vec2 wp = position.xz + uModel[3].xz;\nposition.y = floorAt(wp).x + wake(wp);".into(),
            fragment_head: [shared, kit::shader!("sand.tools.glsl")].concat(),
            color: kit::shader!("sand.color.glsl").into(),
            normal: kit::shader!("sand.normal.glsl").into(),
            light: kit::shader!("sand.light.glsl").into(),
            fog: kit::shader!("sand.fog.glsl").into(),
            ..Shader::default()
        });
        let heights = scene.texture(heights.texture());
        let material = Material::standard(Vec3::ONE).rough(0.95).shader(shader).set("uH", heights);
        let material = scene.material(material);
        let grid = scene.geometry(grid());
        let node = scene.add(None, Node::mesh(grid, material).receiving().always());
        Self { node, material, shader, keel: Vec4::ZERO, pit: Vec4::ZERO }
    }

    /// The dunes no longer shade each other: for a slow device.
    pub fn plain(&self, scene: &mut Scene) {
        scene[self.shader].defines.clear();
    }

    pub fn update(&self, scene: &mut Scene, eye: Vec3, now: &Now) {
        scene[self.node].at = vec3((eye.x / 4.0).round() * 4.0, 0.0, (eye.z / 4.0).round() * 4.0);
        let u = &mut scene[self.material].uniforms;
        u.set("uKeel", self.keel);
        u.set("uPit", self.pit);
        u.set("uFoot", now.foot);
        u.set("uTime", now.time);
        u.set("uSun", now.sun);
        u.set("uSunTint", now.tint);
        u.set("uSquall", now.squall);
        u.set("uDay", now.day);
    }
}

/// Fine squares under the camera, stretched toward the horizon.
fn grid() -> Geometry {
    let warp = |i: u32| {
        let u = i as f32 / GRID as f32 * 2.0 - 1.0;
        u.signum() * (u.abs() * 74.0 + u.abs().powi(5) * 1900.0)
    };
    let mut g = Geometry::default();
    for j in 0..=GRID {
        for i in 0..=GRID {
            g.positions.push(vec3(warp(i), 0.0, warp(j)));
            if i < GRID && j < GRID {
                let a = j * (GRID + 1) + i;
                g.index.extend([a, a + GRID + 1, a + 1, a + 1, a + GRID + 1, a + GRID + 2]);
            }
        }
    }
    g.normals = vec![Vec3::Y; g.positions.len()];
    g
}
