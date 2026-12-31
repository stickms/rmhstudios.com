//! Scenes that `testing/e2e/games-gl.mjs` draws with this renderer and with three.js, and lays over each other. Each is
//! written twice, here and there, line for line. Never on the site.

use gl::*;
use kit::cx::{Cx, Start};
use kit::{Game, Html, html};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub enum Msg {}

pub struct Proof {
    name: String,
    scene: Scene,
    frame: Frame,
    loader: load::Loader,
    files: Vec<(String, Option<Vec<u8>>)>,
    ready: bool,
    drawn: u32,
    #[cfg(target_arch = "wasm32")]
    renderer: Renderer,
}

fn checks(size: u32) -> Vec<u8> {
    let one = |i: u32| {
        if (i % size / 8 + i / size / 8).is_multiple_of(2) { [255, 255, 255, 255] } else { [60, 90, 160, 255] }
    };
    (0..size * size).flat_map(one).collect()
}

/// Lights, shadow and ground that most of the scenes have.
fn room(scene: &mut Scene, root: Id<Node>) {
    let ground = scene.geometry(shape::plane(30.0, 30.0, 1, 1));
    let paint = scene.material(Material::standard(hex(0x80_88_90)).rough(0.9));
    scene.add(root, Node::mesh(ground, paint).turned(-std::f32::consts::FRAC_PI_2, 0.0, 0.0).receiving());
    let sun = Light::sun(hex(0xff_f0_d8) * 3.0).shadow(Shadow::square(1024, 9.0).depth(1.0, 40.0).bias(-0.0006, 0.03));
    scene.add(root, Node::light(sun).at(5.0, 9.0, 6.0));
    scene.add(root, Node::light(Light::Sky { sky: hex(0x9f_d8_e0) * 1.2, ground: hex(0x3a_55_60) * 1.2 }));
}

