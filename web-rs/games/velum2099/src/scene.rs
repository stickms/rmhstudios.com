//! The city on the canvas (`scene/CyberpunkScene.ts`, and the meshes of `Vehicle.ts`, `MissionManager.ts`, `Weapon.ts`,
//! `StoryManager.ts` and `RemotePlayers.ts`), on `web-rs/games/gl`. It reads the drive and changes nothing in it.
//!
//! What stands in a block is the engine's (`engine::world`); how it looks is here. One block is a few batches of
//! instances, so that eighty of them are a few hundred draws.
//! The pictures on walls, road, ground and billboards are the React page's own files (`public/textures/velum2099`).
//! The React page hands its last pass's numbers to the screen as they are, in linear light; the renderer here would
//! encode them, so the last pass undoes that beforehand (`RETRO`).

use std::collections::BTreeMap;
use std::f32::consts::FRAC_PI_2;

use gl::{
    Blend, Bloom, Camera, Clear, Fog, Frame, Geometry, Id, Instance, Instances, Light, Mat4, Material, Node, Quat,
    Scene, Shader, Side, Texture, Tone, Value, Vec3, Vec4, View, hex, place, shape, turn, vec3,
};

use crate::engine::SCREENS;
use crate::engine::online::Ghosts;
use crate::engine::settings::Settings;
use crate::engine::sim::Sim;
use crate::engine::story::{Current, color_for};
use crate::engine::tables::Kind;
use crate::engine::world::{
    Block, CHUNK_SIZE, Chunk, HIGHWAY_HEIGHT as H, HIGHWAY_WIDTH as W, ROAD_WIDTH, highway_pillars, lamp_posts,
    light_posts, seeded,
};

const SIZE: f32 = CHUNK_SIZE as f32;
const ROAD: f32 = ROAD_WIDTH as f32;

/// The shapes everything is made of, each of size 1.
#[derive(Clone, Copy)]
struct Shapes {
    cube: Id<Geometry>,
    pole: Id<Geometry>,
    ball: Id<Geometry>,
    cone: Id<Geometry>,
    lampshade: Id<Geometry>,
    disc: Id<Geometry>,
    ring: Id<Geometry>,
    torus: Id<Geometry>,
    pillar: Id<Geometry>,
    /// Faces +z.
    plane: Id<Geometry>,
}

/// How a thing takes light.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Paint {
    /// Lit, tinted by the instance.
    Matte,
    /// Its own colour.
    Neon,
    /// Added to what is behind: beams and glows.
    Beam,
    /// Half seen: glass, lamp shades, discs on the road.
    Haze,
    /// A building's side, the facade's picture over it (`data`: the building's middle and the picture's repeat).
    Wall,
    Road,
    Ground,
    /// A screen on a building (`data`: what it shows, see `SIGN`).
    Sign,
}

/// One for each [`Paint`].
type Materials = [Id<Material>; 8];

/// Instances sorted by what they are made of: a dozen kinds at most.
#[derive(Default)]
struct Batch(Vec<(Id<Geometry>, Paint, Vec<Instance>)>);

impl Batch {
    fn put(&mut self, shape: Id<Geometry>, paint: Paint, at: Mat4, color: Vec3, opacity: f32) {
        self.put_data(shape, paint, at, color.extend(opacity), Vec4::ZERO);
    }

    fn put_data(&mut self, shape: Id<Geometry>, paint: Paint, at: Mat4, color: Vec4, data: Vec4) {
        let mut instance = Instance::new(at);
        instance.color = color;
        instance.data = data;
        match self.0.iter_mut().find(|(s, p, _)| *s == shape && *p == paint) {
            Some((_, _, list)) => list.push(instance),
            None => self.0.push((shape, paint, vec![instance])),
        }
    }
}

/// A box of this size, here, turned about y.
fn at(pos: Vec3, size: Vec3, ry: f32) -> Mat4 {
    place(pos, turn(0.0, ry, 0.0), size)
}

/// The material with its picture so many times over.
fn repeated(mut material: Material, times: f32) -> Material {
    material.uv = Vec4::new(times, times, 0.0, 0.0);
    material
}

/// A block's lines, one pixel wide: the outlines of its buildings and, over a road, its cables.
///
/// The React page means to outline only when `/edges` says so, but the loop that hides what is out of sight shows every
/// mesh it keeps, the outlines too: they are always there, and so they are here.
fn lines(chunk: &Chunk, palette: usize) -> Geometry {
    let (mut ends, mut colors) = (Vec::new(), Vec::new());
    for building in &chunk.buildings {
        let [x, y, z] = building.pos.map(|v| v as f32);
        let half = Vec3::from(building.size.map(|v| v as f32 + 0.1)) / 2.0;
        let color = neon(palette, chunk.cx, chunk.cz, 2100.0 + f64::from(building.idx)).extend(1.0);
        let corner = |i: usize| {
            let side = |bit: usize| if i & bit == 0 { -1.0 } else { 1.0 };
            vec3(x, y, z) + half * vec3(side(1), side(2), side(4))
        };
        for i in 0..8 {
            for bit in [1, 2, 4] {
                if i & bit == 0 {
                    ends.extend([corner(i), corner(i | bit)]);
                    colors.extend([color; 2]);
                }
            }
        }
    }
    if matches!(chunk.block, Block::RoadNs | Block::RoadEw) {
        cables(chunk, &mut ends, &mut colors);
    }
    let mut lines = Geometry::lines(ends);
    lines.colors = colors;
    lines
}

/// The cables of a block of road (`_addPowerLines`): three sagging across it, and four from its posts to its ends.
fn cables(chunk: &Chunk, ends: &mut Vec<Vec3>, colors: &mut Vec<Vec4>) {
    let ns = chunk.block == Block::RoadNs;
    let (wx, wz) = (chunk.cx as f32 * SIZE, chunk.cz as f32 * SIZE);
    let [a, b] = lamp_posts(wx.into(), wz.into(), ns).map(|(x, z)| vec3(x as f32, 0.0, z as f32));
    let mut hang = |from: Vec3, mid: Vec3, to: Vec3, parts: usize, opacity: f32| {
        let point = |t: f32| from.lerp(mid, t).lerp(mid.lerp(to, t), t);
        for i in 0..parts {
            ends.extend([point(i as f32 / parts as f32), point((i + 1) as f32 / parts as f32)]);
            colors.extend([hex(0x333344).extend(opacity); 2]);
        }
    };
    for cable in 0..3 {
        let y = 7.0 - cable as f32 * 0.4;
        let (from, to) = (a + Vec3::Y * y, b + Vec3::Y * y);
        hang(from, from.lerp(to, 0.5) - Vec3::Y * (1.5 + cable as f32 * 0.3), to, 12, 0.7);
    }
    let along = if ns { Vec3::Z } else { Vec3::X } * (SIZE / 2.0);
    for post in [a, b] {
        for way in [-1.0, 1.0] {
            let end = post + along * way;
            hang(post + Vec3::Y * 7.0, post.lerp(end, 0.5) + Vec3::Y * 5.8, end + Vec3::Y * 6.8, 8, 0.6);
        }
    }
}

/// A group whose batches are made anew when what they show changes.
struct Set {
    root: Id<Node>,
    nodes: Vec<(Id<Node>, Id<Instances>)>,
    /// A block's cables: a mesh of its own.
    wires: Option<(Id<Node>, Id<Geometry>)>,
}

impl Set {
    fn new(scene: &mut Scene, parent: Id<Node>) -> Self {
        Self { root: scene.add(parent, Node::group()), nodes: Vec::new(), wires: None }
    }

