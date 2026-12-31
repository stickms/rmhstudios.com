//! A person as a few solids, by a skin's look (`ui/scene/Figure.tsx`). The skinned Source models that take its place
//! in the React scene are not in Rust.

use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};

use gl::{Geometry, Id, Material, Node, Scene, Vec3, shape, turn, vec3};

use super::mesh::rgb;
use crate::engine::data::LOOKS;
use crate::engine::ids::SkinId;

/// World units for one of the figure's own.
pub const SCALE: f32 = 0.3;

/// The nodes of a figure that move.
#[derive(Clone, Copy, Debug)]
pub struct Figure {
    /// Where it stands and which way it faces.
    pub root: Id<Node>,
    /// Topples when down.
    pub tilt: Id<Node>,
    pub body: Id<Node>,
    pub arm_left: Id<Node>,
    pub arm_right: Id<Node>,
    pub leg_left: Id<Node>,
    pub leg_right: Id<Node>,
}

/// How the limbs are held: turns about x, in radians.
#[derive(Clone, Copy, Debug, Default)]
pub struct Limbs {
    pub arm_left: f32,
    pub arm_right: f32,
    pub leg_left: f32,
    pub leg_right: f32,
    /// Raised by so much, stretched, and leaning.
    pub bob: f32,
    pub breath: f32,
    pub lean: f32,
}

impl Figure {
    pub fn set(&self, scene: &mut Scene, limbs: Limbs) {
        for (node, by) in [
            (self.arm_left, limbs.arm_left),
            (self.arm_right, limbs.arm_right),
            (self.leg_left, limbs.leg_left),
            (self.leg_right, limbs.leg_right),
        ] {
            scene[node].rot = turn(by, 0.0, 0.0);
        }
        let body = &mut scene[self.body];
        body.at.y = limbs.bob;
        body.scale.y = 1.0 + limbs.breath;
        body.rot = turn(limbs.lean, 0.0, 0.0);
    }
}

/// The solids and colours figures are made of, each made once.
#[derive(Default)]
pub struct Wardrobe {
    shapes: BTreeMap<String, Id<Geometry>>,
    colors: BTreeMap<String, Id<Material>>,
}

impl Wardrobe {
    fn shape(&mut self, scene: &mut Scene, key: String, make: impl FnOnce() -> Geometry) -> Id<Geometry> {
        *self.shapes.entry(key).or_insert_with(|| scene.geometry(make()))
    }

    fn color(&mut self, scene: &mut Scene, name: &str) -> Id<Material> {
        *self
            .colors
            .entry(name.to_owned())
            .or_insert_with(|| scene.material(Material::standard(gl::hex(rgb(name))).rough(0.85)))
    }

    fn block(&mut self, scene: &mut Scene, on: Id<Node>, [w, h, d]: [f32; 3], at: Vec3, color: &str) -> Id<Node> {
        let geometry = self.shape(scene, format!("box{w},{h},{d}"), || shape::cuboid(w, h, d));
        let material = self.color(scene, color);
        scene.add(on, Node::mesh(geometry, material).at(at.x, at.y, at.z))
    }

    fn ball(&mut self, scene: &mut Scene, on: Id<Node>, r: f32, fall: f32, at: Vec3, color: &str) {
        let geometry =
            self.shape(scene, format!("ball{r},{fall}"), || shape::sphere_part(r, 14, 10, (0.0, TAU), (0.0, fall)));
        let material = self.color(scene, color);
        scene.add(on, Node::mesh(geometry, material).at(at.x, at.y, at.z));
    }

    fn drum(&mut self, scene: &mut Scene, on: Id<Node>, [top, bottom, h]: [f32; 3], at: Vec3, color: &str) -> Id<Node> {
        let geometry = self.shape(scene, format!("drum{top},{bottom},{h}"), || shape::cylinder(top, bottom, h, 16));
        let material = self.color(scene, color);
        scene.add(on, Node::mesh(geometry, material).at(at.x, at.y, at.z))
    }

    /// The small sidearm everyone with a gun out holds, where the right hand hangs.
    pub fn gun(&mut self, scene: &mut Scene, figure: &Figure) -> Id<Node> {
        let held = scene.add(figure.tilt, Node::group().at(-0.07, 0.2, 0.06));
        self.block(scene, held, [0.022, 0.034, 0.15], vec3(0.0, 0.0, 0.07), "ink");
        held
    }

