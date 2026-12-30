//! What is done to a picture after it is drawn.

use std::cell::RefCell;

use web_sys::{
    WebGl2RenderingContext as Gl, WebGlFramebuffer, WebGlRenderbuffer, WebGlTexture, WebGlVertexArrayObject,
};

use super::gpu::{self, Gpu};
use crate::scene::Scene;
use crate::view::Frame;

/// A picture with a frame to draw into it.
struct Sheet {
    texture: WebGlTexture,
    frame: WebGlFramebuffer,
    size: (i32, i32),
}

pub struct Post {
    /// A triangle over the whole screen has no corners of its own.
    empty: WebGlVertexArrayObject,
    size: (i32, i32, i32, bool),
    /// Where the scene is drawn, with several samples to a pixel.
    rough: Option<(WebGlFramebuffer, WebGlRenderbuffer, WebGlRenderbuffer)>,
    /// The scene with one, and its depth.
    clean: Option<Sheet>,
    depth: Option<WebGlTexture>,
    other: Option<Sheet>,
    /// In screen colours, for the last smoothing.
    last: Option<Sheet>,
    /// Bright light on ever smaller sheets, twice each.
    bloom: Vec<[Sheet; 2]>,
    seed: RefCell<f32>,
}

const COVER: &str = "out vec2 vUv;\nvoid main() {\n  vec2 at = vec2(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0);\n  vUv = at * 0.5 + 0.5;\n  gl_Position = vec4(at, 0.0, 1.0);\n}\n";
const START: &str = "#version 300 es\nprecision highp float;\nprecision highp int;\n";

/// Pairs of steps and weights of three.js's five blurs, and the weight of the middle.
fn weights(radius: usize) -> (f32, Vec<f32>) {
    let sigma = radius as f32 / 3.0;
    let one =
        |i: usize| if i < radius { 0.39894 * (-0.5 * (i * i) as f32 / (sigma * sigma)).exp() / sigma } else { 0.0 };
    let pairs = (1..radius).step_by(2).flat_map(|i| {
        let (a, b) = (one(i), one(i + 1));
        [(i as f32 * a + (i + 1) as f32 * b) / (a + b), a + b]
    });
    (one(0), pairs.collect())
}

impl Post {
    pub fn new(gpu: &Gpu) -> Option<Self> {
        Some(Self {
            empty: gpu.gl.create_vertex_array()?,
            size: (0, 0, 0, false),
            rough: None,
            clean: None,
            depth: None,
            other: None,
            last: None,
            bloom: Vec::new(),
            seed: RefCell::new(0.0),
        })
    }

    fn drop_all(&mut self, gl: &Gl) {
        let sheets = self.clean.take().into_iter().chain(self.other.take()).chain(self.last.take());
        for sheet in sheets.chain(self.bloom.drain(..).flatten()) {
            gl.delete_texture(Some(&sheet.texture));
            gl.delete_framebuffer(Some(&sheet.frame));
        }
        gl.delete_texture(self.depth.take().as_ref());
        if let Some((frame, color, depth)) = self.rough.take() {
            gl.delete_framebuffer(Some(&frame));
            gl.delete_renderbuffer(Some(&color));
            gl.delete_renderbuffer(Some(&depth));
        }
    }