    fn fill(&mut self, scene: &mut Scene, materials: &Materials, batch: Batch) {
        self.empty(scene);
        for (shape, paint, list) in batch.0 {
            let instances = scene.instances(Instances(list));
            let node = scene.add(self.root, Node::many(shape, materials[paint as usize], instances));
            self.nodes.push((node, instances));
        }
    }

    fn empty(&mut self, scene: &mut Scene) {
        for (node, instances) in self.nodes.drain(..) {
            scene.remove(node);
            scene.drop_instances(instances);
        }
        if let Some((node, geometry)) = self.wires.take() {
            scene.remove(node);
            scene.drop_geometry(geometry);
        }
    }

    fn remove(mut self, scene: &mut Scene) {
        self.empty(scene);
        scene.remove(self.root);
    }
}

pub struct City {
    pub scene: Scene,
    root: Id<Node>,
    shapes: Shapes,
    materials: Materials,
    /// Cables, and the tail lights' trails.
    wire: Id<Material>,
    trails: [Id<Geometry>; 2],
    plates: Vec<Plate>,
    /// The stylized picture of the live stream; white until one comes.
    pub live: Id<Texture>,
    chunks: BTreeMap<(i32, i32), Set>,
    /// What moves: made again each frame.
    moving: Set,
    rain: Id<Material>,
    fill: Id<Node>,
    car_light: Id<Node>,
    retro: Id<Shader>,
    camera: Vec3,
    palette: Option<usize>,
    wheel: f32,
}

fn neon(palette: usize, cx: i32, cz: i32, idx: f64) -> Vec3 {
    let neons = &SCREENS.palettes[palette].neons;
    hex(neons[(seeded(cx, cz, idx) * neons.len() as f64) as usize % neons.len()])
}

