//! WebGL 2. What the graphics card has is made from the scene, and made again when the card forgets it.

mod gpu;
mod post;

use std::fmt::Write;

use glam::{Mat4, Vec3, Vec4, vec3};
use kit::browser::Canvas;
use wasm_bindgen::JsCast;
use web_sys::{WebGl2RenderingContext as Gl, WebGlBuffer, WebGlFramebuffer, WebGlTexture};

use crate::camera::Camera;
use crate::geometry::Geometry;
use crate::light::{Light, Shadow};
use crate::material::{Blend, Look, Material, Side};
use crate::pool::Id;
use crate::quality::Quality;
use crate::scene::{Instances, Node, Scene, Skin, What};
use crate::view::{Clear, Environment, Fog, Frame, Tone, View};
use gpu::Gpu;

/// Of the last picture.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub draws: u32,
    pub triangles: u32,
    /// Pictures still on their way.
    pub waiting: u32,
}

/// Draws a scene on the game's canvas. One for a game, kept as long as it runs.
pub struct Renderer {
    /// May be changed at any time; `samples` counts from the next canvas on when nothing is done to the picture after.
    pub quality: Quality,
    stats: Stats,
    canvas: Option<web_sys::HtmlCanvasElement>,
    card: Option<Card>,
    missing: bool,
}

/// All that is lost with the context.
struct Card {
    gpu: Gpu,
    block: WebGlBuffer,
    dfg: WebGlTexture,
    shadows: [Option<Map>; 2],
    bones: Vec<(Id<Skin>, WebGlTexture)>,
    /// What each environment is, its size, and its picture sharp and soft.
    around: Vec<(Environment, u32, WebGlTexture, WebGlTexture)>,
    post: post::Post,
    pictures: u32,
}

struct Map {
    size: u32,
    texture: WebGlTexture,
    frame: WebGlFramebuffer,
}

/// The `Frame` block of `head.glsl`, number for number.
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Block {
    view: Mat4,
    proj: Mat4,
    eye: Vec4,
    screen: Vec4,
    fog_color: Vec4,
    fog: Vec4,
    cut: Vec4,
    ambient: Vec4,
    sky: Vec4,
    ground: Vec4,
    sun_way: [Vec4; 4],
    sun_color: [Vec4; 4],
    lamp_at: [Vec4; 8],
    lamp_color: [Vec4; 8],
    spot_at: [Vec4; 4],
    spot_way: [Vec4; 4],
    spot_color: [Vec4; 4],
    spot_edge: [Vec4; 4],
    shadow: Mat4,
    spot_shadow: Mat4,
    shadow_how: Vec4,
    spot_shadow_how: Vec4,
}

/// One thing to draw.
#[derive(Clone, Copy)]
struct Item {
    node: Id<Node>,
    geometry: Id<Geometry>,
    material: Id<Material>,
    many: Option<Id<Instances>>,
    sprite: bool,
    skin: Option<Id<Skin>>,
    world: Mat4,
    order: i32,
    /// From the eye, along its way.
    depth: f32,
    casts: bool,
    takes: bool,
    program: usize,
    /// Its place in the order: what is solid by what it has in common and then from near to far, the rest from far to
    /// near.
    rank: (i32, u32, u32, u32),
}

/// A distance as a number that sorts alike.
fn rank(depth: f32) -> u32 {
    let bits = depth.to_bits();
    if bits >> 31 > 0 { !bits } else { bits | 1 << 31 }
}

/// One sort for all lists: each is 3 KB of code.
fn arrange(items: &mut [Item]) {
    items.sort_unstable_by_key(|item| item.rank);
}

/// Lights of a view, and which of them cast a shadow.
#[derive(Default)]
struct Lights {
    suns: usize,
    lamps: usize,
    spots: usize,
    sun_shadow: Option<(Mat4, Shadow)>,
    spot_shadow: Option<(Mat4, Shadow)>,
}

/// How the pixels of a pass are wanted.
#[derive(Clone, Copy, PartialEq)]
struct Pass {
    depth: bool,
    /// Straight to a screen: toned and in its colours.
    direct: bool,
    tone: Tone,
    suns: usize,
    lamps: usize,
    spots: usize,
    sun_shadow: bool,
    spot_shadow: bool,
    fog: bool,
    cut: bool,
    environment: u32,
}

const DFG: &[u8] = include_bytes!("dfg.bin");
/// Pixels on a side of what is mirrored, and how often it is halved for rougher surfaces.
const AROUND: u32 = 128;
const ROUGHER: u32 = 6;

fn context(canvas: &web_sys::HtmlCanvasElement, on: &Canvas, smooth: bool) -> Option<Gl> {
    gpu::keep_alive(canvas);
    Some(on.gl(&[("alpha", true), ("antialias", smooth), ("depth", true), ("stencil", false)])?.unchecked_into())
}

impl Renderer {
    pub fn new(quality: Quality) -> Self {
        Self { quality, stats: Stats::default(), canvas: None, card: None, missing: false }
    }

    /// Makes sure of a context for this canvas.
    fn ready(&mut self, on: &Canvas) -> bool {
        if self.canvas.as_ref() != Some(&on.element) {
            self.card = None;
            let smooth = self.quality.samples > 0;
            let Some(gl) = context(&on.element, on, smooth) else {
                self.missing = true;
                return false;
            };
            (self.canvas, self.missing) = (Some(on.element.clone()), false);
            self.card = Card::new(gl);
        }
        match &self.card {
            Some(card) if card.gpu.gl.is_context_lost() => {
                self.card = None;
                false
            }
            Some(_) => true,
            // It was lost. The same context comes back when the browser has a card for it again.
            None => {
                let gl: Option<Gl> = on.gl(&[]).map(JsCast::unchecked_into);
                self.card = gl.filter(|gl| !gl.is_context_lost()).and_then(Card::new);
                self.card.is_some()
            }
        }
    }

