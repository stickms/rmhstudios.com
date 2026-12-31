//! The laundry room and what falls in it (`ui/scene/`): the numbers are the React page's. The bins are drawn from the
//! boxes the cloth touches, so that the two cannot drift apart.

use std::f32::consts::FRAC_PI_2;

use gl::*;

use super::hand::Hand;
use crate::engine::arena::FRONT_LIP;
use crate::engine::data::{ASPECT, RULES, bin_center_x, wash};
use crate::engine::round::{FADE, Round};
use crate::engine::solver::{Garment, State};

const ROOM: u32 = 0x25_2a_3d;
const FLOOR: u32 = 0x2b_30_48;
const TRIM: u32 = 0x3a_41_60;
const MACHINE: u32 = 0x4b_53_72;
const MACHINE_TRIM: u32 = 0x8c_96_bd;
const GLASS: u32 = 0x12_14_1f;
const NIGHT: u32 = 0x0b_0d_14;

/// A garment that is drawn.
struct Cloth {
    id: u32,
    node: Id<Node>,
    geometry: Id<Geometry>,
    material: Id<Material>,
}

pub struct Room {
    pub scene: Scene,
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub frame: Frame,
    root: Id<Node>,
    clothes: Vec<Cloth>,
    ring: (Id<Node>, Id<Material>),
    decals: Vec<Id<Material>>,
    /// The cloth's pictures, by the wash: its weave, and its bold mark.
    weaves: [Vec<Option<Id<Texture>>>; 2],
    labels: [Vec<Option<Id<Texture>>>; 2],
    color_safe: bool,
    /// Cloth shines at its edges, and casts a shadow.
    sheen: bool,
    shadows: bool,
}

fn css(hex_: &str) -> Vec3 {
    hex(u32::from_str_radix(hex_.trim_start_matches('#'), 16).unwrap_or(0xff_ff_ff))
}

/// Puts boxes and the like into a group.
struct Builder<'a> {
    scene: &'a mut Scene,
    root: Id<Node>,
}