impl Proof {
    fn build(&mut self) {
        let Self { scene, .. } = self;
        let root = scene.add(None, Node::group());
        let camera = Camera::new(45.0, 0.1, 100.0).look(vec3(0.0, 4.5, 11.0), vec3(0.0, 1.0, 0.0));
        let mut view = View::new(root, camera).clear(Clear::Color(hex(0x1a_44_50)));
        let mut tone = (Tone::Aces, 1.0);
        let mut bloom = None;
        if self.name != "environment" && self.name != "fighter" {
            room(scene, root);
        }
        match self.name.as_str() {
            "standard" => {
                let ball = scene.geometry(shape::sphere(0.7, 32, 20));
                for i in 0..10 {
                    let (x, y) = ((i % 5) as f32, (i / 5) as f32);
                    let paint = Material::standard(hex(0xc8_9a_5a)).rough(0.05 + x * 0.23).metal(y);
                    let paint = scene.material(paint);
                    scene.add(root, Node::mesh(ball, paint).at(x * 1.8 - 3.6, 0.8 + y * 1.7, -y).solid());
                }
                let cube = scene.geometry(shape::cuboid(1.0, 1.0, 1.0));
                let flat = scene.material(Material::standard(hex(0xe8_60_4c)).flat());
                scene.add(
                    root,
                    Node::mesh(cube, flat).at(-2.0, 0.6, 3.0).turned(0.3, 0.6, 0.1).scaled(1.0, 1.4, -0.6).solid(),
                );
                scene.add(root, Node::light(Light::lamp(hex(0xff_40_80) * 30.0, 12.0)).at(-4.0, 2.0, 3.0));
                let spot = Light::Spot {
                    color: hex(0x60_a0_ff) * 200.0,
                    target: vec3(3.0, 0.0, 2.0),
                    distance: 0.0,
                    decay: 2.0,
                    angle: 0.35,
                    penumbra: 0.5,
                    shadow: None,
                };
                scene.add(root, Node::light(spot).at(6.0, 7.0, 5.0));
            }
            "materials" => {
                let map =
                    Texture { srgb: true, mips: true, ..Texture::data(64, 64, texture::Format::Rgba8, checks(64)) };
                let map = scene.texture(map.repeat());
                let ball = scene.geometry(shape::ball(0.8, 5));
                let cloth = Material { bump_map: Some(map), bump_scale: 0.35, ..Material::standard(hex(0xd0_50_60)) };
                let cloth = cloth.map(map).rough(0.9);
                let velvet = Material { sheen: hex(0xff_80_a0) * 0.65, sheen_roughness: 0.85, ..cloth.clone() };
                let twice = Material { uv: vec4(3.0, 2.0, 0.1, 0.0), map: Some(map), ..Material::standard(Vec3::ONE) };
                for (i, paint) in [cloth, velvet, twice].into_iter().enumerate() {
                    let paint = scene.material(paint);
                    scene.add(root, Node::mesh(ball, paint).at(i as f32 * 2.0 - 4.0, 0.9, 0.0).solid());
                }
                let glass = Material { side: Side::Both, ..Material::standard(hex(0xbf_e8_de)).rough(0.1).clear(0.35) };
                let glass = scene.material(glass);
                let tube = scene.geometry(shape::cylinder_part(0.8, 0.6, 1.8, 16, 1, true, 0.0, std::f32::consts::TAU));
                scene.add(root, Node::mesh(tube, glass).at(2.2, 1.0, 0.5));
                let light = scene.material(Material::basic(hex(0x40_80_ff)).blend(Blend::Add).depth(false));
                let disc = scene.geometry(shape::circle(0.9, 24));
                scene.add(root, Node::mesh(disc, light).at(3.8, 1.2, 1.0));
                let mut torus = shape::torus(0.7, 0.25, 10, 24);
                torus.colors = torus.positions.iter().map(|p| vec4(p.x + 0.5, p.y + 0.5, 0.4, 1.0)).collect();
                let torus = scene.geometry(torus);
                let colors = scene.material(Material::standard(Vec3::ONE).vertex_colors().rough(0.4));
                scene.add(root, Node::mesh(torus, colors).at(4.2, 1.0, -1.0).solid());
                let cube = scene.geometry(shape::cuboid(0.4, 0.4, 0.4));
                let white = scene.material(Material::standard(Vec3::ONE).rough(0.7));
                let many = (0..40).map(|i| {
                    let k = i as f32;
                    let at =
                        place(vec3(k * 0.26 - 5.0, 0.3 + (k * 0.7).sin() * 0.2, 3.0), turn(k, k * 0.3, 0.0), Vec3::ONE);
                    Instance::new(at).tinted(vec3(k / 40.0, 0.5, 1.0 - k / 40.0))
                });
                let many = scene.instances(Instances(many.collect()));
                scene.add(root, Node::many(cube, white, many).solid());
                tone = (Tone::None, 1.0);
            }
            "bloom" => {
                view = view.fog(Fog::Dense { color: hex(0x1a_44_50), density: 0.06 });
                let ball = scene.geometry(shape::ball(0.6, 2));
                for (i, color) in [0x8f_f5_d2, 0xff_c9_8a, 0xe8_60_4c].into_iter().enumerate() {
                    let glow = scene.material(Material::basic(hex(color) * 4.0));
                    let dull = scene.material(Material::standard(hex(color)));
                    let x = i as f32 * 2.6 - 2.6;
                    scene.add(root, Node::mesh(ball, glow).at(x, 2.4, -(i as f32) * 2.0));
                    scene.add(root, Node::mesh(ball, dull).at(x, 0.7, 1.0).solid());
                }
                (tone, bloom) = ((Tone::Aces, 0.92), Some((0.42, 0.55, 1.25)));
            }
            "shaders" => {
                view = view.fog(Fog::Linear { color: hex(0x1a_44_50), near: 8.0, far: 24.0 });
                let waves = scene.shader(Shader {
                    vertex_head: "uniform float uTime;".into(),
                    vertex: "position.y += sin(position.x * 3.0 + uTime) * 0.2;".into(),
                    color: "base.rgb *= 0.5 + 0.5 * step(0.5, fract(vWorld.x * 2.0));".into(),
                    light: "direct *= 0.5;".into(),
                    ..Shader::default()
                });
                let cloth = scene.geometry(shape::cuboid_in(6.0, 1.0, 2.0, [40, 1, 1]));
                let paint = scene.material(Material::standard(hex(0xf2_b4_41)).shader(waves).set("uTime", 1.0));
                scene.add(root, Node::mesh(cloth, paint).at(0.0, 1.0, 0.0).solid());
                let dots = Shader::whole(
                    "in float aSize;\nout float vSize;\nvoid main() { vSize = aSize; vec4 p = uView * uModel * vec4(aPosition, 1.0);\n\
                     gl_PointSize = aSize * 400.0 / -p.z; gl_Position = uProj * p; }",
                    "in float vSize;\nvoid main() { float r = length(gl_PointCoord - 0.5) * 2.0; if (r > 1.0) discard;\n\
                     outColor = vec4(encode(vec3(vSize, 0.6, 0.3)), 1.0 - r); }",
                );
                let dots = scene.shader(dots);
                let places = (0..30).map(|i| vec3(i as f32 * 0.3 - 4.5, 2.5 + (i as f32).sin() * 0.5, 0.0)).collect();
                let sizes = (0..30).map(|i| 0.2 + (i % 5) as f32 * 0.1).collect();
                let points = scene.geometry(Geometry::points(places).with("aSize", 1, sizes));
                let paint = scene.material(Material::custom(dots).blend(Blend::Alpha).depth(false));
                scene.add(root, Node::mesh(points, paint).always());
                let lines = shape::edges(&shape::cuboid(2.0, 2.0, 2.0), 1.0);
                let (lines, ink) = (scene.geometry(lines), scene.material(Material::basic(hex(0xff_ff_ff))));
                scene.add(root, Node::mesh(lines, ink).at(4.0, 1.5, 0.0).turned(0.2, 0.4, 0.0));
                let map = Texture { srgb: true, ..Texture::data(64, 64, texture::Format::Rgba8, checks(64)) };
                let map = scene.texture(map);
                let label = scene.material(Material::basic(Vec3::ONE).map(map).clear(0.8));
                let at = place(vec3(-4.0, 3.0, 0.0), turn(0.0, 0.0, 0.4), vec3(1.5, 0.75, 1.0));
                let at = scene.instances(Instances(vec![Instance::new(at)]));
                scene.add(root, Node::sprites(label, at));
            }
            "environment" => {
                let around = scene.add(None, Node::group());
                let sheet = scene.geometry(shape::plane(1.0, 1.0, 1, 1));
                let sheets = [
                    (0x33_cc_ff, 2.5, vec3(-6.0, 4.0, -4.0)),
                    (0xff_33_66, 2.5, vec3(6.0, 4.0, 4.0)),
                    (0xff_cc_88, 1.2, vec3(0.0, 8.0, 0.0)),
                ];
                for (color, power, at) in sheets {
                    let paint = Material { side: Side::Both, ..Material::basic(hex(color) * power) };
                    let paint = scene.material(paint);
                    let id = scene.add(around, Node::mesh(sheet, paint).at(at.x, at.y, at.z).scaled(8.0, 8.0, 1.0));
                    let mut eye = Camera::new(1.0, 0.1, 1.0);
                    eye.at = at;
                    eye.aim(Vec3::ZERO, vec3(0.1, 1.0, 0.0));
                    scene[id].rot = eye.rot;
                }
                let ball = scene.geometry(shape::sphere(0.9, 48, 32));
                for i in 0..10 {
                    let (x, y) = ((i % 5) as f32, (i / 5) as f32);
                    let paint = scene.material(Material::standard(hex(0xd0_d0_d0)).rough(x * 0.25).metal(y));
                    scene.add(root, Node::mesh(ball, paint).at(x * 2.0 - 4.0, y * 2.0, 0.0));
                }
                view = view.environment(Environment::Of(around), 1.0);
            }
            "fighter" => {
                room(scene, root);
                self.loader.fetch("/kowloon/fighter/ybot.glb");
                self.loader.fetch("/kowloon/fighter/hook.glb");
                self.ready = false;
            }
            _ => {}
        }
        self.frame = Frame::of(view).tone(tone.0, tone.1);
        if let Some((strength, radius, threshold)) = bloom {
            self.frame = self.frame.clone().bloom(strength, radius, threshold);
        }
    }