    /// False when nothing could be drawn: there is no WebGL 2 here ([`Renderer::missing`]), or the graphics card is
    /// away for a moment. Then the next picture draws everything anew by itself.
    pub fn draw(&mut self, on: &Canvas, scene: &mut Scene, frame: &Frame) -> bool {
        if !self.ready(on) {
            return false;
        }
        let quality = self.quality;
        let Some(card) = &mut self.card else { return false };
        card.gpu.receive(scene);
        card.pictures += 1;
        if card.pictures % 128 == 0 {
            card.gpu.sweep(scene);
        }
        self.stats = Stats::default();
        for view in &frame.views {
            scene.settle(view.root);
            if let Environment::Of(root) = view.environment {
                scene.settle(root);
            }
        }
        card.frame((on.element.width() as i32, on.element.height() as i32), scene, frame, quality, &mut self.stats);
        self.stats.waiting = card.gpu.waiting;
        true
    }

    /// Builds the shaders and sends the geometry and pictures of what is under `root`, hidden things too, so that the
    /// first picture of them does not wait. Gives how many pictures are still on their way: 0 when all is there.
    pub fn prepare(&mut self, on: &Canvas, scene: &mut Scene, frame: &Frame, root: Id<Node>) -> u32 {
        if !self.ready(on) {
            return 0;
        }
        let quality = self.quality;
        let Some(card) = &mut self.card else { return 0 };
        card.gpu.receive(scene);
        let Some(view) = frame.views.first() else { return 0 };
        let direct = !card.is_worked_on(frame, quality);
        let mut block = Block::zero();
        let lights = card.lights(scene, view, quality, &mut block);
        let pass = Pass::of(view, frame.tone, direct, &lights);
        for id in scene.all(root) {
            if let Some(mut item) = Item::of(id, &scene[id], scene.square) {
                card.program(scene, &mut item, &pass);
                if item.casts && (lights.sun_shadow.is_some() || lights.spot_shadow.is_some()) {
                    card.program(scene, &mut item, &pass.of_depth());
                }
                card.gpu.mesh(scene, item.geometry);
                for map in maps(&scene[item.material]).into_iter().flatten() {
                    card.gpu.image(scene, map);
                }
            }
        }
        card.gpu.waiting
    }

    /// The browser has no WebGL 2: the game shows its words for that.
    pub fn missing(&self) -> bool {
        self.missing
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// What `Environment::Of` shows has changed.
    pub fn surroundings_changed(&mut self) {
        if let Some(card) = &mut self.card {
            card.forget_around();
        }
    }
}

fn maps(of: &Material) -> [Option<Id<crate::Texture>>; 6] {
    [of.map, of.emissive_map, of.normal_map, of.bump_map, of.rough_map, of.shade_map]
}

impl Block {
    fn zero() -> Self {
        bytemuck::Zeroable::zeroed()
    }

    fn look(&mut self, view: Mat4, proj: Mat4, eye: Vec3, flat: bool) {
        (self.view, self.proj) = (view, proj);
        self.eye = eye.extend(f32::from(u8::from(flat)));
    }
}

impl Item {
    fn of(id: Id<Node>, node: &Node, square: Id<Geometry>) -> Option<Self> {
        let (geometry, material, many, sprite) = match node.what {
            What::Mesh(g, m) => (g, m, None, false),
            What::Many(g, m, i) => (g, m, Some(i), false),
            What::Sprites(m, i) => (square, m, Some(i), true),
            _ => return None,
        };
        Some(Self {
            node: id,
            geometry,
            material,
            many,
            sprite,
            skin: node.skin,
            world: node.world,
            order: node.order,
            depth: 0.0,
            casts: node.casts,
            takes: node.receives,
            program: 0,
            rank: (0, 0, 0, 0),
        })
    }
}

impl Pass {
    fn of(view: &View, tone: Tone, direct: bool, lights: &Lights) -> Self {
        Self {
            depth: false,
            direct,
            tone: if direct { tone } else { Tone::None },
            suns: lights.suns,
            lamps: lights.lamps,
            spots: lights.spots,
            sun_shadow: lights.sun_shadow.is_some(),
            spot_shadow: lights.spot_shadow.is_some(),
            fog: view.fog != Fog::None,
            cut: view.cut.is_some(),
            environment: if view.environment == Environment::None { 0 } else { ROUGHER },
        }
    }

    fn of_depth(&self) -> Self {
        Self {
            depth: true,
            direct: false,
            tone: Tone::None,
            suns: 0,
            lamps: 0,
            spots: 0,
            sun_shadow: false,
            spot_shadow: false,
            fog: false,
            cut: false,
            environment: 0,
        }
    }
}

/// The six planes of what a camera sees, facing in.
fn planes(m: Mat4) -> [Vec4; 6] {
    let [x, y, z, w] = [m.row(0), m.row(1), m.row(2), m.row(3)];
    [w + x, w - x, w + y, w - y, w + z, w - z].map(|p| p / p.truncate().length().max(1e-9))
}

fn sees(planes: &[Vec4; 6], world: &Mat4, (middle, r): (Vec3, f32)) -> bool {
    let size =
        world.x_axis.truncate().length().max(world.y_axis.truncate().length()).max(world.z_axis.truncate().length());
    let at = world.transform_point3(middle).extend(1.0);
    planes.iter().all(|plane| plane.dot(at) >= -r * size)
}

fn encoded(c: Vec3) -> Vec3 {
    let one = |c: f32| if c <= 0.003_130_8 { c * 12.92 } else { c.powf(0.41666) * 1.055 - 0.055 };
    vec3(one(c.x), one(c.y), one(c.z))
}

impl Card {
    fn new(gl: Gl) -> Option<Self> {
        let gpu = Gpu::new(gl);
        let gl = &gpu.gl;
        let block = gl.create_buffer()?;
        gl.bind_buffer(Gl::UNIFORM_BUFFER, Some(&block));
        gl.buffer_data_with_i32(Gl::UNIFORM_BUFFER, size_of::<Block>() as i32, Gl::DYNAMIC_DRAW);
        gl.bind_buffer_base(Gl::UNIFORM_BUFFER, 0, Some(&block));
        let dfg = gpu::texture(gl, Gl::TEXTURE_2D, Gl::LINEAR, Gl::CLAMP_TO_EDGE);
        let halves = js_sys::Uint16Array::new(&js_sys::Uint8Array::from(DFG).buffer());
        let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
            Gl::TEXTURE_2D,
            0,
            Gl::RG16F as i32,
            16,
            16,
            0,
            Gl::RG,
            Gl::HALF_FLOAT,
            Some(&halves),
        );
        gl.enable(Gl::DEPTH_TEST);
        gl.depth_func(Gl::LEQUAL);
        let post = post::Post::new(&gpu)?;
        Some(Self { gpu, block, dfg, shadows: [None, None], bones: Vec::new(), around: Vec::new(), post, pictures: 0 })
    }