impl Builder<'_> {
    fn paint(&mut self, color: u32, rough: f32, metal: f32) -> Id<Material> {
        self.scene.material(Material::standard(hex(color)).rough(rough).metal(metal))
    }
    fn put(&mut self, shape: Geometry, paint: Id<Material>, at: [f64; 3], how: impl FnOnce(Node) -> Node) -> Id<Node> {
        let shape = self.scene.geometry(shape);
        let [x, y, z] = at.map(|v| v as f32);
        self.scene.add(self.root, how(Node::mesh(shape, paint).at(x, y, z)))
    }
    fn block(&mut self, size: [f64; 3], paint: Id<Material>, at: [f64; 3], how: impl FnOnce(Node) -> Node) {
        let [w, h, d] = size.map(|v| v as f32);
        self.put(shape::cuboid(w, h, d), paint, at, how);
    }

    fn lights(&mut self) {
        let arena = &RULES.arena;
        let (w, h) = (arena.half_width as f32, arena.spawn_y as f32);
        let shadow = Shadow { left: -w - 1.0, right: w + 1.0, top: h, bottom: -1.0, ..Shadow::square(2048, 1.0) };
        let shadow = shadow.depth(1.0, 26.0).bias(-0.0006, 0.02);
        let sun = |color, power| Light::sun(hex(color) * power);
        let lights = [
            (Light::Ambient(hex(0xcd_d6_ff) * 1.15), [0.0; 3]),
            (sun(0xff_f6_e8, 2.6).shadow(shadow), [4.5, 9.0, 6.5]),
            // From behind, so that a garment seen from its edge has an outline.
            (sun(0x7a_a2_ff, 0.95), [-6.0, 5.0, -4.0]),
            // From the eye: the colour that all of it is about is to be read.
            (sun(0xff_ff_ff, 1.1), [0.0, 4.0, 12.0]),
            (Light::Sky { sky: hex(0x4a_5a_8a) * 0.7, ground: hex(0x3a_2f_28) * 0.7 }, [0.0; 3]),
        ];
        for (light, [x, y, z]) in lights {
            self.scene.add(self.root, Node::light(light).at(x, y, z));
        }
    }

    fn walls(&mut self) {
        let arena = &RULES.arena;
        let (w, d) = (arena.half_width, arena.half_depth);
        let take = Node::receiving;
        let plain = |node| node;
        let room = self.paint(ROOM, 1.0, 0.0);
        let floor = self.paint(FLOOR, 0.95, 0.02);
        self.block([w * 2.0 + 1.6, 0.1, d * 2.0 + 2.4], floor, [0.0, -0.05, 0.0], take);
        self.block([w * 2.0 + 1.6, 9.0, 0.2], room, [0.0, 4.0, -d - 0.1], take);
        self.block([0.3, 9.0, d * 2.0 + 2.4], room, [-w - 0.15, 4.0, 0.0], take);
        self.block([0.3, 9.0, d * 2.0 + 2.4], room, [w + 0.15, 4.0, 0.0], take);
        let skirt = self.paint(TRIM, 0.85, 0.0);
        self.block([w * 2.0 + 1.6, 0.24, 0.06], skirt, [0.0, 0.12, -d - 0.02], plain);
        for x in [-2.72, 0.0, 2.72] {
            self.washer(x, 1.15);
        }
        let counter = self.paint(TRIM, 0.6, 0.3);
        self.block([w * 2.0 + 0.4, 0.1, 1.05], counter, [0.0, 1.97, -1.55], take);
        let housing = self.paint(TRIM, 0.5, 0.4);
        let lamp = Material::standard(hex(0xf4_f7_ff)).glow(hex(0xe8_ee_ff) * 2.4);
        let lamp = self.scene.material(lamp);
        for x in [-2.35, 2.35] {
            self.block([2.7, 0.16, 0.44], housing, [x, 4.3, -0.55], Node::casting);
            self.block([2.45, 0.05, 0.3], lamp, [x, 4.21, -0.55], plain);
        }
        let chute = self.paint(TRIM, 0.6, 0.25);
        self.block([w * 2.0 + 0.4, 0.8, d * 2.0 + 0.6], chute, [0.0, arena.spawn_y + 0.5, 0.0], Node::casting);
    }

    fn washer(&mut self, x: f64, y: f64) {
        let z = -1.55;
        let body = self.paint(MACHINE, 0.55, 0.35);
        // Its front lies in the wall's, which would show through it.
        self.block([1.45, 1.55, 0.9], body, [x, y, z + 0.002], Node::solid);
        let turned = |node: Node| node.turned(FRAC_PI_2, 0.0, 0.0);
        let plain = |node| node;
        let door = self.paint(MACHINE_TRIM, 0.35, 0.6);
        self.put(shape::cylinder(0.46, 0.46, 0.04, 24), door, [x, y - 0.1, z + 0.46], turned);
        let drum = self.paint(GLASS, 0.15, 0.1);
        self.put(shape::cylinder(0.37, 0.37, 0.04, 24), drum, [x, y - 0.1, z + 0.49], turned);
        let panel = self.paint(GLASS, 0.4, 0.2);
        self.block([1.25, 0.22, 0.03], panel, [x, y + 0.6, z + 0.46], plain);
        let light = Material::standard(hex(0x5e_ea_d4)).glow(hex(0x5e_ea_d4) * 1.4);
        let light = self.scene.material(light);
        self.put(shape::sphere(0.045, 10, 10), light, [x - 0.45, y + 0.6, z + 0.49], plain);
    }

    /// One bin. Gives the paint of its decal.
    fn bin(&mut self, index: usize) -> Id<Material> {
        let bin = &RULES.bin;
        let color = css(&wash(index).hex);
        let x = bin_center_x(index);
        let (w, h, d, t) = (bin.outer_width, bin.height, bin.depth, bin.wall_thickness);
        let lip = h * FRONT_LIP;
        let side = self.scene.material(Material::standard(color).rough(0.75).metal(0.05));
        let back = self.scene.material(Material::standard(color).rough(0.8).metal(0.05));
        self.block([w, t, d], side, [x, t / 2.0, 0.0], Node::solid);
        self.block([t, h, d], side, [x - w / 2.0 + t / 2.0, h / 2.0, 0.0], Node::solid);
        self.block([t, h, d], side, [x + w / 2.0 - t / 2.0, h / 2.0, 0.0], Node::solid);
        self.block([w, h, t], back, [x, h / 2.0, -d / 2.0 + t / 2.0], Node::solid);
        self.block([w, lip, t], side, [x, lip / 2.0, d / 2.0 - t / 2.0], Node::solid);
        let decal = self.scene.material(Material { toned: false, ..Material::basic(color) });
        let sheet = shape::plane((w * 0.86) as f32, (lip * 0.8) as f32, 1, 1);
        self.put(sheet, decal, [x, lip / 2.0, d / 2.0 + 0.004], |node| node);
        // A rim that glows, to be found from the corner of the eye.
        let rim = self.scene.material(Material::standard(color).glow(color * 0.55).rough(0.5));
        let plain = |node| node;
        self.block([w, 0.03, t], rim, [x, h, -d / 2.0 + t / 2.0], plain);
        self.block([t, 0.03, d], rim, [x - w / 2.0 + t / 2.0, h, 0.0], plain);
        self.block([t, 0.03, d], rim, [x + w / 2.0 - t / 2.0, h, 0.0], plain);
        decal
    }
}

