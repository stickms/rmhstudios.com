//! The studio: soft light from every side, so that no side of a model is ever black, and one lamp that goes with the
//! camera, so that the side that is looked at is the bright one.

use gl::{Camera, Environment, Id, Light, Material, Node, Scene, Vec3, hex, shape, vec3};

pub const STRENGTH: f32 = 0.85;
/// Where the lamp is from the camera, as parts of how far that is from the middle of the world: up, and to the left.
const OFFSET: Vec3 = vec3(-0.6, 0.8, 0.5);

pub struct Studio {
    lamp: Id<Node>,
    pub around: Environment,
}

/// The six boxes of three.js's `RoomEnvironment`: where, how far turned, and how large.
const BOXES: [([f32; 3], f32, [f32; 3]); 6] = [
    ([-10.906, 2.009, 1.846], -0.195, [2.328, 7.905, 4.651]),
    ([-5.607, -0.754, -0.758], 0.994, [1.970, 1.534, 3.955]),
    ([6.167, 0.857, 7.803], 0.561, [3.927, 6.285, 3.687]),
    ([-2.017, 0.018, 6.124], 0.333, [2.002, 4.566, 2.064]),
    ([2.291, -0.756, -2.621], -0.286, [1.546, 1.552, 1.496]),
    ([-2.193, -0.369, -5.547], 0.516, [3.875, 3.487, 2.986]),
];
/// Its windows: how bright, where, and how large.
const WINDOWS: [(f32, [f32; 3], [f32; 3]); 6] = [
    (50.0, [-16.116, 14.37, 8.208], [0.1, 2.428, 2.739]),
    (50.0, [-16.109, 18.021, -8.207], [0.1, 2.425, 2.751]),
    (17.0, [14.904, 12.198, -1.832], [0.15, 4.265, 6.331]),
    (43.0, [-0.462, 8.89, 14.520], [4.38, 5.441, 0.088]),
    (20.0, [3.235, 11.486, -12.541], [2.5, 2.0, 0.1]),
    (100.0, [0.0, 20.0, 0.0], [1.0, 0.1, 1.0]),
];

impl Studio {
    /// Lights what is under `root`.
    pub fn new(scene: &mut Scene, root: Id<Node>) -> Self {
        let sky = Light::Sky { sky: Vec3::splat(0.7), ground: hex(0x8a_7f_74) * 0.7 };
        scene.add(root, Node::light(sky));
        let lamp = scene.add(root, Node::light(Light::sun(hex(0xff_f4_e6) * 1.6)));
        Self { lamp, around: Environment::Of(room(scene)) }
    }

    pub fn follow(&self, scene: &mut Scene, camera: &Camera) {
        let reach = camera.at.length().max(1.0);
        let node = &mut scene[self.lamp];
        node.at = camera.at + camera.rot * OFFSET * reach;
        if let gl::What::Light(Light::Sun { target, .. }) = &mut node.what {
            *target = camera.at + camera.forward() * reach;
        }
    }
}

/// A room that is only seen as the light it throws and in what mirrors.
fn room(scene: &mut Scene) -> Id<Node> {
    let root = scene.add(None, Node::group().at(0.0, -3.5, 0.0));
    let cube = scene.geometry(shape::cuboid(1.0, 1.0, 1.0));
    // Seen from inside, and lit there: the renderer draws the back of a material with the light of its front.
    let mut inside = shape::cuboid(1.0, 1.0, 1.0);
    inside.normals.iter_mut().for_each(|normal| *normal = -*normal);
    inside.index.reverse();
    let inside = scene.geometry(inside);
    let white = scene.material(Material::standard(Vec3::ONE));
    scene.add(root, Node::light(Light::lamp(Vec3::splat(900.0), 28.0)).at(0.418, 16.199, 0.3));
    scene.add(root, Node::mesh(inside, white).at(-0.757, 13.219, 0.717).scaled(31.713, 28.305, 28.591));
    for ([x, y, z], turn, [w, h, d]) in BOXES {
        scene.add(root, Node::mesh(cube, white).at(x, y, z).turned(0.0, turn, 0.0).scaled(w, h, d));
    }
    for (bright, [x, y, z], [w, h, d]) in WINDOWS {
        let glow = scene.material(Material::basic(Vec3::splat(bright)));
        scene.add(root, Node::mesh(cube, glow).at(x, y, z).scaled(w, h, d));
    }
    root
}