    pub fn figure(&mut self, scene: &mut Scene, parent: Id<Node>, skin: SkinId) -> Figure {
        let look = &LOOKS[skin.index()];
        let w = look.build as f32;
        let root = scene.add(parent, Node::group());
        let tilt = scene.add(root, Node::group());
        let scale = look.height as f32 * SCALE;
        let sized = scene.add(tilt, Node::group().scaled(scale, scale, scale));
        let body = scene.add(sized, Node::group());
        let (suit, trim, hide) = (look.suit.0, look.trim.0, look.skin.0);
        self.block(scene, body, [0.34 * w, 0.42, 0.2], vec3(0.0, 0.7, 0.0), suit);
        self.block(scene, body, [0.35 * w, 0.06, 0.21], vec3(0.0, 0.5, 0.0), trim);
        self.ball(scene, body, 0.18, PI, vec3(0.0, 1.08, 0.0), hide);
        if let Some(hat) = look.hat {
            let color = hat.color.0;
            let crown = vec3(0.0, 1.2, 0.0);
            match hat.kind.0 {
                "cap" => {
                    self.ball(scene, body, 0.2, PI / 2.0, crown + vec3(0.0, 0.02, 0.0), color);
                    self.block(scene, body, [0.24, 0.025, 0.14], crown + vec3(0.0, 0.0, 0.17), color);
                }
                "helmet" => self.ball(scene, body, 0.235, PI * 0.62, crown, color),
                "hardhat" => {
                    self.ball(scene, body, 0.215, PI / 2.0, crown, color);
                    self.drum(scene, body, [0.27, 0.27, 0.025], crown - vec3(0.0, 0.005, 0.0), color);
                }
                "wide" => {
                    self.drum(scene, body, [0.13, 0.17, 0.14], crown + vec3(0.0, 0.07, 0.0), color);
                    self.drum(scene, body, [0.3, 0.3, 0.02], crown, color);
                }
                "mask" => self.ball(scene, body, 0.215, PI, vec3(0.0, 1.1, 0.03), color),
                "visor" => {
                    self.ball(scene, body, 0.225, PI, vec3(0.0, 1.1, 0.0), "stone");
                    self.block(scene, body, [0.3, 0.07, 0.1], vec3(0.0, 1.1, 0.16), color);
                }
                _ => self.ball(scene, body, 0.2, PI * 0.55, vec3(0.0, 1.15, -0.02), color),
            }
        }
        let limb = |scene: &mut Scene, on: Id<Node>, x: f32, y: f32| scene.add(on, Node::group().at(x, y, 0.0));
        let arm_left = limb(scene, body, 0.22 * w, 0.88);
        let arm_right = limb(scene, body, -0.22 * w, 0.88);
        for arm in [arm_left, arm_right] {
            self.block(scene, arm, [0.09, 0.36, 0.09], vec3(0.0, -0.18, 0.0), suit);
        }
        match look.prop.map(|prop| prop.0) {
            Some("briefcase") => {
                self.block(scene, arm_right, [0.07, 0.2, 0.26], vec3(0.0, -0.22, 0.02), "wood");
            }
            Some("crowbar") => {
                let bar = self.drum(scene, arm_right, [0.018, 0.018, 0.5], vec3(0.0, -0.24, 0.1), "stone");
                scene[bar].rot = turn(0.5, 0.0, 0.0);
            }
            Some("wrench") => {
                let bar = self.block(scene, arm_right, [0.04, 0.04, 0.34], vec3(0.0, -0.24, 0.08), "stone");
                scene[bar].rot = turn(0.4, 0.0, 0.0);
            }
            _ => {}
        }
        let leg_left = limb(scene, sized, 0.09 * w, 0.5);
        let leg_right = limb(scene, sized, -0.09 * w, 0.5);
        for leg in [leg_left, leg_right] {
            self.block(scene, leg, [0.13, 0.44, 0.13], vec3(0.0, -0.22, 0.0), trim);
        }
        Figure { root, tilt, body, arm_left, arm_right, leg_left, leg_right }
    }
}