impl Room {
    pub fn new() -> Self {
        let mut scene = Scene::new();
        let root = scene.add(None, Node::group());
        let mut builder = Builder { scene: &mut scene, root };
        builder.lights();
        builder.walls();
        let decals: Vec<_> = (0..RULES.washes.len()).map(|i| builder.bin(i)).collect();
        let ring = Material { tests_depth: false, toned: false, ..Material::basic(Vec3::ONE).clear(0.9) };
        let ring = scene.material(ring);
        let hoop = scene.geometry(shape::ring(0.11, 0.15, 24));
        let node = scene.add(root, Node::mesh(hoop, ring).hidden().always().order(1));
        let v = |a: [f64; 3]| Vec3::from_array(a.map(|v| v as f32));
        let camera = &RULES.camera;
        let eye = Camera::new(camera.fov as f32, camera.near as f32, camera.far as f32);
        // The same to a hair for everyone, however the page rounds the canvas.
        let eye = Camera { aspect: Some(ASPECT as f32), ..eye.look(v(camera.position), v(camera.target)) };
        let night = hex(NIGHT);
        let view =
            View::new(root, eye).clear(Clear::Color(night)).fog(Fog::Linear { color: night, near: 12.0, far: 26.0 });
        let none = || vec![None; RULES.washes.len()];
        let mut room = Self {
            scene,
            frame: Frame::of(view).tone(Tone::Aces, 1.0),
            root,
            clothes: Vec::new(),
            ring: (node, ring),
            decals,
            weaves: [none(), none()],
            labels: [none(), none()],
            color_safe: false,
            sheen: true,
            shadows: true,
        };
        #[cfg(target_arch = "wasm32")]
        room.draw_marks();
        room.label();
        room
    }

    /// The pictures on cloth and bins, words included.
    #[cfg(target_arch = "wasm32")]
    fn draw_marks(&mut self) {
        for (i, (wash, name)) in RULES.washes.iter().zip(super::parts::names()).enumerate() {
            self.weaves[0][i] = Some(self.scene.texture(super::weave::cloth(wash.weave)));
            self.weaves[1][i] = Some(self.scene.texture(super::weave::bold(wash.weave)));
            for (bold, labels) in self.labels.iter_mut().enumerate() {
                let decal = super::weave::decal(name, wash.weave, &wash.hex, bold == 1);
                labels[i] = Some(self.scene.texture(decal));
            }
        }
    }

    fn label(&mut self) {
        for (i, decal) in self.decals.iter().enumerate() {
            let map = self.labels[usize::from(self.color_safe)][i];
            let color = if map.is_some() { Vec3::ONE } else { css(&wash(i).hex) };
            let paint = &mut self.scene[*decal];
            (paint.map, paint.color) = (map, color);
        }
    }

    /// Cloth is made anew for another look of it.
    fn undress(&mut self) {
        for cloth in std::mem::take(&mut self.clothes) {
            self.drop(&cloth);
        }
    }