    /// The frame to draw the scene into.
    pub fn begin(&mut self, gpu: &Gpu, size: (i32, i32), samples: i32, of: &Frame) -> Option<WebGlFramebuffer> {
        let gl = &gpu.gl;
        let deep = of.post.corners.is_some() || !of.post.passes.is_empty();
        let wanted = (size.0, size.1, samples, deep);
        if self.size != wanted || self.clean.is_none() {
            self.drop_all(gl);
            self.size = wanted;
            let clean = sheet(gl, size, Gl::RGBA16F)?;
            let attach = |kind: u32, frame: &WebGlFramebuffer, inner: u32| {
                let buffer = gl.create_renderbuffer()?;
                gl.bind_renderbuffer(Gl::RENDERBUFFER, Some(&buffer));
                gl.renderbuffer_storage_multisample(Gl::RENDERBUFFER, samples, inner, size.0, size.1);
                gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(frame));
                gl.framebuffer_renderbuffer(Gl::FRAMEBUFFER, kind, Gl::RENDERBUFFER, Some(&buffer));
                Some(buffer)
            };
            if deep {
                let depth = gpu::texture(gl, Gl::TEXTURE_2D, Gl::NEAREST, Gl::CLAMP_TO_EDGE);
                gl.tex_storage_2d(Gl::TEXTURE_2D, 1, Gl::DEPTH_COMPONENT24, size.0, size.1);
                gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&clean.frame));
                gl.framebuffer_texture_2d(Gl::FRAMEBUFFER, Gl::DEPTH_ATTACHMENT, Gl::TEXTURE_2D, Some(&depth), 0);
                self.depth = Some(depth);
            }
            // Always apart from the clean one, for the sum of samples is made by a copy.
            let frame = gl.create_framebuffer()?;
            let color = attach(Gl::COLOR_ATTACHMENT0, &frame, Gl::RGBA16F)?;
            let depth = attach(Gl::DEPTH_ATTACHMENT, &frame, Gl::DEPTH_COMPONENT24)?;
            self.rough = Some((frame, color, depth));
            self.clean = Some(clean);
        }
        self.rough.as_ref().map(|rough| rough.0.clone())
    }

    /// Draws a fragment shader over all of a frame.
    fn cover(
        &self,
        gpu: &mut Gpu,
        key: [u32; 2],
        defines: &str,
        fragment: &str,
        onto: Option<(&WebGlFramebuffer, (i32, i32))>,
        size: (i32, i32),
        set: impl FnOnce(&Gl, &gpu::Program),
    ) {
        // No material's key begins so.
        let program = gpu.program(&[u32::MAX, key[0], key[1]], || {
            let head = include_str!("head.glsl");
            let tone = include_str!("tone.glsl");
            (
                format!("{START}{COVER}"),
                format!("{START}{defines}\n{head}out vec4 outColor;\n{tone}{fragment}"),
                Vec::new(),
            )
        });
        let Some(program) = program else { return };
        let (gl, known) = (gpu.gl.clone(), gpu.use_program(program));
        if let Some((frame, size)) = onto {
            gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(frame));
            gl.viewport(0, 0, size.0, size.1);
        } else {
            gl.viewport(0, 0, size.0, size.1);
        }
        set(&gl, known);
        gl.disable(Gl::DEPTH_TEST);
        gl.depth_mask(false);
        gl.disable(Gl::BLEND);
        gl.disable(Gl::CULL_FACE);
        gl.bind_vertex_array(Some(&self.empty));
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        gl.bind_vertex_array(None);
        gl.enable(Gl::DEPTH_TEST);
        gl.depth_mask(true);
    }

    /// One side of a cube from another sphere. The frame is bound already.
    pub fn sphere(&self, gpu: &mut Gpu, from: &WebGlTexture, round: bool, how: [f32; 3], size: i32) {
        let defines = if round { "#define SOURCE sampler2D\n#define ROUND" } else { "#define SOURCE samplerCube" };
        let target = if round { Gl::TEXTURE_2D } else { Gl::TEXTURE_CUBE_MAP };
        self.cover(
            gpu,
            [1, u32::from(round)],
            defines,
            include_str!("sphere.glsl"),
            None,
            (size, size),
            |gl, known| {
                put(gl, known, gpu::PICTURE, target, from);
                gl.uniform4f(known.at(gpu::HOW), how[0], how[1], how[2], 0.0);
            },
        );
    }

    pub fn finish(&mut self, gpu: &mut Gpu, scene: &Scene, of: &Frame, size: (i32, i32)) {
        let gl = gpu.gl.clone();
        let post = &of.post;
        let (Some(rough), Some(clean)) = (&self.rough, &self.clean) else { return };
        gl.bind_framebuffer(Gl::READ_FRAMEBUFFER, Some(&rough.0));
        gl.bind_framebuffer(Gl::DRAW_FRAMEBUFFER, Some(&clean.frame));
        let what = Gl::COLOR_BUFFER_BIT | if self.depth.is_some() { Gl::DEPTH_BUFFER_BIT } else { 0 };
        gl.blit_framebuffer(0, 0, size.0, size.1, 0, 0, size.0, size.1, what, Gl::NEAREST);
        gl.invalidate_framebuffer(
            Gl::READ_FRAMEBUFFER,
            &js_sys::Array::of2(&Gl::COLOR_ATTACHMENT0.into(), &Gl::DEPTH_ATTACHMENT.into()),
        )
        .unwrap_or_default();

        if (post.corners.is_some() || !post.passes.is_empty()) && self.other.is_none() {
            self.other = sheet(&gl, size, Gl::RGBA16F);
        }
        if post.fxaa && self.last.is_none() {
            self.last = sheet(&gl, size, Gl::RGBA8);
        }
        if post.bloom.is_some() && self.bloom.is_empty() {
            let half = |v: i32| ((v as f32 / 2.0).round() as i32).max(1);
            let mut now = (half(size.0), half(size.1));
            for _ in 0..5 {
                if let (Some(a), Some(b)) = (sheet(&gl, now, Gl::RGBA16F), sheet(&gl, now, Gl::RGBA16F)) {
                    self.bloom.push([a, b]);
                }
                now = (half(now.0), half(now.1));
            }
        }
        let Some(clean) = &self.clean else { return };
        // Two sheets, and which has the picture now.
        let sheets = [Some(clean), self.other.as_ref()];
        let mut at = 0;
        let next = |at: &mut usize| -> Option<(&Sheet, &Sheet)> {
            let pair = (sheets[*at]?, sheets[1 - *at]?);
            *at = 1 - *at;
            Some(pair)
        };
        if let (Some((strength, reach)), Some(depth)) = (post.corners, &self.depth)
            && let Some((from, to)) = next(&mut at)
        {
            let onto = Some((&to.frame, size));
            self.cover(gpu, [2, 0], "", include_str!("corners.glsl"), onto, size, |gl, known| {
                put(gl, known, gpu::PICTURE, Gl::TEXTURE_2D, &from.texture);
                put(gl, known, gpu::DEPTH, Gl::TEXTURE_2D, depth);
                gl.uniform4f(known.at(gpu::HOW), strength, reach, 0.0, 0.0);
            });
        }
        if let Some(bloom) = post.bloom.filter(|_| self.bloom.len() == 5) {
            let from = &sheets[at].unwrap_or(clean).texture;
            let first = &self.bloom[0][0];
            self.cover(
                gpu,
                [3, 0],
                "",
                include_str!("bright.glsl"),
                Some((&first.frame, first.size)),
                size,
                |gl, known| {
                    put(gl, known, gpu::PICTURE, Gl::TEXTURE_2D, from);
                    gl.uniform4f(known.at(gpu::STEP), bloom.threshold, 0.0, 0.0, 0.0);
                },
            );
            // The first sheet is read and written in turn; each smaller one begins with the one before.
            for i in 0..5 {
                let (middle, pairs) = weights(6 + i * 4);
                let [a, b] = &self.bloom[i];
                let first = if i == 0 { a } else { &self.bloom[i - 1][0] };
                for (from, to, way) in [(first, b, (1.0, 0.0)), (b, a, (0.0, 1.0))] {
                    let step = (way.0 / a.size.0 as f32, way.1 / a.size.1 as f32);
                    self.cover(
                        gpu,
                        [4, 0],
                        "",
                        include_str!("blur.glsl"),
                        Some((&to.frame, to.size)),
                        size,
                        |gl, known| {
                            put(gl, known, gpu::PICTURE, Gl::TEXTURE_2D, &from.texture);
                            gl.uniform4f(known.at(gpu::STEP), step.0, step.1, (pairs.len() / 2) as f32, middle);
                            gl.uniform2fv_with_f32_array(known.at(gpu::WEIGHTS), &pairs);
                        },
                    );
                }
            }
        }
        let lit = post.bloom.filter(|_| self.bloom.len() == 5);
        *self.seed.borrow_mut() += 0.618_034;
        let seed = self.seed.borrow().fract();
        let compose = |gpu: &mut Gpu, from: &Sheet, bloom: bool, last: bool, onto: Option<&Sheet>| {
            let flags = [
                ("BLOOM", bloom && lit.is_some()),
                ("LAST", last),
                ("DIRECT", last),
                ("GRAIN", last && post.grain > 0.0),
                ("FRINGE", last && post.fringe > 0.0),
            ];
            let bits = flags.iter().enumerate().fold(0, |bits, (i, flag)| bits | u32::from(flag.1) << i);
            let mut defines: String =
                flags.iter().filter(|flag| flag.1).map(|flag| format!("#define {}\n", flag.0)).collect();
            let tone = if last { of.tone as u32 } else { 0 };
            defines += &format!("#define TONE {tone}\n");
            if onto.is_none() {
                gpu.gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
            }
            let key = [5, bits | tone << 8];
            let onto = onto.map(|sheet| (&sheet.frame, size));
            self.cover(gpu, key, &defines, include_str!("post.glsl"), onto, size, |gl, known| {
                put(gl, known, gpu::PICTURE, Gl::TEXTURE_2D, &from.texture);
                if let Some(bloom) = lit {
                    for (i, sheet) in self.bloom.iter().enumerate() {
                        put(gl, known, gpu::BLOOM + i, Gl::TEXTURE_2D, &sheet[0].texture);
                    }
                    gl.uniform4f(known.at(gpu::STEP), bloom.strength, bloom.radius, 0.0, 0.0);
                }
                gl.uniform4f(known.at(gpu::HOW), post.vignette, post.fringe, post.grain, seed);
            });
        };
        let mut bloomed = false;
        if !post.passes.is_empty() {
            if lit.is_some()
                && let Some((from, to)) = next(&mut at)
            {
                compose(gpu, from, true, false, Some(to));
                bloomed = true;
            }
            for id in &post.passes {
                let Some((_, fragment)) = scene.get_shader(*id).and_then(|own| own.whole.as_ref()) else { continue };
                let Some((from, to)) = next(&mut at) else { break };
                let key = [6 + id.at, scene.shaders.version(*id)];
                self.pass(gpu, scene, key, fragment, from, to, size);
            }
        }
        let from = sheets[at].unwrap_or(clean);
        compose(gpu, from, !bloomed, true, self.last.as_ref().filter(|_| post.fxaa));
        if let Some(last) = self.last.as_ref().filter(|_| post.fxaa) {
            gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
            self.cover(gpu, [7, u32::MAX], "", include_str!("fxaa.glsl"), None, size, |gl, known| {
                put(gl, known, gpu::PICTURE, Gl::TEXTURE_2D, &last.texture);
            });
        }
    }

    /// A pass of the game's own: its values are the scene's.
    fn pass(
        &self,
        gpu: &mut Gpu,
        scene: &Scene,
        key: [u32; 2],
        fragment: &str,
        from: &Sheet,
        to: &Sheet,
        size: (i32, i32),
    ) {
        let source = format!("in vec2 vUv;\nuniform highp sampler2D uPicture, uDepth;\n{fragment}");
        let whole = [u32::MAX, key[0] + 1000, key[1]];
        // Made first, so that its values are set before it is drawn.
        let made = gpu.program(&whole, || {
            let head = include_str!("head.glsl");
            let tone = include_str!("tone.glsl");
            (format!("{START}{COVER}"), format!("{START}{head}out vec4 outColor;\n{tone}{source}"), Vec::new())
        });
        let Some(made) = made else { return };
        gpu.use_program(made);
        for i in 0..gpu.known(made).theirs.len() {
            let (name, at, sampler) = gpu.known(made).theirs[i].clone();
            if let Some(value) = scene.uniforms.get(&name) {
                gpu.uniform(scene, &at, sampler, value);
            }
        }
        self.cover(gpu, [key[0] + 1000, key[1]], "", &source, Some((&to.frame, size)), size, |gl, known| {
            put(gl, known, gpu::PICTURE, Gl::TEXTURE_2D, &from.texture);
            if let Some(depth) = &self.depth {
                put(gl, known, gpu::DEPTH, Gl::TEXTURE_2D, depth);
            }
        });
    }
}

fn put(gl: &Gl, known: &gpu::Program, sampler: usize, target: u32, texture: &WebGlTexture) {
    if let Some(unit) = known.has(sampler) {
        gl.active_texture(Gl::TEXTURE0 + unit as u32);
        gl.bind_texture(target, Some(texture));
    }
}

fn sheet(gl: &Gl, size: (i32, i32), inner: u32) -> Option<Sheet> {
    let texture = gpu::texture(gl, Gl::TEXTURE_2D, Gl::LINEAR, Gl::CLAMP_TO_EDGE);
    gl.tex_storage_2d(Gl::TEXTURE_2D, 1, inner, size.0, size.1);
    let frame = gl.create_framebuffer()?;
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&frame));
    gl.framebuffer_texture_2d(Gl::FRAMEBUFFER, Gl::COLOR_ATTACHMENT0, Gl::TEXTURE_2D, Some(&texture), 0);
    Some(Sheet { texture, frame, size })
}