fn hsl(h: f64, s: f64, l: f64) -> Vec3 {
    let a = s * l.min(1.0 - l);
    let part = |n: f64| {
        let k = (n + h * 12.0) % 12.0;
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    let linear = |c: f64| if c < 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    vec3(linear(part(0.0)) as f32, linear(part(8.0)) as f32, linear(part(4.0)) as f32)
}

const TRAIL: usize = 12;
const TEXTURES: &str = "/textures/velum2099/";

/// A name over another driver's car (`RemotePlayers._setNameplate`).
struct Plate {
    id: String,
    name: String,
    node: Id<Node>,
    instances: Id<Instances>,
    material: Id<Material>,
    texture: Id<Texture>,
}

/// What a rooftop screen may scroll.
const PHRASES: [&str; 10] = [
    "新上海 — 未来属于我们",
    "NEURODRIVE",
    "量子引擎 v2.0",
    "赛博空间",
    "神经网络在线",
    "SYSTEM ONLINE",
    "意识上传",
    "阿拉萨卡科技",
    "NEON CITY",
    "数据链路激活",
];

/// The canvases are the page's: a test has one clear pixel for each.
fn scroll_texture() -> Texture {
    #[cfg(target_arch = "wasm32")]
    return Texture::drawn(256, 128 * PHRASES.len() as u32, |pen| {
        pen.set_fill_style_str("#000");
        pen.fill_rect(0.0, 0.0, 256.0, 1280.0);
        pen.set_font("bold 36px monospace");
        pen.set_fill_style_str("#fff");
        pen.set_text_baseline("middle");
        for (row, text) in PHRASES.iter().enumerate() {
            pen.save();
            pen.begin_path();
            pen.rect(0.0, row as f64 * 128.0, 256.0, 128.0);
            pen.clip();
            let _ = pen.fill_text(&format!("{text}   {text}"), 10.0, row as f64 * 128.0 + 64.0);
            pen.restore();
        }
    })
    .wrap(gl::texture::Wrap::Repeat, gl::texture::Wrap::Clamp);
    #[cfg(not(target_arch = "wasm32"))]
    Texture::data(1, 1, gl::texture::Format::Rgba8, vec![0; 4])
}

#[cfg_attr(not(target_arch = "wasm32"), allow(unused_variables))]
fn plate_texture(name: &str, color: u32) -> Texture {
    #[cfg(target_arch = "wasm32")]
    return Texture::drawn(256, 64, |pen| {
        let color = format!("#{color:06x}");
        pen.set_font("bold 34px \"VT323\", monospace");
        pen.set_text_align("center");
        pen.set_text_baseline("middle");
        pen.set_shadow_color(&color);
        pen.set_shadow_blur(12.0);
        pen.set_line_width(6.0);
        pen.set_stroke_style_str("rgba(0,0,0,0.8)");
        let _ = pen.stroke_text(name, 128.0, 34.0);
        pen.set_fill_style_str(&color);
        let _ = pen.fill_text(name, 128.0, 34.0);
    });
    #[cfg(not(target_arch = "wasm32"))]
    Texture::data(1, 1, gl::texture::Format::Rgba8, vec![0; 4])
}

/// The facade over a building's part, with the UVs three.js gives an extruded shape: `u` along the wall, `v` from the
/// roof down on the walls, and the plan itself on the roof.
const WALL_HEAD: &str = "uniform sampler2D uWall;";
const WALL_COLOR: &str = "vec3 face = normalize(cross(dFdx(vWorld), dFdy(vWorld)));
vec2 here = vWorld.xz - vData.xy;
vec2 spot = abs(face.y) > 0.5 ? vec2(here.x, -here.y) : vec2(abs(face.x) > abs(face.z) ? -here.y : here.x, 1.0 - vWorld.y);
base.rgb *= texture(uWall, spot * vData.zw).rgb;";

/// The screens of the city. `vData.x`: 0 a billboard (`y` its cell of the atlas, `z` its flicker), 1 scrolling words
/// (`y` which), 2 running colours, 3 an eye that watches the car (`yz` where it hangs).
const SIGN_HEAD: &str = "uniform sampler2D uAtlas, uText; uniform float uTime; uniform vec3 uCar;";
const SIGN_COLOR: &str = "vec3 night = vec3(0.003, 0.003, 0.0075);
if (vData.x < 0.5) {
  vec2 cell = vec2(mod(vData.y, 4.0), floor(vData.y / 4.0));
  base.rgb *= texture(uAtlas, vUv * vec2(0.25, 0.5) + vec2(cell.x * 0.25, 0.5 - cell.y * 0.5)).rgb;
  base.a *= 0.5 + 0.5 * sin(uTime * 3.0 + vData.z);
} else if (vData.x < 1.5) {
  float on = texture(uText, vec2(vUv.x + uTime * 0.3, (vUv.y + 9.0 - vData.y) * 0.1)).r;
  base.rgb = mix(night, base.rgb, on);
} else if (vData.x < 2.5) {
  float hue = fract(uTime * 0.2 + vUv.x * 2.0);
  base.rgb = clamp(vec3(abs(hue * 6.0 - 3.0) - 1.0, 2.0 - abs(hue * 6.0 - 2.0), 2.0 - abs(hue * 6.0 - 4.0)), 0.0, 1.0) * 0.8;
} else {
  vec2 to = uCar.xz - vData.yz;
  vec2 p = vUv - 0.5;
  vec2 iris = p - vec2(to.x / max(length(to), 0.001) * 0.25 * 0.15, 0.0);
  base.rgb = night;
  if (length(p / vec2(0.4, 0.35)) < 1.0) base.rgb = vec3(0.807);
  if (length(iris) < 0.22) base.rgb = vec3(0.0, 0.604, 1.0);
  if (length(iris) < 0.099) base.rgb = vec3(0.0);
  if (length(iris - vec2(-0.044, 0.044)) < 0.0264) base.rgb = vec3(1.0);
}";

const SKY_VERTEX: &str = "vWorld = vWorld;";
const SKY_COLOR: &str = "float h = normalize(vWorld).y;
light = mix(uSkyLo, uSkyHi, smoothstep(-0.1, 0.5, h)) + uSkyGlow * exp(-abs(h) * 8.0) * 0.35;";
const RAIN_HEAD: &str = "layout(location = 12) in float aFall; uniform float uTime; uniform vec3 uCar;";
const RAIN_VERTEX: &str = "position.y = mod(position.y - aFall * uTime * 60.0, 61.0) - 1.0;
position.x = mod(position.x - uCar.x + 100.0, 200.0) - 100.0 + uCar.x;
position.z = mod(position.z - uCar.z + 100.0, 200.0) - 100.0 + uCar.z;
gl_PointSize = 24.0 / max(1.0, -(uView * vec4(position, 1.0)).z);";
/// `RetroShader`, without its split of colours, which `Post::fringe` does, then `LiveBlendShader`. The last line takes
/// off beforehand the encoding the renderer adds: the React page shows these numbers as they are.
const RETRO: &str = "uniform sampler2D uLive;
uniform float uTime, uScan, uBlend;
float hash(float n) { return fract(sin(n) * 43758.5453); }
void main() {
  vec2 uv = vUv;
  float line = floor(uv.y * 300.0 + uTime * 40.0);
  uv.x += (hash(line + floor(uTime * 7.0)) - 0.5) * 0.0006;
  uv.x += step(0.99, hash(floor(uTime * 4.0))) * (hash(line * 0.1 + uTime) - 0.5) * 0.003;
  uv.x += sin(uv.y * 3.0 + uTime * 1.5) * 0.00015;
  vec3 color = texture(uPicture, uv).rgb;
  color *= 1.0 + (hash(floor(uTime * 12.0)) - 0.5) * 0.008;
  color -= sin(uv.y * 800.0 + uTime * 2.0) * uScan;
  float band = smoothstep(0.02, 0.0, abs(uv.y - fract(uTime * 0.08)));
  color += band * (hash(uv.x * 100.0 + uTime * 50.0) - 0.5) * 0.03;
  color *= smoothstep(0.9, 0.4, length(uv - 0.5)) * 0.1 + 0.9;
  color = max(mix(color, texture(uLive, vUv).rgb, uBlend), 0.0);
  color = mix(pow((color + 0.055) / 1.055, vec3(2.4)), color / 12.92, vec3(lessThanEqual(color, vec3(0.04045))));
  outColor = vec4(color, 1.0);
}";

impl City {
    /// `density` is the quality's share of the rain; `assets` what goes before a path of `public/`.
    pub fn new(density: f32, assets: &str) -> Self {
        let mut scene = Scene::new();
        let root = scene.add(None, Node::group());
        let shapes = Shapes {
            cube: scene.geometry(shape::cuboid(1.0, 1.0, 1.0)),
            pole: scene.geometry(shape::cylinder(0.5, 0.5, 1.0, 8)),
            ball: scene.geometry(shape::sphere(0.5, 8, 8)),
            cone: scene.geometry(shape::cone(0.5, 1.0, 8)),
            lampshade: scene.geometry(shape::cylinder_part(0.0, 0.5, 1.0, 12, 1, true, 0.0, std::f32::consts::TAU)),
            disc: scene.geometry(shape::circle(1.0, 28).turned(-FRAC_PI_2, 0.0, 0.0)),
            ring: scene.geometry(shape::ring(0.75, 1.0, 36).turned(-FRAC_PI_2, 0.0, 0.0)),
            torus: scene.geometry(shape::torus(4.2, 0.32, 8, 28)),
            pillar: scene.geometry(shape::cylinder(1.0, 1.0, 1.0, 14)),
            plane: scene.geometry(shape::plane(1.0, 1.0, 1, 1)),
        };
        let picture = |scene: &mut Scene, name: &str| {
            scene.texture(Texture::url([assets, TEXTURES, name].concat()).repeat().anisotropy(8.0))
        };
        let wall = picture(&mut scene, "buildings/facade_a.png");
        let road = picture(&mut scene, "roads/road_atlas.png");
        let ground = picture(&mut scene, "ground/ground_tile.png");
        let atlas = picture(&mut scene, "billboards/billboard_atlas.png");
        let words = scene.texture(scroll_texture());
        let live = scene.texture(Texture::data(1, 1, gl::texture::Format::Rgba8, vec![0; 4]));
        let wall_shader =
            scene.shader(Shader { fragment_head: WALL_HEAD.into(), color: WALL_COLOR.into(), ..Shader::default() });
        let sign_shader =
            scene.shader(Shader { fragment_head: SIGN_HEAD.into(), color: SIGN_COLOR.into(), ..Shader::default() });
        let white = Vec3::ONE;
        let materials = [
            scene.material(Material::standard(white).rough(0.6).metal(0.2)),
            scene.material(Material::basic(white)),
            scene.material(Material::basic(white).blend(Blend::Add).side(Side::Both).depth(false)),
            scene.material(Material::basic(white).blend(Blend::Alpha).depth(false)),
            scene.material(Material::standard(white).rough(0.75).metal(0.2).shader(wall_shader).set("uWall", wall)),
            scene.material(repeated(Material::standard(white).rough(0.5).metal(0.15).map(road), SIZE / 16.0)),
            scene.material(repeated(Material::standard(white).rough(0.85).map(ground), SIZE / 12.0)),
            scene.material(
                Material::basic(white)
                    .blend(Blend::Alpha)
                    .depth(false)
                    .shader(sign_shader)
                    .set("uAtlas", atlas)
                    .set("uText", words),
            ),
        ];
        let wire = scene.material(Material::basic(white).blend(Blend::Alpha).vertex_colors().depth(false));
        let mut glow = Material::basic(white).blend(Blend::Add).vertex_colors().depth(false);
        glow.fogged = false;
        let glow = scene.material(glow);
        let trails = [(); 2].map(|()| {
            let mut line = Geometry::lines(vec![Vec3::ZERO; (TRAIL - 1) * 2]).lively();
            // Each pair of ends fades from the car back.
            line.colors = (0..(TRAIL - 1) * 2)
                .map(|i| hex(0xff1122).extend((1.0 - i.div_ceil(2) as f32 / TRAIL as f32) * 0.4))
                .collect();
            let line = scene.geometry(line);
            scene.add(root, Node::mesh(line, glow).always());
            line
        });
        scene.uniforms.set("uLive", Value::Tex(live));
        scene.uniforms.set("uBlend", 0.0);

        // `AmbientLight`, `DirectionalLight`, `HemisphereLight` and the two that follow the car.
        scene.add(root, Node::light(Light::Ambient(hex(0x667799) * 3.0)));
        scene.add(root, Node::light(Light::sun(hex(0xaabbdd) * 2.0)).at(10.0, 50.0, -20.0));
        scene.add(root, Node::light(Light::Sky { sky: hex(0x8866cc) * 2.0, ground: hex(0x445566) * 2.0 }));
        let car_light =
            scene.add(root, Node::light(Light::Lamp { color: hex(0x00ffff) * 6.0, distance: 80.0, decay: 1.5 }));
        let fill =
            scene.add(root, Node::light(Light::Lamp { color: hex(0xff6633) * 4.0, distance: 100.0, decay: 2.0 }));

        let sky = scene.shader(Shader {
            vertex: SKY_VERTEX.into(),
            fragment_head: "uniform vec3 uSkyLo, uSkyHi, uSkyGlow;".into(),
            fog: SKY_COLOR.into(),
            ..Shader::default()
        });
        let dome = scene.geometry(shape::sphere(600.0, 32, 32));
        let mut dome_material = Material::basic(white).shader(sky).side(Side::Back).depth(false);
        dome_material.toned = false;
        let dome_material = scene.material(dome_material);
        scene.add(root, Node::mesh(dome, dome_material).always().order(-10));

        let rain_shader =
            scene.shader(Shader { vertex_head: RAIN_HEAD.into(), vertex: RAIN_VERTEX.into(), ..Shader::default() });
        let count = (10_000.0 * density) as usize;
        // The drops' places are a matter of their number: no draw is spent on them.
        let spread = |i: usize, salt: f64| seeded(i as i32, 7, salt) as f32;
        let places: Vec<Vec3> = (0..count)
            .map(|i| vec3((spread(i, 1.0) - 0.5) * 200.0, spread(i, 2.0) * 60.0, (spread(i, 3.0) - 0.5) * 200.0))
            .collect();
        let falls = (0..count).map(|i| 0.4 + spread(i, 4.0) * 0.6).collect();
        let drops = scene.geometry(Geometry::points(places).with("aFall", 1, falls));
        let rain = scene.material(Material::basic(hex(0x8888cc)).shader(rain_shader).clear(0.5).depth(false));
        scene.add(root, Node::mesh(drops, rain).always());

        let retro = scene.shader(Shader::whole("", RETRO));
        let moving = Set::new(&mut scene, root);
        Self {
            scene,
            root,
            shapes,
            materials,
            wire,
            trails,
            plates: Vec::new(),
            live,
            chunks: BTreeMap::new(),
            moving,
            rain,
            fill,
            car_light,
            retro,
            camera: vec3(0.0, 5.0, 12.0),
            palette: None,
            wheel: 0.0,
        }
    }

    /// Brings the scene to the drive, and says what to draw.
    pub fn frame(
        &mut self,
        sim: &Sim,
        palette: usize,
        settings: &Settings,
        ghosts: &Ghosts,
        time: f32,
        dt: f32,
    ) -> Frame {
        let colors = &SCREENS.palettes[palette];
        let car = &sim.car;
        let pos = vec3(car.pos[0] as f32, car.pos[1] as f32, car.pos[2] as f32);
        let ry = car.ry as f32;

        if self.palette != Some(palette) {
            self.palette = Some(palette);
            for (_, set) in std::mem::take(&mut self.chunks) {
                set.remove(&mut self.scene);
            }
            self.scene[self.car_light].what =
                gl::What::Light(Light::Lamp { color: hex(colors.vehicle_light) * 6.0, distance: 80.0, decay: 1.5 });
            self.scene[self.fill].what =
                gl::What::Light(Light::Lamp { color: hex(colors.fill_light) * 4.0, distance: 100.0, decay: 2.0 });
            self.scene[self.rain].color = hex(colors.rain);
        }
        let sky = |c: &[f64]| vec3(c[0] as f32, c[1] as f32, c[2] as f32);
        self.scene.uniforms.set("uSkyLo", sky(&colors.sky_lo));
        self.scene.uniforms.set("uSkyHi", sky(&colors.sky_hi));
        self.scene.uniforms.set("uSkyGlow", sky(&colors.sky_glow));
        self.scene.uniforms.set("uTime", time);
        self.scene.uniforms.set("uCar", pos);
        self.scene.uniforms.set("uScan", if settings.scanlines { 0.06 } else { 0.0 });
        self.scene[self.car_light].at = pos + vec3(0.0, 8.0, -5.0);
        self.scene[self.fill].at = pos + vec3(5.0, 12.0, -15.0);

        self.blocks(sim, palette);
        self.trail(car);
        self.name_cars(ghosts);
        let mut batch = Batch::default();
        self.wheel += (car.velocity as f32) * dt * 3.0;
        self.car(&mut batch, car, settings, time);
        self.traffic(&mut batch, sim, palette);
        self.pursuit(&mut batch, sim);
        self.markers(&mut batch, sim, time);
        for g in &ghosts.0 {
            let at = vec3(g.pos[0] as f32, g.pos[1] as f32, g.pos[2] as f32);
            let to = place(at, turn(0.0, g.ry as f32, 0.0), Vec3::ONE);
            self.body(&mut batch, to, hex(g.color), hex(g.color).extend(0.4));
        }
        self.moving.fill(&mut self.scene, &self.materials, batch);

        // The camera: behind the car, eased, and never further than 3 m behind where it would be.
        let target = pos
            + vec3(
                ry.sin() * settings.camera_distance as f32,
                settings.camera_height as f32,
                ry.cos() * settings.camera_distance as f32,
            );
        self.camera = self.camera.lerp(target, 1.0 - (-8.0 * dt).exp());
        let lag = self.camera - target;
        if lag.length() > 3.0 {
            self.camera = target + lag.normalize() * 3.0;
        }
        let look = pos + vec3(-ry.sin() * 12.0, 1.0, -ry.cos() * 12.0);
        // What is wholly behind the eye is not drawn.
        let ahead = (look - self.camera).normalize_or_zero();
        for (&(cx, cz), set) in &self.chunks {
            let to = vec3(cx as f32 * SIZE, 0.0, cz as f32 * SIZE) - self.camera;
            self.scene[set.root].visible = to.dot(ahead) > -1.5 * SIZE;
        }
        let camera = Camera::new(settings.fov as f32, 0.1, 1200.0).look(self.camera, look);
        let view =
            View::new(self.root, camera).clear(Clear::Black).fog(Fog::Dense { color: hex(colors.fog), density: 0.003 });
        // The React page's passes write to the screen with no tone mapping.
        let mut frame = Frame::of(view).tone(Tone::None, 1.0);
        frame.post.bloom = Some(Bloom {
            strength: settings.bloom_strength as f32,
            radius: 0.4,
            threshold: settings.bloom_threshold as f32,
        });
        frame.post.fringe = settings.chromatic_aberration as f32;
        frame.post.fxaa = true;
        frame.post.passes = vec![self.retro];
        frame
    }

    /// The tail lights' last twelve places (`Vehicle._trails`).
    fn trail(&mut self, car: &crate::engine::vehicle::Vehicle) {
        let pos = vec3(car.pos[0] as f32, car.pos[1] as f32, car.pos[2] as f32);
        let to = place(pos, turn(0.0, (car.ry + car.drift_angle) as f32, 0.0), Vec3::ONE);
        for (side, line) in [-0.6, 0.6].into_iter().zip(self.trails) {
            let head = to.transform_point3(vec3(side, 0.6, 2.13));
            let ends = &mut self.scene[line].positions;
            // A car put somewhere else leaves no line across the city.
            if ends[0].distance_squared(head) > 100.0 {
                ends.fill(head);
                continue;
            }
            for i in (1..TRAIL - 1).rev() {
                (ends[i * 2], ends[i * 2 + 1]) = (ends[i * 2 - 2], ends[i * 2 - 1]);
            }
            (ends[0], ends[1]) = (head, ends[0]);
        }
    }

    fn name_cars(&mut self, ghosts: &Ghosts) {
        let scene = &mut self.scene;
        self.plates.retain(|p| {
            let here = ghosts.0.iter().any(|g| g.id == p.id);
            if !here {
                scene.remove(p.node);
                scene.drop_instances(p.instances);
                scene.drop_material(p.material);
                scene.drop_texture(p.texture);
            }
            here
        });
        for g in &ghosts.0 {
            let i = match self.plates.iter().position(|p| p.id == g.id) {
                Some(i) => i,
                None => {
                    let texture = self.scene.texture(plate_texture(&g.name, g.color));
                    let mut material = Material::basic(Vec3::ONE).blend(Blend::Alpha).depth(false).map(texture);
                    material.tests_depth = false;
                    let material = self.scene.material(material);
                    let instances = self.scene.instances(Instances(vec![Instance::default()]));
                    let node = self.scene.add(self.root, Node::sprites(material, instances).order(10));
                    let (id, name) = (g.id.clone(), g.name.clone());
                    self.plates.push(Plate { id, name, node, instances, material, texture });
                    self.plates.len() - 1
                }
            };
            let plate = &mut self.plates[i];
            if plate.name != g.name {
                plate.name.clone_from(&g.name);
                self.scene[plate.texture] = plate_texture(&g.name, g.color);
            }
            let at = vec3(g.pos[0] as f32, g.pos[1] as f32 + 2.4, g.pos[2] as f32);
            self.scene[plate.instances].0[0] = Instance::new(place(at, Quat::IDENTITY, vec3(4.5, 1.125, 1.0)));
        }
    }

    fn blocks(&mut self, sim: &Sim, palette: usize) {
        let gone: Vec<(i32, i32)> =
            self.chunks.keys().copied().filter(|&(cx, cz)| sim.world.chunk(cx, cz).is_none()).collect();
        for key in gone {
            if let Some(set) = self.chunks.remove(&key) {
                set.remove(&mut self.scene);
            }
        }
        for chunk in &sim.world.chunks {
            if !self.chunks.contains_key(&(chunk.cx, chunk.cz)) {
                let mut batch = Batch::default();
                self.block(&mut batch, chunk, palette);
                let mut set = Set::new(&mut self.scene, self.root);
                set.fill(&mut self.scene, &self.materials, batch);
                let lines = lines(chunk, palette);
                if !lines.positions.is_empty() {
                    let geometry = self.scene.geometry(lines);
                    let node = self.scene.add(set.root, Node::mesh(geometry, self.wire));
                    set.wires = Some((node, geometry));
                }
                self.chunks.insert((chunk.cx, chunk.cz), set);
            }
        }
    }

    fn flat(&self, b: &mut Batch, paint: Paint, pos: Vec3, w: f32, d: f32, color: Vec3) {
        b.put(self.shapes.cube, paint, at(pos, vec3(w, 0.01, d), 0.0), color, 1.0);
    }

    fn block(&self, b: &mut Batch, chunk: &Chunk, palette: usize) {
        let s = self.shapes;
        let (cx, cz) = (chunk.cx, chunk.cz);
        let (wx, wz) = (cx as f32 * SIZE, cz as f32 * SIZE);
        let neons = &SCREENS.palettes[palette].neons;
        let line = |n: usize| hex(neons[n % neons.len()]);
        self.flat(b, Paint::Ground, vec3(wx, -0.015, wz), SIZE, SIZE, hex(0x2a2a44));
        let road = hex(0x2a2a2a);
        match chunk.block {
            Block::RoadNs | Block::RoadEw => {
                let ns = chunk.block == Block::RoadNs;
                // Across and along the road.
                let p = |across: f32, y: f32, along: f32| {
                    if ns { vec3(wx + across, y, wz + along) } else { vec3(wx + along, y, wz + across) }
                };
                let d = |across: f32, y: f32, along: f32| {
                    if ns { vec3(across, y, along) } else { vec3(along, y, across) }
                };
                b.put(s.cube, Paint::Road, at(p(0.0, 0.0, 0.0), d(ROAD, 0.01, SIZE), 0.0), road, 1.0);
                for i in 0..15 {
                    let along = -SIZE / 2.0 + i as f32 * 4.0;
                    b.put(s.cube, Paint::Neon, at(p(0.0, 0.02, along), d(0.15, 0.01, 2.0), 0.0), hex(0xffff00), 1.0);
                }
                for (side, n) in [(-1.0, 1), (1.0, 0)] {
                    b.put(
                        s.cube,
                        Paint::Neon,
                        at(p(side * (ROAD / 2.0 + 0.1), 0.04, 0.0), d(0.12, 0.08, SIZE), 0.0),
                        line(n),
                        1.0,
                    );
                }
                let posts = lamp_posts(wx.into(), wz.into(), ns);
                for (i, (x, z)) in posts.into_iter().enumerate() {
                    let (x, z) = (x as f32, z as f32);
                    let color = line(1 - i);
                    b.put(s.pole, Paint::Matte, at(vec3(x, 3.5, z), vec3(0.12, 7.0, 0.12), 0.0), hex(0x555555), 1.0);
                    b.put(s.ball, Paint::Neon, at(vec3(x, 7.1, z), Vec3::splat(0.5), 0.0), color, 1.0);
                    b.put(s.lampshade, Paint::Haze, at(vec3(x, 5.1, z), vec3(3.6, 4.0, 3.6), 0.0), color, 0.07);
                }
            }
            Block::Cross => {
                self.flat(b, Paint::Road, vec3(wx, 0.005, wz), SIZE, SIZE, road);
                let off = ROAD / 2.0 + 2.0;
                for i in -3..=3 {
                    let t = i as f32 * 1.5;
                    for side in [-off, off] {
                        self.flat(b, Paint::Neon, vec3(wx + t, 0.02, wz + side), 0.8, 3.0, Vec3::ONE);
                        self.flat(b, Paint::Neon, vec3(wx + side, 0.02, wz + t), 3.0, 0.8, Vec3::ONE);
                    }
                }
                let phase = crate::engine::world::hash_chunk(cx.into(), cz.into()) % 3;
                for (i, (x, z, ry)) in light_posts(wx.into(), wz.into()).into_iter().enumerate() {
                    let (x, z, ry) = (x as f32, z as f32, ry as f32);
                    b.put(s.pole, Paint::Matte, at(vec3(x, 2.5, z), vec3(0.14, 5.0, 0.14), 0.0), hex(0x444444), 1.0);
                    b.put(s.cube, Paint::Matte, at(vec3(x, 5.3, z), vec3(0.5, 1.5, 0.3), ry), hex(0x222222), 1.0);
                    let color = neon(palette, cx, cz, 2000.0 + i as f64);
                    b.put(s.cube, Paint::Neon, at(vec3(x, 6.1, z), vec3(0.58, 0.05, 0.4), ry), color, 1.0);
                    for (lamp, shade) in [0xff0000, 0xffaa00, 0x00ff00].into_iter().enumerate() {
                        let dim = if lamp as i32 == phase { 1.0 } else { 0.15 };
                        let y = 5.7 - lamp as f32 * 0.45;
                        b.put(s.ball, Paint::Neon, at(vec3(x, y, z), Vec3::splat(0.24), 0.0), hex(shade) * dim, 1.0);
                    }
                }
            }
            Block::HighwayNs
            | Block::HighwayEw
            | Block::RampUpNs
            | Block::RampDownNs
            | Block::RampUpEw
            | Block::RampDownEw => {
                self.highway(b, chunk, palette);
            }
            Block::Empty => {}
        }
        for building in &chunk.buildings {
            self.building(b, chunk, building, palette);
        }
        if let Some(block) = chunk.roadblock {
            let (x, z) = (block.x as f32, block.z as f32);
            let ry = if block.ns { 0.0 } else { FRAC_PI_2 };
            b.put(s.cube, Paint::Matte, at(vec3(x, 0.6, z), vec3(4.0, 1.2, 0.5), ry), hex(0xffaa00), 1.0);
            for i in 0..3 {
                let y = 0.3 + i as f32 * 0.4;
                b.put(s.cube, Paint::Neon, at(vec3(x, y, z), vec3(4.02, 0.3, 0.52), ry), Vec3::ZERO, 1.0);
            }
            b.put(s.ball, Paint::Neon, at(vec3(x, 1.4, z), Vec3::splat(0.3), 0.0), hex(0xff0000), 1.0);
            b.put(s.cube, Paint::Neon, at(vec3(x, 1.23, z), vec3(4.05, 0.06, 0.08), ry), hex(0xffdd00), 1.0);
        }
    }

    fn highway(&self, b: &mut Batch, chunk: &Chunk, palette: usize) {
        let s = self.shapes;
        let (wx, wz) = (chunk.cx as f32 * SIZE, chunk.cz as f32 * SIZE);
        let neons = &SCREENS.palettes[palette].neons;
        let (h, w) = (H as f32, W as f32);
        let ns = matches!(chunk.block, Block::HighwayNs | Block::RampUpNs | Block::RampDownNs);
        let rise: f32 = match chunk.block {
            Block::RampUpNs | Block::RampUpEw => 1.0,
            Block::RampDownNs | Block::RampDownEw => -1.0,
            _ => 0.0,
        };
        let slope = (h / SIZE).atan();
        let long = if rise == 0.0 { SIZE } else { SIZE.hypot(h) };
        let mid = if rise == 0.0 { h } else { h / 2.0 };
        // A piece of the deck, tilted as the ramp is: across, above the deck, long.
        let deck = |across: f32, up: f32, width: f32, thick: f32| {
            let tilt = if ns { Quat::from_rotation_x(-rise * slope) } else { Quat::from_rotation_z(rise * slope) };
            let pos = if ns { vec3(wx + across, mid + up, wz) } else { vec3(wx, mid + up, wz + across) };
            let size = if ns { vec3(width, thick, long) } else { vec3(long, thick, width) };
            place(pos, tilt, size)
        };
        b.put(s.cube, Paint::Matte, deck(0.0, -0.2, w + 0.5, 0.4), hex(0x333340), 1.0);
        b.put(s.cube, Paint::Road, deck(0.0, 0.01, w, 0.01), hex(0x2a2a2a), 1.0);
        for (side, n) in [(-1.0, 2), (1.0, 0)] {
            b.put(s.cube, Paint::Matte, deck(side * w / 2.0, 0.4, 0.4, 0.8), hex(0x555555), 1.0);
            b.put(s.cube, Paint::Neon, deck(side * w / 2.0, 0.84, 0.1, 0.06), hex(neons[n % neons.len()]), 1.0);
        }
        if rise == 0.0 {
            for (x, z) in highway_pillars(wx.into(), wz.into(), ns) {
                b.put(
                    s.pole,
                    Paint::Matte,
                    at(vec3(x as f32, h / 2.0, z as f32), vec3(0.9, h, 0.9), 0.0),
                    hex(0x555560),
                    1.0,
                );
            }
        } else {
            for i in 0..3 {
                let t = (i as f32 + 0.5) / 3.0;
                let tall = (if rise > 0.0 { t } else { 1.0 - t }) * h;
                if tall < 1.5 {
                    continue;
                }
                let along = -SIZE / 2.0 + t * SIZE;
                for side in [-1.0, 1.0] {
                    let across = side * (w / 2.0 - 1.0);
                    let pos = if ns {
                        vec3(wx + across, tall / 2.0, wz + along)
                    } else {
                        vec3(wx + along, tall / 2.0, wz + across)
                    };
                    b.put(s.pole, Paint::Matte, at(pos, vec3(0.8, tall, 0.8), 0.0), hex(0x555560), 1.0);
                }
            }
        }
        let size = if ns { (w + 4.0, SIZE) } else { (SIZE, w + 4.0) };
        self.flat(b, Paint::Road, vec3(wx, 0.003, wz), size.0, size.1, hex(0x2a2a2a));
    }

    fn building(&self, b: &mut Batch, chunk: &Chunk, building: &crate::engine::world::Building, palette: usize) {
        let s = self.shapes;
        let (cx, cz) = (chunk.cx, chunk.cz);
        let [x, y, z] = building.pos.map(|v| v as f32);
        let [w, h, d] = building.size.map(|v| v as f32);
        let paint = f64::from(building.paint);
        let color = hsl(
            0.55 + seeded(cx, cz, 50.0 + paint) * 0.35,
            0.15 + seeded(cx, cz, 55.0 + paint) * 0.25,
            0.14 + seeded(cx, cz, 60.0 + paint) * 0.16,
        );
        // The plan: a block, one with a corner notched out, or one with a step in its side.
        let plan = f64::from(building.plan);
        let r = seeded(cx, cz, plan);
        let mut part = |x0: f32, x1: f32, z0: f32, z1: f32| {
            let pos = vec3(x + (x0 + x1) / 2.0, y, z - (z0 + z1) / 2.0);
            let data = Vec4::new(x, z, w / 8.0, h / 8.0);
            b.put_data(s.cube, Paint::Wall, at(pos, vec3(x1 - x0, h, z1 - z0), 0.0), color.extend(1.0), data);
        };
        let (l, rt, near, far) = (-w / 2.0, w / 2.0, -d / 2.0, d / 2.0);
        if r < 0.4 {
            part(l, rt, near, far);
        } else if r < 0.7 {
            let nw = w * (0.3 + seeded(cx, cz, plan + 1.0) as f32 * 0.2);
            let nd = d * (0.3 + seeded(cx, cz, plan + 2.0) as f32 * 0.2);
            part(l, rt, near, far - nd);
            part(l, rt - nw, far - nd, far);
        } else {
            let iw = w * (0.2 + seeded(cx, cz, plan + 3.0) as f32 * 0.15);
            let id = d * (0.25 + seeded(cx, cz, plan + 4.0) as f32 * 0.2);
            part(l, rt, near, near + id);
            part(l, rt - iw, near + id, far);
        }
        let idx = f64::from(building.idx);
        let trim = neon(palette, cx, cz, 2100.0 + idx);
        for ey in [f64::from(h) / 2.0, -f64::from(h) / 2.0 + 0.5] {
            if seeded(cx, cz, 300.0 + idx + ey) >= 0.4 {
                b.put(s.cube, Paint::Neon, at(vec3(x, y + ey as f32, z), vec3(w + 0.1, 0.06, 0.06), 0.0), trim, 1.0);
            }
        }
        let toward = if building.face < 0 { 1.0 } else { -1.0 };
        let face = x + toward * (w / 2.0 + 0.01);
        let cols = ((w / 1.5) as i32).min(6);
        let rows = ((h / 2.0) as i32).min(12);
        for row in 0..rows {
            for col in 0..cols {
                let n = idx * 100.0 + f64::from(row * 10 + col);
                if seeded(cx, cz, 400.0 + n) < 0.35 {
                    continue;
                }
                let shade = if seeded(cx, cz, 500.0 + n) < 0.65 {
                    hsl(seeded(cx, cz, 600.0 + n) * 0.25, 0.6, 0.5)
                } else {
                    hex(0x121225)
                };
                let pos = vec3(face, y - h / 2.0 + 2.0 + row as f32 * 2.0, z - w / 2.0 + 1.5 + col as f32 * 1.5);
                b.put(s.cube, Paint::Neon, at(pos, vec3(0.01, 0.8, 0.6), 0.0), shade, 1.0);
            }
        }
        if seeded(cx, cz, 700.0 + idx) < 0.3 {
            let bw = 3.0 + seeded(cx, cz, 710.0 + idx) as f32 * 4.0;
            let bh = 2.0 + seeded(cx, cz, 720.0 + idx) as f32 * 3.0;
            let pos = vec3(face + toward * 0.02, y + seeded(cx, cz, 730.0 + idx) as f32 * h * 0.2, z);
            let cell = (seeded(cx, cz, 750.0 + idx) * 8.0).floor().min(7.0) as f32;
            let phase = seeded(cx, cz, 740.0 + idx) as f32 * std::f32::consts::TAU;
            let ry = toward * FRAC_PI_2;
            let color = neon(palette, cx, cz, 2200.0 + idx).extend(0.8);
            b.put_data(s.plane, Paint::Sign, at(pos, vec3(bw, bh, 1.0), ry), color, Vec4::new(0.0, cell, phase, 0.0));
            let frame = neon(palette, cx, cz, 2250.0 + idx);
            for side in [-0.5, 0.5] {
                let (up, along) = (pos + vec3(0.0, side * bh, 0.0), pos + vec3(0.0, 0.0, side * bw));
                b.put(s.cube, Paint::Neon, at(up, vec3(0.06, 0.08, bw + 0.12), 0.0), frame, 1.0);
                b.put(s.cube, Paint::Neon, at(along, vec3(0.06, bh + 0.12, 0.08), 0.0), frame, 1.0);
            }
        }
        if h > 18.0 && seeded(cx, cz, 750.0 + idx) < 0.2 {
            let bw = 4.0 + seeded(cx, cz, 760.0 + idx) as f32 * 4.0;
            let bh = 3.0 + seeded(cx, cz, 770.0 + idx) as f32 * 3.0;
            let roof = y + h / 2.0;
            b.put(s.pole, Paint::Matte, at(vec3(x, roof + 1.5, z), vec3(0.3, 3.0, 0.3), 0.0), hex(0x444444), 1.0);
            let screen = vec3(x, roof + 3.0 + bh / 2.0, z);
            b.put(
                s.cube,
                Paint::Neon,
                at(screen, vec3(bw + 0.4, bh + 0.4, 0.15), 0.0),
                neon(palette, cx, cz, 2300.0 + idx),
                1.0,
            );
            let kind = seeded(cx, cz, 780.0 + idx);
            let front = screen + vec3(0.0, 0.0, 0.08);
            let (size, color, data) = if kind < 0.4 {
                let phrase = (seeded(cx, cz, 790.0 + idx) * PHRASES.len() as f64).floor().min(9.0) as f32;
                let color = neon(palette, cx, cz, 795.0 + idx).extend(0.9);
                (vec3(bw, bh, 1.0), color, Vec4::new(1.0, phrase, 0.0, 0.0))
            } else if kind < 0.7 {
                (vec3(bw, bh, 1.0), Vec4::ONE, Vec4::new(2.0, 0.0, 0.0, 0.0))
            } else {
                (vec3(bw.min(bh), bw.min(bh), 1.0), Vec4::ONE, Vec4::new(3.0, x, z, 0.0))
            };
            b.put_data(s.plane, Paint::Sign, at(front, size, 0.0), color, data);
        }
    }

    /// The other drivers' car, and the frame of the player's.
    fn body(&self, b: &mut Batch, to: Mat4, paint: Vec3, glow: Vec4) {
        let s = self.shapes;
        let mut part = |p: Paint, pos: Vec3, size: Vec3, color: Vec3, opacity: f32| {
            b.put(s.cube, p, to * at(pos, size, 0.0), color, opacity);
        };
        part(Paint::Matte, vec3(0.0, 0.38, 0.0), vec3(1.7, 0.38, 4.2), hex(0x1a1a1a), 1.0);
        part(Paint::Matte, vec3(0.0, 0.71, 0.0), vec3(1.64, 0.32, 4.05), paint, 1.0);
        part(Paint::Haze, vec3(0.0, 1.07, -0.1), vec3(1.42, 0.45, 1.65), hex(0x224466), 0.55);
        part(Paint::Matte, vec3(0.0, 1.32, -0.1), vec3(1.34, 0.06, 1.5), paint, 1.0);
        for side in [-0.6, 0.6] {
            part(Paint::Neon, vec3(side, 0.6, 2.13), vec3(0.35, 0.12, 0.06), hex(0xff1122), 1.0);
        }
        for side in [-0.55, 0.55] {
            part(Paint::Neon, vec3(side, 0.94, -2.01), vec3(0.28, 0.12, 0.05), hex(0xffffee), 1.0);
        }
        part(Paint::Haze, vec3(0.0, 0.06, 0.0), vec3(2.2, 0.01, 5.0), glow.truncate(), glow.w);
    }

    fn wheels(&self, b: &mut Batch, to: Mat4, spin: f32) {
        for (x, z) in [(-0.82, -1.4), (0.82, -1.4), (-0.82, 1.4), (0.82, 1.4)] {
            let axle = Quat::from_rotation_x(spin) * Quat::from_rotation_z(FRAC_PI_2);
            b.put(
                self.shapes.pole,
                Paint::Matte,
                to * place(vec3(x, 0.28, z), axle, vec3(0.56, 0.18, 0.56)),
                hex(0x1a1a1a),
                1.0,
            );
            b.put(
                self.shapes.pole,
                Paint::Matte,
                to * place(vec3(x, 0.28, z), axle, vec3(0.3, 0.19, 0.3)),
                hex(0x888888),
                1.0,
            );
        }
    }

    fn car(&self, b: &mut Batch, car: &crate::engine::vehicle::Vehicle, settings: &Settings, time: f32) {
        let pos = vec3(car.pos[0] as f32, car.pos[1] as f32, car.pos[2] as f32);
        let to = place(pos, turn(0.0, (car.ry + car.drift_angle) as f32, 0.0), Vec3::ONE);
        let glow = u32::from_str_radix(settings.neon_underglow.trim_start_matches('#'), 16).unwrap_or(0x00ffff);
        let white = hex(0xf0f0f0) * (1.0 + settings.vehicle_emissive as f32);
        let shown = if car.drifting { 0.6 } else { 0.35 } + 0.15 * (time * 3.0).sin();
        self.body(b, to, white, hex(glow).extend(shown));
        self.wheels(b, to, self.wheel);
        let s = self.shapes;
        for side in [-1.0, 1.0] {
            b.put(
                s.cube,
                Paint::Neon,
                to * at(vec3(side * 0.86, 0.55, 0.0), vec3(0.03, 0.04, 3.8), 0.0),
                hex(0x00ffcc),
                1.0,
            );
            b.put(
                s.cube,
                Paint::Haze,
                to * at(vec3(side * 0.55, 0.15, -3.7), vec3(0.6, 0.01, 3.5), 0.0),
                hex(0xffffdd),
                0.08,
            );
        }
    }

    fn traffic(&self, b: &mut Batch, sim: &Sim, palette: usize) {
        let s = self.shapes;
        for car in &sim.world.traffic {
            let paint = hex([0xcc0000, 0x0044cc, 0x008800, 0xcccc00, 0xff6600][car.paint()]);
            let pos = vec3(car.x as f32, car.y as f32, car.z as f32);
            b.put(s.cube, Paint::Matte, at(pos, vec3(1.8, 0.7, 3.5), car.rot() as f32), paint, 1.0);
            let to = place(pos, turn(0.0, car.rot() as f32, 0.0), Vec3::ONE);
            for side in [-0.6, 0.6] {
                b.put(
                    s.cube,
                    Paint::Neon,
                    to * at(vec3(side, 0.0, 1.78), vec3(0.2, 0.12, 0.05), 0.0),
                    hex(0xffffcc),
                    1.0,
                );
                b.put(
                    s.cube,
                    Paint::Neon,
                    to * at(vec3(side, 0.0, -1.78), vec3(0.2, 0.1, 0.05), 0.0),
                    hex(0xff0022),
                    1.0,
                );
            }
            let trim = neon(palette, car.cx, car.cz, 2400.0);
            b.put(s.cube, Paint::Haze, to * at(vec3(0.0, -0.3, 0.0), vec3(2.0, 0.01, 4.0), 0.0), trim, 0.35);
        }
        for cone in sim.world.chunks.iter().flat_map(|c| &c.cones) {
            let [x, y, z] = cone.pos.map(|v| v as f32);
            b.put(s.cone, Paint::Neon, at(vec3(x, y, z), vec3(0.4, 0.6, 0.4), 0.0), hex(0xff6600), 1.0);
        }
    }

    fn pursuit(&self, b: &mut Batch, sim: &Sim) {
        let s = self.shapes;
        let flash = (sim.mission.light_t * 12.0).sin() > 0.0;
        for cop in &sim.mission.police {
            let pos = vec3(cop.x as f32, cop.y as f32, cop.z as f32);
            let to = place(pos, turn(0.0, cop.rot as f32, 0.0), Vec3::ONE);
            let mut part = |p: Paint, at_: Vec3, size: Vec3, color: u32| {
                b.put(s.cube, p, to * at(at_, size, 0.0), hex(color), 1.0);
            };
            part(Paint::Matte, vec3(0.0, 0.55, 0.0), vec3(1.8, 0.7, 3.8), if cop.hit { 0xff4444 } else { 0x0c0c14 });
            part(Paint::Matte, vec3(0.0, 1.0, -0.1), vec3(1.5, 0.5, 1.7), 0x05050a);
            for side in [-0.91, 0.91] {
                part(Paint::Matte, vec3(side, 0.55, 0.0), vec3(0.04, 0.4, 1.6), 0xe8e8f0);
            }
            let (side, color) = if flash { (-0.42, 0xff1133) } else { (0.42, 0x2244ff) };
            part(Paint::Neon, vec3(side, 1.35, 0.0), vec3(0.55, 0.22, 0.42), color);
            for side in [-0.55, 0.55] {
                part(Paint::Neon, vec3(side, 0.6, -1.92), vec3(0.28, 0.14, 0.05), 0xffffee);
            }
        }
        for bolt in sim.weapon.bolts.iter().filter(|b| b.alive) {
            let pos = vec3(bolt.x as f32, bolt.y as f32, bolt.z as f32);
            b.put(s.cube, Paint::Neon, at(pos, vec3(0.16, 0.16, 2.6), bolt.ry as f32), hex(0xff2a44), 1.0);
            b.put(s.cube, Paint::Beam, at(pos, vec3(0.5, 0.5, 3.4), bolt.ry as f32), hex(0xff5566), 0.4);
        }
        for blast in &sim.mission.blasts {
            let gone = 1.0 - (blast.life / 0.5) as f32;
            let pos = Vec3::from(blast.pos.map(|v| v as f32));
            for (radius, color) in [(1.4, 0xffaa33), (2.0, 0xff4422)] {
                let size = Vec3::splat(radius * 2.0 * (1.0 + gone * 2.5));
                b.put(s.ball, Paint::Beam, at(pos, size, 0.0), hex(color), (1.0 - gone).max(0.0) * 0.9);
            }
        }
    }

    fn beacon(&self, b: &mut Batch, sim: &Sim, x: f64, z: f64, color: u32, wide: f32, time: f32) {
        let s = self.shapes;
        let pos = vec3(x as f32, sim.world.ground_height(x, z) as f32, z as f32);
        let pulse = 0.5 + 0.5 * (time * 3.0).sin();
        let color = hex(color);
        b.put(s.pillar, Paint::Beam, at(pos + Vec3::Y * 25.0, vec3(wide, 50.0, wide), 0.0), color, 0.1 + 0.12 * pulse);
        b.put(s.pillar, Paint::Beam, at(pos + Vec3::Y * 25.0, vec3(0.3, 50.0, 0.3), 0.0), color, 0.55);
        let size = (wide * 2.6) * (1.0 + 0.25 * pulse);
        b.put(s.ring, Paint::Haze, at(pos + Vec3::Y * 0.15, vec3(size, 1.0, size), 0.0), color, 0.4 + 0.35 * pulse);
    }

    fn markers(&self, b: &mut Batch, sim: &Sim, time: f32) {
        let s = self.shapes;
        if let Some(t) = sim.mission.beacon {
            self.beacon(b, sim, t.x, t.z, sim.mission.target_color, 1.6, time);
        }
        let Some(story) = &sim.story else { return };
        let Some(current): Option<&Current> = story.current.as_ref() else { return };
        let Some(o) = story.data().and_then(|m| m.objectives.0.get(current.index)) else { return };
        let color = color_for(o.target.as_deref());
        for (i, beacon) in current.beacons.iter().enumerate() {
            if beacon.done {
                continue;
            }
            let (x, z) = (beacon.pos.x, beacon.pos.z);
            let y = sim.world.ground_height(x, z) as f32;
            match o.kind {
                Kind::AnomalyGates => {
                    let pos = vec3(x as f32, y + 4.4, z as f32);
                    b.put(s.torus, Paint::Beam, place(pos, turn(0.0, 0.0, time * 1.2), Vec3::ONE), hex(color), 0.85);
                    b.put(
                        s.torus,
                        Paint::Beam,
                        place(pos, turn(0.0, 0.0, time * 1.2), vec3(1.0, 1.0, 2.8)),
                        hex(color),
                        0.18,
                    );
                }
                Kind::RaceRival => {
                    if i >= current.race_idx {
                        let pos = vec3(x as f32, y + 0.2, z as f32);
                        b.put(s.ring, Paint::Beam, at(pos, vec3(6.0, 1.0, 6.0), 0.0), hex(color), 0.6);
                    }
                }
                _ => self.beacon(b, sim, x, z, color, 1.4, time),
            }
        }
        if let Some(ghost) = current.ghost {
            let pos = Vec3::from(ghost.map(|v| v as f32));
            b.put(s.cube, Paint::Beam, at(pos, vec3(1.8, 1.0, 3.6), 0.0), hex(color), 0.45);
        }
        for zone in &current.zones {
            let y = sim.world.ground_height(zone.pos.x, zone.pos.z) as f32;
            let pos = vec3(zone.pos.x as f32, y + 0.12, zone.pos.z as f32);
            let r = zone.radius as f32;
            b.put(s.disc, Paint::Haze, at(pos, vec3(r, 1.0, r), 0.0), hex(0xff2b45), 0.22);
        }
    }
}

/// The React page runs its passes on every device, and the picture's brightness comes of the last of them.
#[cfg(target_arch = "wasm32")]
fn passes(quality: gl::Quality) -> gl::Quality {
    gl::Quality { post: true, ..quality }
}

/// The city with the card that draws it.
#[cfg(target_arch = "wasm32")]
pub struct Painter {
    renderer: gl::Renderer,
    governor: gl::Governor,
    city: City,
    last: f64,
}

#[cfg(target_arch = "wasm32")]
impl Painter {
    pub fn new(assets: &str) -> Self {
        let governor = gl::Governor::for_device();
        let quality = passes(governor.quality());
        let city = City::new(quality.density, assets);
        Self { renderer: gl::Renderer::new(quality), governor, city, last: 0.0 }
    }

    /// Pixels drawn for one of CSS, at most.
    pub fn sharpness(&self) -> f64 {
        self.renderer.quality.scale
    }

    /// `clock` is milliseconds: what the signs and the rain move by. `live` is the live stream's picture and how much
    /// of it there is.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        on: &kit::browser::Canvas,
        sim: &Sim,
        palette: usize,
        settings: &Settings,
        ghosts: &Ghosts,
        clock: f64,
        live: (Option<gl::texture::Picture>, f32),
    ) {
        let dt = if self.last > 0.0 { ((clock - self.last) / 1000.0).clamp(0.0, 0.05) as f32 } else { 1.0 };
        self.last = clock;
        let time = (clock % 3_600_000.0 / 1000.0) as f32;
        if let Some(picture) = live.0 {
            self.city.scene[self.city.live].source = gl::texture::Source::Picture(picture);
        }
        self.city.scene.uniforms.set("uBlend", live.1);
        if self.governor.tick(clock) {
            self.renderer.quality = passes(self.governor.quality());
        }
        let mut frame = self.city.frame(sim, palette, settings, ghosts, time, dt);
        // A device that could not keep up loses the bloom first.
        if self.renderer.quality.scale < 0.75 {
            frame.post.bloom = None;
        }
        self.renderer.draw(on, &mut self.city.scene, &frame);
    }
}