    fn drop(&mut self, cloth: &Cloth) {
        self.scene.remove(cloth.node);
        self.scene.drop_geometry(cloth.geometry);
        self.scene.drop_material(cloth.material);
    }

    /// Bold marks on cloth and bins, or none.
    pub fn mark(&mut self, bold: bool) {
        if bold != self.color_safe {
            self.color_safe = bold;
            self.undress();
            self.label();
        }
    }

    /// What this device can draw.
    #[cfg(target_arch = "wasm32")]
    pub fn quality(&mut self, of: Quality) {
        if (of.post, of.shadows) != (self.sheen, self.shadows) {
            (self.sheen, self.shadows) = (of.post, of.shadows);
            self.undress();
        }
    }

    fn dress(&mut self, garment: &Garment) -> Cloth {
        let shell = &garment.topology.shell;
        let color = css(&wash(garment.color).hex);
        let index = shell.index.iter().flatten().map(|i| u32::from(*i)).collect();
        let uvs = shell.uvs.iter().map(|uv| Vec2::from_array(*uv)).collect();
        let geometry = self.scene.geometry(Geometry::new(Vec::new(), Vec::new(), uvs, index).lively());
        let map = self.weaves[usize::from(self.color_safe)][garment.color];
        let repeat = if self.color_safe { 1.5 } else { 2.5 };
        let material = Material {
            map,
            // The weave stands out of the cloth a little, too.
            bump_map: map.filter(|_| !self.color_safe),
            bump_scale: 0.35,
            uv: vec4(repeat, repeat, 0.0, 0.0),
            sheen: if self.sheen { color * 0.65 } else { Vec3::ZERO },
            sheen_roughness: 0.85,
            ..Material::standard(color).rough(0.94)
        };
        let material = self.scene.material(material);
        let node = Node::mesh(geometry, material).always();
        let node = self.scene.add(self.root, if self.shadows { node.solid() } else { node });
        Cloth { id: garment.id, node, geometry, material }
    }

    /// The room as it stands now.
    pub fn show(&mut self, round: Option<&Round>, hand: &Hand) {
        let garments = round.map_or(&[][..], |round| &round.world.garments);
        let gone: Vec<_>;
        (gone, self.clothes) = std::mem::take(&mut self.clothes)
            .into_iter()
            .partition(|cloth| !garments.iter().any(|garment| garment.id == cloth.id));
        for cloth in &gone {
            self.drop(cloth);
        }
        let mut points = Vec::new();
        if let Some(round) = round {
            let alpha = round.alpha() as f32;
            for garment in garments {
                let at = self.clothes.iter().position(|cloth| cloth.id == garment.id).unwrap_or_else(|| {
                    let cloth = self.dress(garment);
                    self.clothes.push(cloth);
                    self.clothes.len() - 1
                });
                let Cloth { geometry, material, .. } = self.clothes[at];
                // Between the last two ticks, so that a quicker screen than 60 a second sees it move evenly.
                points.clear();
                points.extend(garment.drawn_from.iter().zip(&garment.pos).map(|(was, is)| was + (is - was) * alpha));
                let Geometry { positions, normals, .. } = &mut self.scene[geometry];
                garment.topology.shell.write(&garment.topology.index, &points, positions, normals);
                let paint = &mut self.scene[material];
                if let Some(expires) = garment.expires {
                    paint.blend = Blend::Alpha;
                    paint.opacity = ((expires - round.world.time).max(0.0) / FADE).min(1.0) as f32;
                }
                paint.emissive = if round.world.holds(garment.id) {
                    vec3(0.16, 0.16, 0.18)
                } else {
                    match garment.state {
                        State::Falling => Vec3::ZERO,
                        State::Sorted => vec3(0.05, 0.14, 0.06),
                        State::Missed => Vec3::splat(0.02),
                    }
                };
            }
        }
        let (ring, paint) = self.ring;
        let at = hand.ring().filter(|_| round.is_some_and(|round| !round.finished));
        self.scene[ring].visible = at.is_some();
        if let Some([x, y]) = at {
            self.scene[ring].at = vec3(x as f32, y as f32, 0.0);
            self.scene[paint].color = if hand.closed { hex(0xfa_cc_15) } else { Vec3::ONE };
        }
    }
}