    fn forget_around(&mut self) {
        for (.., sharp, soft) in self.around.drain(..) {
            self.gpu.gl.delete_texture(Some(&sharp));
            self.gpu.gl.delete_texture(Some(&soft));
        }
    }

    /// Something is done to the picture after it is drawn, so it is drawn in light and not on the canvas.
    fn is_worked_on(&self, frame: &Frame, quality: Quality) -> bool {
        let post = &frame.post;
        let any = post.bloom.is_some()
            || post.corners.is_some()
            || post.vignette > 0.0
            || post.fringe > 0.0
            || post.grain > 0.0
            || post.fxaa
            || !post.passes.is_empty();
        any && quality.post && self.gpu.floats
    }

    fn frame(&mut self, size: (i32, i32), scene: &Scene, frame: &Frame, quality: Quality, stats: &mut Stats) {
        self.bones.retain(|(skin, texture)| {
            let alive = scene.get_skin(*skin).is_some();
            if !alive {
                self.gpu.gl.delete_texture(Some(texture));
            }
            alive
        });
        self.pose(scene, frame);
        for view in &frame.views {
            self.surround(scene, view.environment, stats);
        }
        let worked = self.is_worked_on(frame, quality);
        for view in frame.views.iter().filter(|view| view.into.is_some()) {
            let target = view.into.and_then(|id| self.gpu.image(scene, id)).and_then(|image| image.frame.clone());
            if let Some((into, _, w, h)) = target {
                self.view(scene, view, Some(&into), (w, h), false, Tone::None, 1.0, quality, stats);
            }
        }
        let canvas = if worked { self.post.begin(&self.gpu, size, quality.samples, frame) } else { None };
        let direct = canvas.is_none();
        for view in frame.views.iter().filter(|view| view.into.is_none()) {
            self.view(scene, view, canvas.as_ref(), size, direct, frame.tone, frame.exposure, quality, stats);
        }
        if canvas.is_some() {
            let mut block = Block::zero();
            block.screen = glam::vec4(size.0 as f32, size.1 as f32, frame.exposure, 1.0);
            if let Some(view) = frame.views.iter().rev().find(|view| view.into.is_none()) {
                let aspect = size.0 as f32 / size.1 as f32;
                block.look(view.camera.view(), view.camera.projection(aspect), view.camera.at, false);
            }
            self.send(&block);
            self.post.finish(&mut self.gpu, scene, frame, size);
        }
    }

    fn send(&self, block: &Block) {
        let gl = &self.gpu.gl;
        gl.bind_buffer(Gl::UNIFORM_BUFFER, Some(&self.block));
        gl.buffer_data_with_u8_array(Gl::UNIFORM_BUFFER, bytemuck::bytes_of(block), Gl::DYNAMIC_DRAW);
    }

