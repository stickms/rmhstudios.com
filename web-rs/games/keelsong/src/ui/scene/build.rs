//! Small modelling kit: shapes with a colour and a place, merged into one flat geometry for each part.

use gl::{Geometry, Id, Material, Node, Scene, Side, Vec3, hex, place, shape, turn, vec3};

/// Where a shape goes: moved, turned, sized.
#[derive(Clone, Copy)]
pub struct Place {
    p: Vec3,
    r: Vec3,
    s: Vec3,
}

pub fn at(x: f32, y: f32, z: f32) -> Place {
    Place { p: vec3(x, y, z), r: Vec3::ZERO, s: Vec3::ONE }
}

impl Place {
    pub fn turned(mut self, x: f32, y: f32, z: f32) -> Self {
        self.r = vec3(x, y, z);
        self
    }
    pub fn sized(mut self, x: f32, y: f32, z: f32) -> Self {
        self.s = vec3(x, y, z);
        self
    }
}

#[derive(Default)]
pub struct Builder(Vec<Geometry>);

impl Builder {
    /// `tip` blends in along the shape's own height, before it is placed.
    pub fn add2(mut self, shape: Geometry, color: u32, to: Place, tip: u32) -> Self {
        let mut g = shape.unshared();
        g.uvs.clear();
        let (a, b, (low, high)) = (hex(color), hex(tip), g.bounds());
        let span = (high.y - low.y).max(1e-6);
        g.colors = g.positions.iter().map(|p| a.lerp(b, (p.y - low.y) / span).extend(1.0)).collect();
        self.0.push(g.transform(place(to.p, turn(to.r.x, to.r.y, to.r.z), to.s)));
        self
    }
    pub fn add(self, shape: Geometry, color: u32, to: Place) -> Self {
        self.add2(shape, color, to, color)
    }
    pub fn cuboid(self, w: f32, h: f32, d: f32, color: u32, to: Place) -> Self {
        self.add(shape::cuboid(w, h, d), color, to)
    }
    pub fn tube(self, top: f32, bottom: f32, h: f32, sides: u32, color: u32, to: Place) -> Self {
        self.add(shape::cylinder(top, bottom, h, sides), color, to)
    }
    pub fn tube2(self, top: f32, bottom: f32, h: f32, sides: u32, color: u32, to: Place, tip: u32) -> Self {
        self.add2(shape::cylinder(top, bottom, h, sides), color, to, tip)
    }
    pub fn ball(self, r: f32, color: u32, to: Place) -> Self {
        self.add(shape::ball(r, 1), color, to)
    }
    /// A round bar between two points, five-sided.
    pub fn bar(self, a: [f32; 3], b: [f32; 3], r: f32, color: u32) -> Self {
        self.bar_in(a, b, r, color, 5, r)
    }
    /// So many sides, and another radius at its end.
    pub fn bar_in(mut self, a: [f32; 3], b: [f32; 3], r: f32, color: u32, sides: u32, end: f32) -> Self {
        let mut g = shape::cylinder(end, r, 1.0, sides).unshared().transform(shape::bar(a.into(), b.into()));
        g.uvs.clear();
        self.0.push(g.painted(hex(color)));
        self
    }
    pub fn each<T>(self, of: impl IntoIterator<Item = T>, add: impl FnMut(Self, T) -> Self) -> Self {
        of.into_iter().fold(self, add)
    }

    pub fn geometry(self) -> Geometry {
        let mut g = Geometry::merge(self.0);
        g.compute_normals();
        g
    }
    pub fn mesh(self, scene: &mut Scene, material: Id<Material>) -> Node {
        Node::mesh(scene.geometry(self.geometry()), material).solid()
    }
}

/// Materials that all models share.
#[derive(Clone, Copy)]
pub struct Kit {
    pub solid: Id<Material>,
    pub brass: Id<Material>,
    pub hide: Id<Material>,
    pub hull: Id<Material>,
    pub salt: Id<Material>,
}

impl Kit {
    pub fn new(scene: &mut Scene) -> Self {
        let mut flat = |rough: f32, metal: f32| {
            scene.material(Material::standard(Vec3::ONE).vertex_colors().flat().rough(rough).metal(metal))
        };
        let (solid, brass, hide, hull) = (flat(0.86, 0.02), flat(0.38, 0.75), flat(0.62, 0.06), flat(0.8, 0.0));
        scene[hull].side = Side::Both;
        let salt = Material::standard(hex(0xc9_ff_f0)).rough(0.12).flat().glow(hex(0x2f_e0_b0) * 0.55);
        Self { solid, brass, hide, hull, salt: scene.material(salt) }
    }

    /// Salt shines more at night.
    pub fn salt_glow(&self, scene: &mut Scene, night: f32, t: f32) {
        scene[self.salt].emissive = hex(0x2f_e0_b0) * (0.28 + night * 0.9 + (t * 2.2).sin() * 0.08);
    }

    /// Takes a model out, with what was made for it alone.
    pub fn discard(&self, scene: &mut Scene, root: Id<Node>) {
        for id in scene.all(root) {
            if let gl::What::Mesh(geometry, material) = scene[id].what {
                scene.drop_geometry(geometry);
                if ![self.solid, self.brass, self.hide, self.hull, self.salt].contains(&material) {
                    scene.drop_material(material);
                }
            }
        }
        scene.remove(root);
    }
}

/// Light-emitting parts. Values over 1 are what the bloom picks up.
pub fn glow(scene: &mut Scene, color: u32, power: f32) -> Id<Material> {
    scene.material(Material::basic(hex(color) * power))
}