    /// Body first, then what it does.
    fn arrive(&mut self) {
        self.files.extend(self.loader.arrived());
        if self.ready || self.files.len() < 2 {
            return;
        }
        self.files.sort_by_key(|file| !file.0.ends_with("ybot.glb"));
        let mut models = self.files.iter().map(|(_, bytes)| {
            let bytes = bytes.as_ref().expect("the file");
            gltf::read(bytes, "").expect("a model")
        });
        let (Some(body), Some(hook)) = (models.next(), models.next()) else { return };
        let actor = body.keep(&mut self.scene).spawn(&mut self.scene, self.frame.views[0].root);
        self.scene[actor.root].scale = Vec3::splat(0.025);
        let mut mixer = Mixer::new(actor.root);
        let action = mixer.add(&self.scene, hook.clips[0].clone());
        mixer.play(action);
        mixer.update(&mut self.scene, 0.4);
        self.ready = true;
    }
}

impl Game for Proof {
    const ID: &'static str = "gl-proof";
    const NAME: &'static str = "Proof";
    const CANVAS: bool = true;
    type Msg = Msg;

    fn new(start: &Start, _: &mut Cx<Msg>) -> Self {
        let mut scene = Scene::new();
        let root = scene.add(None, Node::group());
        let mut this = Self {
            name: start.query("scene").unwrap_or("standard").into(),
            scene,
            frame: Frame::of(View::new(root, Camera::new(45.0, 0.1, 100.0))),
            loader: load::Loader::new(),
            files: Vec::new(),
            ready: true,
            drawn: 0,
            #[cfg(target_arch = "wasm32")]
            renderer: Renderer::new(Quality { shadow_size: 4096, ..Quality::HIGH }),
        };
        this.build();
        this
    }

    fn update(&mut self, msg: Msg, _: &mut Cx<Msg>) {
        match msg {}
    }

    fn view(&self) -> Html {
        html! {
            canvas data-canvas="" aria-label="A scene" style="display:block;width:640px;height:400px" {}
            output { @if self.ready && self.drawn > 2 { "drawn" } }
        }
    }

    fn moving(&self) -> bool {
        true
    }

    fn frame(&mut self, _: &mut Cx<Msg>) {
        self.arrive();
    }

    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas) {
        if self.renderer.draw(on, &mut self.scene, &self.frame) {
            self.drawn += 1;
        } else {
            self.drawn = 0;
        }
    }
}

kit::page!(Proof);