    /// Where each bone is, for every skin that is in the picture.
    fn pose(&mut self, scene: &Scene, frame: &Frame) {
        let mut done: Vec<Id<Skin>> = Vec::new();
        let roots = frame.views.iter().map(|view| view.root);
        let mut found = Vec::new();
        for root in roots {
            scene.walk(root, &mut |_, node| found.extend(node.skin));
        }
        for id in found {
            let Some(skin) = scene.get_skin(id).filter(|skin| !skin.joints.is_empty()) else { continue };
            if done.contains(&id) {
                continue;
            }
            done.push(id);
            let bone =
                |(joint, inverse): (&Id<Node>, &Mat4)| scene.get(*joint).map_or(Mat4::IDENTITY, |n| n.world) * *inverse;
            let all: Vec<Mat4> = skin.joints.iter().zip(&skin.inverse).map(bone).collect();
            let gl = &self.gpu.gl;
            let numbers = js_sys::Float32Array::from(bytemuck::cast_slice::<Mat4, f32>(&all));
            let (width, rgba, float) = (all.len() as i32 * 4, Gl::RGBA, Gl::FLOAT);
            match self.bones.iter().find(|(had, _)| *had == id) {
                Some((_, texture)) => {
                    gl.bind_texture(Gl::TEXTURE_2D, Some(texture));
                    let _ = gl.tex_sub_image_2d_with_i32_and_i32_and_u32_and_type_and_opt_array_buffer_view(
                        Gl::TEXTURE_2D,
                        0,
                        0,
                        0,
                        width,
                        1,
                        rgba,
                        float,
                        Some(&numbers),
                    );
                }
                None => {
                    let new = gpu::texture(gl, Gl::TEXTURE_2D, Gl::NEAREST, Gl::CLAMP_TO_EDGE);
                    let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
                        Gl::TEXTURE_2D,
                        0,
                        Gl::RGBA32F as i32,
                        width,
                        1,
                        0,
                        rgba,
                        float,
                        Some(&numbers),
                    );
                    self.bones.push((id, new));
                }
            }
        }
    }

    fn lights(&self, scene: &Scene, view: &View, quality: Quality, block: &mut Block) -> Lights {
        let mut found = Lights::default();
        scene.walk(view.root, &mut |_, node| {
            let What::Light(light) = node.what else { return };
            if node.layers & view.layers == 0 {
                return;
            }
            let at = node.world.w_axis.truncate();
            let shaded = |shadow: Option<Shadow>| shadow.filter(|_| quality.shadows);
            match light {
                Light::Ambient(color) => block.ambient += color.extend(0.0),
                Light::Sky { sky, ground } => {
                    block.sky += sky.extend(0.0);
                    block.ground += ground.extend(0.0);
                }
                Light::Sun { color, target, shadow } if found.suns < 4 => {
                    let i = found.suns;
                    found.suns += 1;
                    let cast = shaded(shadow).filter(|_| found.sun_shadow.is_none());
                    block.sun_way[i] = (at - target).normalize_or(Vec3::Y).extend(0.0);
                    block.sun_color[i] = color.extend(f32::from(u8::from(cast.is_some())));
                    if let Some(shadow) = cast {
                        let eye = Camera::new(1.0, 0.0, 1.0).look(at, target).view();
                        let Shadow { left, right, bottom, top, near, far, .. } = shadow;
                        found.sun_shadow =
                            Some((Mat4::orthographic_rh_gl(left, right, bottom, top, near, far) * eye, shadow));
                    }
                }
                Light::Lamp { color, distance, decay } if found.lamps < 8 => {
                    block.lamp_at[found.lamps] = at.extend(distance);
                    block.lamp_color[found.lamps] = color.extend(decay);
                    found.lamps += 1;
                }
                Light::Spot { color, target, distance, decay, angle, penumbra, shadow } if found.spots < 4 => {
                    let i = found.spots;
                    found.spots += 1;
                    let cast = shaded(shadow).filter(|_| found.spot_shadow.is_none());
                    block.spot_at[i] = at.extend(distance);
                    block.spot_way[i] = (at - target).normalize_or(Vec3::Y).extend(angle.cos());
                    block.spot_color[i] = color.extend(decay);
                    let casts = f32::from(u8::from(cast.is_some()));
                    block.spot_edge[i] = glam::vec4((angle * (1.0 - penumbra)).cos(), casts, 0.0, 0.0);
                    if let Some(shadow) = cast {
                        let eye = Camera::new(1.0, 0.0, 1.0).look(at, target).view();
                        let far = if distance > 0.0 { distance } else { shadow.far };
                        found.spot_shadow =
                            Some((Mat4::perspective_rh_gl(angle * 2.0, 1.0, shadow.near, far) * eye, shadow));
                    }
                }
                _ => {}
            }
        });
        // From -1..1 to a picture's 0..1.
        let half = Mat4::from_translation(Vec3::splat(0.5)) * Mat4::from_scale(Vec3::splat(0.5));
        for (shadow, at, how) in [
            (&mut found.sun_shadow, &mut block.shadow, &mut block.shadow_how),
            (&mut found.spot_shadow, &mut block.spot_shadow, &mut block.spot_shadow_how),
        ] {
            if let Some((m, shadow)) = shadow {
                shadow.size = shadow.size.min(quality.shadow_size);
                *at = half * *m;
                *how = glam::vec4(shadow.bias, shadow.normal_bias, shadow.radius, 1.0 / shadow.size as f32);
            }
        }
        found
    }

    fn view(
        &mut self,
        scene: &Scene,
        view: &View,
        into: Option<&WebGlFramebuffer>,
        size: (i32, i32),
        direct: bool,
        tone: Tone,
        exposure: f32,
        quality: Quality,
        stats: &mut Stats,
    ) {
        let part = view.part.unwrap_or(glam::vec4(0.0, 0.0, 1.0, 1.0))
            * glam::vec4(size.0 as f32, size.1 as f32, size.0 as f32, size.1 as f32);
        let [x, y, w, h] = part.to_array().map(|v| v.round() as i32);
        if w <= 0 || h <= 0 {
            return;
        }
        let mut block = Block::zero();
        let lights = self.lights(scene, view, quality, &mut block);
        let (seen, projection) = (view.camera.view(), view.camera.projection(w as f32 / h as f32));

        let (mut solid, mut clear) = (Vec::new(), Vec::new());
        scene.walk(view.root, &mut |id, node| {
            if node.layers & view.layers == 0 {
                return;
            }
            let Some(item) = Item::of(id, node, scene.square) else { return };
            let Some(material) = scene.get_material(item.material) else { return };
            let mut there = |value: &crate::material::Value| match value {
                crate::material::Value::Tex(id) => self.gpu.image(scene, *id).is_some(),
                _ => true,
            };
            // All are asked for, so that they come together.
            if material.waits && material.uniforms.0.iter().filter(|(_, value)| !there(value)).count() > 0 {
                return;
            }
            if material.blend == Blend::None { solid.push(item) } else { clear.push(item) }
        });

        for (which, shadow) in [lights.sun_shadow, lights.spot_shadow].into_iter().enumerate() {
            let Some((at, shadow)) = shadow else { continue };
            self.shadow(
                scene,
                which,
                at,
                shadow,
                solid.iter().chain(&clear),
                &Pass::of(view, tone, direct, &lights),
                stats,
            );
        }

        block.look(seen, projection, view.camera.at, view.camera.flat.is_some());
        block.screen = glam::vec4(w as f32, h as f32, exposure, view.environment_strength);
        block.cut = view.cut.unwrap_or(Vec4::ZERO);
        let shown = |color: Vec3| if direct { encoded(color) } else { color };
        match view.fog {
            Fog::None => {}
            Fog::Linear { color, near, far } => {
                (block.fog_color, block.fog) = (shown(color).extend(0.0), glam::vec4(0.0, near, far, 1.0));
            }
            Fog::Dense { color, density } => {
                (block.fog_color, block.fog) = (shown(color).extend(0.0), glam::vec4(density, 0.0, 0.0, 2.0));
            }
        }
        self.send(&block);

        let gl = &self.gpu.gl;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, into);
        gl.viewport(x, y, w, h);
        gl.color_mask(true, true, true, true);
        gl.depth_mask(true);
        let color = match view.clear {
            Clear::None | Clear::Depth => None,
            Clear::Black => Some(Vec4::W),
            Clear::Color(color) => Some(shown(color).extend(1.0)),
            Clear::Transparent => Some(Vec4::ZERO),
        };
        if view.part.is_some() {
            gl.enable(Gl::SCISSOR_TEST);
            gl.scissor(x, y, w, h);
        }
        if let Some(c) = color {
            gl.clear_color(c.x, c.y, c.z, c.w);
        }
        match view.clear {
            Clear::None => {}
            Clear::Depth => gl.clear(Gl::DEPTH_BUFFER_BIT),
            _ => gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT),
        }

        let pass = Pass::of(view, tone, direct, &lights);
        let planes = planes(projection * seen);
        let forward = view.camera.forward();
        for list in [&mut solid, &mut clear] {
            list.retain_mut(|item| {
                item.depth = (item.world.w_axis.truncate() - view.camera.at).dot(forward);
                self.is_seen(scene, item, &planes) && self.program(scene, item, &pass)
            });
        }
        for (i, item) in clear.iter_mut().enumerate() {
            item.rank = (item.order, !rank(item.depth), i as u32, 0);
        }
        arrange(&mut solid);
        arrange(&mut clear);
        let around = self.around.iter().find(|had| had.0 == view.environment).map(|had| (had.2.clone(), had.3.clone()));
        self.items(scene, solid.iter().chain(&clear), &pass, around.as_ref(), stats);
        self.gpu.gl.disable(Gl::SCISSOR_TEST);
    }

    fn is_seen(&mut self, scene: &Scene, item: &Item, planes: &[Vec4; 6]) -> bool {
        if item.many.is_some() || item.skin.is_some() || !scene[item.node].culled {
            return true;
        }
        self.gpu.mesh(scene, item.geometry).is_some_and(|mesh| sees(planes, &item.world, mesh.ball))
    }

    fn shadow<'a>(
        &mut self,
        scene: &Scene,
        which: usize,
        at: Mat4,
        shadow: Shadow,
        items: impl Iterator<Item = &'a Item>,
        pass: &Pass,
        stats: &mut Stats,
    ) {
        if self.shadows[which].as_ref().is_none_or(|map| map.size != shadow.size) {
            let gl = &self.gpu.gl;
            if let Some(had) = self.shadows[which].take() {
                gl.delete_texture(Some(&had.texture));
                gl.delete_framebuffer(Some(&had.frame));
            }
            let texture = gpu::texture(gl, Gl::TEXTURE_2D, Gl::LINEAR, Gl::CLAMP_TO_EDGE);
            let side = shadow.size as i32;
            gl.tex_storage_2d(Gl::TEXTURE_2D, 1, Gl::DEPTH_COMPONENT32F, side, side);
            gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_COMPARE_MODE, Gl::COMPARE_REF_TO_TEXTURE as i32);
            gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_COMPARE_FUNC, Gl::LEQUAL as i32);
            let Some(frame) = gl.create_framebuffer() else { return };
            gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&frame));
            gl.framebuffer_texture_2d(Gl::FRAMEBUFFER, Gl::DEPTH_ATTACHMENT, Gl::TEXTURE_2D, Some(&texture), 0);
            gl.draw_buffers(&js_sys::Array::of1(&Gl::NONE.into()));
            self.shadows[which] = Some(Map { size: shadow.size, texture, frame });
        }
        let mut block = Block::zero();
        // The corners are placed in one step, so that the shader needs no other program for it.
        block.look(Mat4::IDENTITY, at, Vec3::ZERO, true);
        self.send(&block);
        let planes = planes(at);
        let pass = pass.of_depth();
        let mut casting: Vec<Item> = items.filter(|item| item.casts).copied().collect();
        casting.retain_mut(|item| self.is_seen(scene, item, &planes) && self.program(scene, item, &pass));
        arrange(&mut casting);
        let gl = &self.gpu.gl;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, self.shadows[which].as_ref().map(|map| &map.frame));
        gl.viewport(0, 0, shadow.size as i32, shadow.size as i32);
        gl.depth_mask(true);
        gl.clear(Gl::DEPTH_BUFFER_BIT);
        self.items(scene, casting.iter(), &pass, None, stats);
    }

    /// Finds or makes the program an item needs in a pass. False when there is none.
    fn program(&mut self, scene: &Scene, item: &mut Item, pass: &Pass) -> bool {
        let Some(of) = scene.get_material(item.material) else { return false };
        let Some(geometry) = scene.get_geometry(item.geometry) else { return false };
        let skinned = item.skin.is_some_and(|skin| self.bones.iter().any(|(had, _)| *had == skin))
            && geometry.joints.len() == geometry.positions.len()
            && geometry.weights.len() == geometry.positions.len();
        if item.skin.is_some() && !skinned {
            item.skin = None;
        }
        let lit = of.look == Look::Standard && !pass.depth;
        let flags = [
            ("LIT", lit),
            ("MANY", item.many.is_some() && !item.sprite),
            ("SPRITE", item.sprite),
            ("SKIN", skinned),
            ("COLORS", of.vertex_colors && geometry.colors.len() == geometry.positions.len()),
            ("FLAT", of.flat),
            ("BOTH", of.side == Side::Both),
            ("SOLID", of.blend == Blend::None),
            ("CUTOFF", of.cutoff > 0.0),
            ("TONED", of.toned),
            ("MAP", of.map.is_some()),
            ("GLOW_MAP", of.emissive_map.is_some()),
            ("NORMAL_MAP", lit && of.normal_map.is_some()),
            ("BUMP_MAP", lit && of.bump_map.is_some()),
            ("ROUGH_MAP", lit && of.rough_map.is_some()),
            ("SHADE_MAP", lit && of.shade_map.is_some()),
            ("SHEEN", lit && of.sheen != Vec3::ZERO),
            ("SUN_SHADOW", lit && pass.sun_shadow),
            ("SPOT_SHADOW", lit && pass.spot_shadow),
            ("FOG", of.fogged && pass.fog),
            ("CUT", pass.cut),
            ("DIRECT", pass.direct),
            ("DEPTH", pass.depth),
        ];
        let bits = flags.iter().enumerate().fold(0, |bits, (i, flag)| bits | u32::from(flag.1) << i);
        let (suns, lamps, spots) = if lit { (pass.suns, pass.lamps, pass.spots) } else { (0, 0, 0) };
        let environment = if lit { pass.environment } else { 0 };
        let counts = (suns | lamps << 4 | spots << 8 | (pass.tone as usize) << 12) as u32 | environment << 16;
        let own = of.shader.and_then(|id| Some((id, scene.get_shader(id)?)));
        let mut key = vec![bits, counts];
        if let Some((id, _)) = own {
            key.extend([id.at + 1, scene.shaders.version(id)]);
            // Its own numbers lie where the geometry has them.
            for extra in &geometry.extra {
                key.push(extra.name.bytes().fold(5381, |sum: u32, b| sum.wrapping_mul(33) ^ u32::from(b)));
            }
        }
        let made = self.gpu.program(&key, || {
            let mut defines = String::new();
            for (name, on) in flags {
                if on {
                    let _ = writeln!(defines, "#define {name}");
                }
            }
            let _ = writeln!(defines, "#define SUNS {suns}\n#define LAMPS {lamps}\n#define SPOTS {spots}");
            let _ = writeln!(defines, "#define TONE {}", pass.tone as usize);
            if environment > 0 {
                let _ = writeln!(defines, "#define ENVIRONMENT {environment}.0");
            }
            let (vertex, fragment) = gpu::assemble(&defines, own.map(|own| own.1), pass.depth);
            (vertex, fragment, geometry.extra.iter().map(|extra| extra.name).collect())
        });
        item.program = made.unwrap_or(0);
        let kind = (item.program as u32) << 16 | item.material.at & 0xffff;
        item.rank = (item.order, kind, item.geometry.at, rank(item.depth));
        made.is_some()
    }

    fn items<'a>(
        &mut self,
        scene: &Scene,
        items: impl Iterator<Item = &'a Item>,
        pass: &Pass,
        around: Option<&(WebGlTexture, WebGlTexture)>,
        stats: &mut Stats,
    ) {
        let (mut program, mut dressed) = (usize::MAX, None);
        // As WebGL begins, so that each is said once.
        let (mut cull, mut front) = (None, None);
        for item in items {
            let Some(of) = scene.get_material(item.material) else { continue };
            // First what may bind buffers of its own.
            let Some(mesh) = self.gpu.mesh(scene, item.geometry) else { continue };
            let (mode, count, indexed) = (mesh.mode, mesh.count, mesh.indexed);
            let (vao, many) = match item.many {
                None => (mesh.vao.clone(), None),
                Some(id) => {
                    let Some(pair) = self.gpu.pair(scene, item.geometry, id) else { continue };
                    (pair.0, Some(pair.1))
                }
            };
            if many == Some(0) || count == 0 {
                continue;
            }
            if program != item.program {
                program = item.program;
                dressed = None;
                self.begin(program, pass, around);
            }
            let special = scene[item.node].uniforms;
            if dressed != Some((item.material, special)) {
                self.dress(scene, program, of, special, pass);
                dressed = Some((item.material, special));
            }
            let gl = &self.gpu.gl;
            // A shadow is cast by the far side, so that the near one does not shade itself.
            let hidden = match (of.side, pass.depth) {
                (Side::Both, _) => None,
                (Side::Front, false) | (Side::Back, true) => Some(Gl::BACK),
                _ => Some(Gl::FRONT),
            };
            if cull != Some(hidden) {
                match hidden {
                    None => gl.disable(Gl::CULL_FACE),
                    Some(side) => {
                        gl.enable(Gl::CULL_FACE);
                        gl.cull_face(side);
                    }
                }
                cull = Some(hidden);
            }
            let turned = item.skin.is_none() && item.world.determinant() < 0.0;
            if front != Some(turned) {
                gl.front_face(if turned { Gl::CW } else { Gl::CCW });
                front = Some(turned);
            }
            let known = self.gpu.known(program);
            self.gpu.matrix(known.at(gpu::MODEL), &item.world);
            gl.uniform1f(known.at(gpu::TAKES), f32::from(u8::from(item.takes)));
            if let (Some(unit), Some(skin)) = (known.has(gpu::BONES), item.skin) {
                gl.active_texture(Gl::TEXTURE0 + unit as u32);
                gl.bind_texture(
                    Gl::TEXTURE_2D,
                    self.bones.iter().find(|(had, _)| *had == skin).map(|(_, texture)| texture),
                );
            }
            gl.bind_vertex_array(Some(&vao));
            match (indexed, many) {
                (true, None) => gl.draw_elements_with_i32(mode, count, Gl::UNSIGNED_INT, 0),
                (true, Some(n)) => {
                    gl.draw_elements_instanced_with_i32(mode, count, Gl::UNSIGNED_INT, 0, n);
                }
                (false, None) => gl.draw_arrays(mode, 0, count),
                (false, Some(n)) => gl.draw_arrays_instanced(mode, 0, count, n),
            }
            stats.draws += 1;
            stats.triangles += count as u32 / 3 * many.unwrap_or(1) as u32;
        }
        let gl = &self.gpu.gl;
        gl.bind_vertex_array(None);
        gl.front_face(Gl::CCW);
        gl.disable(Gl::CULL_FACE);
        gl.disable(Gl::BLEND);
        gl.disable(Gl::POLYGON_OFFSET_FILL);
        gl.enable(Gl::DEPTH_TEST);
        gl.depth_mask(true);
    }

    /// What all items of a program have in common.
    fn begin(&self, program: usize, pass: &Pass, around: Option<&(WebGlTexture, WebGlTexture)>) {
        let known = self.gpu.use_program(program);
        let gl = &self.gpu.gl;
        let put = |sampler: usize, target: u32, texture: Option<&WebGlTexture>| {
            if let Some(unit) = known.has(sampler) {
                gl.active_texture(Gl::TEXTURE0 + unit as u32);
                gl.bind_texture(target, texture);
            }
        };
        if pass.depth {
            return;
        }
        put(gpu::DFG, Gl::TEXTURE_2D, Some(&self.dfg));
        for (which, sampler) in [gpu::SHADOW, gpu::SPOT_SHADOW].into_iter().enumerate() {
            put(sampler, Gl::TEXTURE_2D, self.shadows[which].as_ref().map(|map| &map.texture));
        }
        put(gpu::ENVIRONMENT, Gl::TEXTURE_CUBE_MAP, Some(around.map_or(&self.gpu.white[1], |a| &a.0)));
        put(gpu::ENVIRONMENT_SOFT, Gl::TEXTURE_CUBE_MAP, Some(around.map_or(&self.gpu.white[1], |a| &a.1)));
    }

    /// What a material says, and the node's own values before it.
    fn dress(
        &mut self,
        scene: &Scene,
        program: usize,
        of: &Material,
        special: Option<Id<crate::Uniforms>>,
        pass: &Pass,
    ) {
        let gl = self.gpu.gl.clone();
        let known = self.gpu.known(program);
        gl.uniform4f(known.at(gpu::COLOR), of.color.x, of.color.y, of.color.z, of.opacity);
        gl.uniform4f(known.at(gpu::UV_AT), of.uv.x, of.uv.y, of.uv.z, of.uv.w);
        gl.uniform1f(known.at(gpu::CUTOFF), of.cutoff);
        gl.uniform3f(known.at(gpu::GLOW), of.emissive.x, of.emissive.y, of.emissive.z);
        gl.uniform2f(known.at(gpu::ROUGH_METAL), of.roughness, of.metalness);
        let velvet = of.sheen_roughness.max(0.07);
        gl.uniform4f(known.at(gpu::SHEEN), of.sheen.x, of.sheen.y, of.sheen.z, velvet);
        gl.uniform1f(known.at(gpu::MIRROR), of.environment);
        gl.uniform1f(known.at(gpu::BUMPS), if of.bump_map.is_some() { of.bump_scale } else { of.normal_scale });
        const SAMPLERS: [usize; 6] =
            [gpu::MAP, gpu::GLOW_MAP, gpu::NORMAL_MAP, gpu::BUMP_MAP, gpu::ROUGH_MAP, gpu::SHADE_MAP];
        let units = SAMPLERS.map(|sampler| known.has(sampler));
        for (unit, map) in units.into_iter().zip(maps(of)) {
            if let Some(unit) = unit {
                self.gpu.bind(scene, unit, Gl::TEXTURE_2D, map);
            }
        }
        for i in 0..self.gpu.known(program).theirs.len() {
            let (name, at, sampler) = self.gpu.known(program).theirs[i].clone();
            let from =
                |id: Option<Id<crate::Uniforms>>| id.and_then(|id| scene.get_share(id)).and_then(|all| all.get(&name));
            let value = from(special)
                .or_else(|| of.uniforms.get(&name))
                .or_else(|| from(of.shared))
                .or_else(|| scene.uniforms.get(&name));
            match value {
                Some(value) => self.gpu.uniform(scene, &at, sampler, value),
                None => {
                    if let Some((unit, target)) = sampler {
                        self.gpu.bind(scene, unit, target, None);
                    }
                }
            }
        }
        if pass.depth {
            gl.disable(Gl::BLEND);
            gl.enable(Gl::DEPTH_TEST);
            gl.depth_mask(true);
            gl.disable(Gl::POLYGON_OFFSET_FILL);
            return;
        }
        let toggle = |what: u32, on: bool| if on { gl.enable(what) } else { gl.disable(what) };
        toggle(Gl::BLEND, of.blend != Blend::None);
        match of.blend {
            Blend::None => {}
            Blend::Alpha => {
                gl.blend_func_separate(Gl::SRC_ALPHA, Gl::ONE_MINUS_SRC_ALPHA, Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA)
            }
            Blend::Add => gl.blend_func_separate(Gl::SRC_ALPHA, Gl::ONE, Gl::ONE, Gl::ONE),
            Blend::Multiply => gl.blend_func_separate(Gl::DST_COLOR, Gl::ZERO, Gl::ZERO, Gl::ONE),
            Blend::Light => gl.blend_func_separate(Gl::SRC_ALPHA, Gl::ONE, Gl::ZERO, Gl::ONE),
            Blend::Over => gl.blend_func_separate(Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA, Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA),
            Blend::Sum => gl.blend_func_separate(Gl::ONE, Gl::ONE, Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA),
            Blend::Double => gl.blend_func_separate(Gl::DST_COLOR, Gl::SRC_COLOR, Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA),
        }
        toggle(Gl::DEPTH_TEST, of.tests_depth);
        gl.depth_mask(of.writes_depth.unwrap_or(of.blend == Blend::None));
        toggle(Gl::POLYGON_OFFSET_FILL, of.offset != (0.0, 0.0));
        gl.polygon_offset(of.offset.0, of.offset.1);
    }

    /// Makes the pictures of the surroundings, once for each environment and each version of its picture.
    fn surround(&mut self, scene: &Scene, of: Environment, stats: &mut Stats) {
        let version = match of {
            Environment::None => return,
            Environment::Of(_) => 1,
            Environment::Round(id) => {
                if self.gpu.image(scene, id).is_none() {
                    return;
                }
                scene.textures.version(id)
            }
        };
        if !self.gpu.floats || self.around.iter().any(|had| had.0 == of && had.1 == version) {
            return;
        }
        let gl = self.gpu.gl.clone();
        let Some(frame) = gl.create_framebuffer() else { return };
        let cube = |size: u32, mips: i32| {
            let filter = if mips > 1 { Gl::LINEAR_MIPMAP_LINEAR } else { Gl::LINEAR };
            let new = gpu::texture(&gl, Gl::TEXTURE_CUBE_MAP, filter, Gl::CLAMP_TO_EDGE);
            gl.tex_storage_2d(Gl::TEXTURE_CUBE_MAP, mips, Gl::RGBA16F, size as i32, size as i32);
            new
        };
        let onto = |cube: &WebGlTexture, side: u32, mip: i32| {
            gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&frame));
            let place = Gl::TEXTURE_CUBE_MAP_POSITIVE_X + side;
            gl.framebuffer_texture_2d(Gl::FRAMEBUFFER, Gl::COLOR_ATTACHMENT0, place, Some(cube), mip);
        };
        let (sharp, soft) = (cube(AROUND, ROUGHER as i32 + 1), cube(16, 1));
        let raw = cube(AROUND * 2, 9);
        match of {
            Environment::Of(root) => {
                let depth = gl.create_renderbuffer();
                gl.bind_renderbuffer(Gl::RENDERBUFFER, depth.as_ref());
                let side = AROUND as i32 * 2;
                gl.renderbuffer_storage(Gl::RENDERBUFFER, Gl::DEPTH_COMPONENT24, side, side);
                gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&frame));
                gl.framebuffer_renderbuffer(Gl::FRAMEBUFFER, Gl::DEPTH_ATTACHMENT, Gl::RENDERBUFFER, depth.as_ref());
                const WAYS: [(Vec3, Vec3); 6] = [
                    (Vec3::X, Vec3::NEG_Y),
                    (Vec3::NEG_X, Vec3::NEG_Y),
                    (Vec3::Y, Vec3::Z),
                    (Vec3::NEG_Y, Vec3::NEG_Z),
                    (Vec3::Z, Vec3::NEG_Y),
                    (Vec3::NEG_Z, Vec3::NEG_Y),
                ];
                for (i, (way, up)) in WAYS.into_iter().enumerate() {
                    onto(&raw, i as u32, 0);
                    let mut camera = Camera::new(90.0, 0.1, 1000.0);
                    camera.aim(way, up);
                    let view = View::new(root, camera);
                    self.view(scene, &view, Some(&frame), (side, side), false, Tone::None, 1.0, Quality::LOW, stats);
                }
                gl.framebuffer_renderbuffer(Gl::FRAMEBUFFER, Gl::DEPTH_ATTACHMENT, Gl::RENDERBUFFER, None);
                gl.delete_renderbuffer(depth.as_ref());
            }
            Environment::Round(id) => {
                let Some(picture) = self.gpu.image(scene, id).map(|image| image.texture.clone()) else { return };
                for side in 0..6 {
                    onto(&raw, side, 0);
                    self.post.sphere(&mut self.gpu, &picture, true, [side as f32, -1.0, 0.0], AROUND as i32 * 2);
                }
            }
            Environment::None => {}
        }
        gl.bind_texture(Gl::TEXTURE_CUBE_MAP, Some(&raw));
        gl.generate_mipmap(Gl::TEXTURE_CUBE_MAP);
        let size = AROUND as f32 * 2.0;
        for side in 0..6 {
            for mip in 0..=ROUGHER {
                onto(&sharp, side, mip as i32);
                let rough = if mip == 0 { -1.0 } else { mip as f32 / ROUGHER as f32 };
                self.post.sphere(&mut self.gpu, &raw, false, [side as f32, rough, size], (AROUND >> mip) as i32);
            }
            onto(&soft, side, 0);
            self.post.sphere(&mut self.gpu, &raw, false, [side as f32, 2.0, size], 16);
        }
        gl.delete_texture(Some(&raw));
        gl.delete_framebuffer(Some(&frame));
        self.around.retain(|had| {
            if had.0 == of {
                gl.delete_texture(Some(&had.2));
                gl.delete_texture(Some(&had.3));
            }
            had.0 != of
        });
        self.around.push((of, version, sharp, soft));
    }
}

