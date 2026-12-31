//! One pool of soft particles: dust, spray, salt motes and squall grit.

use gl::{Attribute, Blend, Geometry, Id, Material, Node, Scene, Shader, Vec3, hex};

const MOST: usize = 1400;

/// One of them, as it begins.
#[derive(Clone, Copy)]
pub struct Grain {
    pub at: Vec3,
    pub speed: Vec3,
    pub color: u32,
    pub size: f32,
    pub life: f32,
    pub alpha: f32,
    /// Above 0 it ignores the light and shines at that strength.
    pub glow: f32,
    /// Pulls it down.
    pub fall: f32,
}

pub struct Dust {
    pub node: Id<Node>,
    shape: Id<Geometry>,
    material: Id<Material>,
    speed: Vec<Vec3>,
    /// Seconds left, opacity for each of them, fall.
    life: Vec<(f32, f32, f32)>,
    next: usize,
}

impl Dust {
    pub fn new(scene: &mut Scene) -> Self {
        let shape = Geometry::points(vec![Vec3::ZERO; MOST])
            .with("aLook", 4, vec![0.0; MOST * 4])
            .with("aSize", 2, vec![0.0; MOST * 2])
            .lively();
        let shader = scene.shader(Shader::whole(kit::shader!("dust.vert.glsl"), kit::shader!("dust.frag.glsl")));
        let material = Material::custom(shader).blend(Blend::Alpha).depth(false).set("uScale", 600.0);
        let material = scene.material(material.set("uLight", Vec3::ONE));
        let shape = scene.geometry(shape);
        let node = scene.add(None, Node::mesh(shape, material).always().order(6));
        Self { node, shape, material, speed: vec![Vec3::ZERO; MOST], life: vec![(0.0, 0.0, 0.0); MOST], next: 0 }
    }

    pub fn spawn(&mut self, scene: &mut Scene, grain: Grain) {
        let i = self.next;
        self.next = (i + 1) % MOST;
        self.speed[i] = grain.speed;
        self.life[i] = (grain.life, grain.alpha / grain.life, grain.fall);
        let shape = &mut scene[self.shape];
        shape.positions[i] = grain.at;
        let [Attribute { data: look, .. }, Attribute { data: size, .. }] = &mut shape.extra[..] else { return };
        look[i * 4..][..4].copy_from_slice(&hex(grain.color).extend(grain.alpha).to_array());
        size[i * 2..][..2].copy_from_slice(&[grain.size, grain.glow]);
    }

    pub fn update(&mut self, scene: &mut Scene, dt: f32, height: f32, light: Vec3) {
        let uniforms = &mut scene[self.material].uniforms;
        uniforms.set("uScale", height);
        uniforms.set("uLight", light);
        if self.life.iter().all(|life| life.0 <= 0.0) {
            return;
        }
        let shape = &mut scene[self.shape];
        let [Attribute { data: look, .. }, Attribute { data: size, .. }] = &mut shape.extra[..] else { return };
        let drag = (-dt * 1.3).exp();
        for (i, life) in self.life.iter_mut().enumerate().filter(|(_, life)| life.0 > 0.0) {
            life.0 -= dt;
            let speed = &mut self.speed[i];
            speed.y -= life.2 * dt;
            shape.positions[i] += *speed * dt;
            *speed *= drag;
            look[i * 4 + 3] = (life.0 * life.1).max(0.0);
            size[i * 2] *= 1.0 + dt * 0.55;
        }
    }
}