/// Which quality this device begins with, as `lib/render/probe.ts` and `tier.ts` choose it: by the name of its card,
/// and never above medium on a phone.
pub fn probe() -> Quality {
    let gl: Option<Gl> = (|| {
        let canvas = crate::texture::Picture::new(1, 1).0;
        canvas.get_context("webgl2").ok()??.dyn_into().ok()
    })();
    let Some(gl) = gl else { return Quality::LOW };
    // UNMASKED_RENDERER_WEBGL
    let _ = gl.get_extension("WEBGL_debug_renderer_info");
    let name = gl.get_parameter(0x9246).ok().and_then(|name| name.as_string()).unwrap_or_default().to_ascii_lowercase();
    if let Ok(Some(lose)) = gl.get_extension("WEBGL_lose_context") {
        let _ = js_sys::Reflect::get(&lose, &"loseContext".into())
            .and_then(|end| end.unchecked_into::<js_sys::Function>().call0(&lose));
    }
    let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
    let coarse = web_sys::window()
        .and_then(|window| window.match_media("(pointer: coarse)").ok()?)
        .is_some_and(|query| query.matches());
    if has(&["swiftshader", "llvmpipe", "software", "basic render"]) {
        Quality::LOW
    } else if coarse || has(&["mali", "adreno", "powervr"]) {
        Quality::MEDIUM
    } else if has(&["rtx", "radeon rx", "apple m", "geforce"]) {
        Quality::ULTRA
    } else if has(&["intel"]) {
        Quality::MEDIUM
    } else {
        Quality::HIGH
    }
}
