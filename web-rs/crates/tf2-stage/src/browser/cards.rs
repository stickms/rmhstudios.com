//! Draws the cards of effects over the models. The game blends them in ways the renderer has no name for, and each is
//! a square the graphics card places by itself, so this has a shader and buffers of its own in the same context.

use std::cell::RefCell;
use std::rc::Rc;

use gl::Camera;
use tf2_loadout::particles::bundle::{self, Bundle, PARTICLES_URL, is_safe};
use tf2_loadout::particles::draw::{Layer, PARTS, STRIDE};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{
    HtmlImageElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlProgram, WebGlTexture, WebGlUniformLocation,
    WebGlVertexArrayObject,
};

use crate::effect::Effect;

const VERTEX: &str = include_str!("cards.vert.glsl");
const FRAGMENT: &str = include_str!("cards.frag.glsl");
const SAMPLERS: [&str; 5] = ["uMap", "uSecond", "uRamp", "uDepth", "uScene"];
/// Pictures no effect has shown for so many frames are let go of.
const KEPT_FRAMES: u32 = 3600;

struct Program {
    defines: String,
    program: WebGlProgram,
}

/// One picture of an effect. It is another for a use as numbers than for one as colours.
struct Picture {
    path: String,
    data: bool,
    texture: WebGlTexture,
    /// Set when the file is decoded: whether it was a picture.
    came: Rc<RefCell<Option<bool>>>,
    image: Option<HtmlImageElement>,
    /// Smaller copies for afar.
    mips: bool,
    there: bool,
    used: u32,
}

#[derive(Default)]
pub struct Cards {
    card: Option<Card>,
    /// Pictures are on their way: it has to be drawn again.
    pub waits: bool,
}

struct Card {
    corners: WebGlVertexArrayObject,
    instances: WebGlBuffer,
    white: WebGlTexture,
    programs: Vec<Program>,
    pictures: Vec<Picture>,
    frame: u32,
}

/// What a layer's shader has to know beforehand.
fn defines(of: &Layer) -> String {
    let look = &of.look;
    let all = [
        ("BLEND_FRAMES", look.blend_frames),
        ("DUAL_SEQUENCE", look.dual_sequence),
        ("MAX_LUM1", look.brightest[0]),
        ("MAX_LUM2", look.brightest[1]),
        ("EXTRACT_GREEN_ALPHA", look.green_alpha),
        ("COLOR_RAMP", look.ramp.is_some()),
        ("SECOND_TEXTURE", look.second.is_some()),
        ("PREMULTIPLIED", look.premultiplied),
        ("SOFT_PARTICLE", look.soft),
        ("REFRACT", look.refract),
        ("SIZE_LIMITS", look.sizes.is_some()),
    ];
    all.iter().filter(|(_, on)| *on).flat_map(|(name, _)| ["#define ", name, "\n"]).collect()
}

impl Cards {
    /// The context was lost, and all of this with it.
    pub fn forget(&mut self) {
        self.card = None;
    }

    /// `behind` is how far everything is and how it looks, where an effect needs it.
    pub fn draw<'a>(
        &mut self,
        gl: &Gl,
        effects: impl Iterator<Item = &'a Effect>,
        camera: &Camera,
        size: (u32, u32),
        behind: &[Option<WebGlTexture>; 2],
    ) {
        let mut begun = false;
        self.waits = false;
        for effect in effects {
            if self.card.is_none() {
                self.card = Card::new(gl);
            }
            let Some(card) = &mut self.card else { return };
            if !begun {
                begun = true;
                card.begin(gl, size);
            }
            // All of an effect is there at once, or none of it is.
            if card.fetch(gl, &effect.bundle, effect.layers.iter()) {
                for layer in &effect.layers {
                    card.layer(gl, effect, layer, camera, size, behind);
                }
            } else {
                self.waits = true;
            }
        }
        if let Some(card) = &mut self.card {
            card.end(gl, begun);
        }
    }
}

impl Card {
    fn new(gl: &Gl) -> Option<Self> {
        let (corners, square, instances) = (gl.create_vertex_array()?, gl.create_buffer()?, gl.create_buffer()?);
        gl.bind_vertex_array(Some(&corners));
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&square));
        gl.buffer_data_with_u8_array(Gl::ARRAY_BUFFER, &[0, 0, 1, 0, 0, 1, 1, 1], Gl::STATIC_DRAW);
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_with_i32(0, 2, Gl::UNSIGNED_BYTE, false, 0, 0);
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&instances));
        let mut from = 0;
        for (at, size) in (1..).zip(PARTS) {
            gl.enable_vertex_attrib_array(at);
            gl.vertex_attrib_pointer_with_i32(at, size as i32, Gl::FLOAT, false, STRIDE as i32 * 4, from * 4);
            gl.vertex_attrib_divisor(at, 1);
            from += size as i32;
        }
        gl.bind_vertex_array(None);
        let white = gl.create_texture()?;
        gl.bind_texture(Gl::TEXTURE_2D, Some(&white));
        let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            Gl::TEXTURE_2D,
            0,
            Gl::RGBA8 as i32,
            1,
            1,
            0,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            Some(&[255; 4]),
        );
        Some(Self { corners, instances, white, programs: Vec::new(), pictures: Vec::new(), frame: 0 })
    }

    fn begin(&mut self, gl: &Gl, (width, height): (u32, u32)) {
        self.frame += 1;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.viewport(0, 0, width as i32, height as i32);
        gl.bind_vertex_array(Some(&self.corners));
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.instances));
        gl.enable(Gl::BLEND);
        gl.depth_mask(false);
        gl.disable(Gl::CULL_FACE);
    }

    fn end(&mut self, gl: &Gl, begun: bool) {
        if begun {
            gl.bind_vertex_array(None);
            gl.disable(Gl::BLEND);
            gl.enable(Gl::DEPTH_TEST);
            gl.depth_mask(true);
        }
        let now = self.frame;
        self.pictures.retain(|picture| {
            let keep = now - picture.used < KEPT_FRAMES;
            if !keep {
                gl.delete_texture(Some(&picture.texture));
            }
            keep
        });
    }

    /// Asks for the pictures of an effect. Whether all of them are here.
    fn fetch<'a>(&mut self, gl: &Gl, bundle: &Bundle, layers: impl Iterator<Item = &'a Layer>) -> bool {
        let mut whole = true;
        for layer in layers {
            let Some(material) = bundle.materials.get(layer.material.as_str()) else { continue };
            let look = &layer.look;
            for (name, data) in uses(look) {
                let Some(texture) = name.and_then(|name| material.textures.get(name)) else { continue };
                for path in &texture.frames {
                    whole &= self.picture(gl, path, data, texture);
                }
            }
        }
        whole
    }

    fn picture(&mut self, gl: &Gl, path: &str, data: bool, of: &bundle::Texture) -> bool {
        let now = self.frame;
        let Some(had) = self.pictures.iter_mut().find(|had| had.path == path && had.data == data) else {
            let image = HtmlImageElement::new().ok().filter(|_| is_safe(path));
            let (Some(image), Some(texture)) = (image, gl.create_texture()) else { return true };
            gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
            let set = |what, how: u32| gl.tex_parameteri(Gl::TEXTURE_2D, what, how as i32);
            set(Gl::TEXTURE_MAG_FILTER, if of.nearest() { Gl::NEAREST } else { Gl::LINEAR });
            let near = if of.nearest() { Gl::NEAREST } else { Gl::LINEAR };
            set(Gl::TEXTURE_MIN_FILTER, if of.mipmaps() { Gl::LINEAR_MIPMAP_LINEAR } else { near });
            for (what, repeats) in [Gl::TEXTURE_WRAP_S, Gl::TEXTURE_WRAP_T].into_iter().zip(of.repeats()) {
                set(what, if repeats { Gl::REPEAT } else { Gl::CLAMP_TO_EDGE });
            }
            let came: Rc<RefCell<Option<bool>>> = Rc::default();
            for (kind, good) in [("load", true), ("error", false)] {
                let came = came.clone();
                let heard = Closure::once_into_js(move || _ = came.replace(Some(good)));
                let _ = image.add_event_listener_with_callback(kind, heard.unchecked_ref());
            }
            image.set_src(&[PARTICLES_URL, path].concat());
            let (path, mips) = (path.to_owned(), of.mipmaps());
            let new = Picture { path, data, texture, came, image: Some(image), mips, there: false, used: now };
            self.pictures.push(new);
            return false;
        };
        had.used = now;
        let Some(good) = *had.came.borrow() else { return false };
        if let Some(image) = had.image.take().filter(|_| good) {
            gl.bind_texture(Gl::TEXTURE_2D, Some(&had.texture));
            let inner = if data { Gl::RGBA8 } else { Gl::SRGB8_ALPHA8 } as i32;
            let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_html_image_element(
                Gl::TEXTURE_2D,
                0,
                inner,
                image.natural_width() as i32,
                image.natural_height() as i32,
                0,
                Gl::RGBA,
                Gl::UNSIGNED_BYTE,
                &image,
            );
            if had.mips {
                gl.generate_mipmap(Gl::TEXTURE_2D);
            }
            had.there = true;
        }
        true
    }

    fn found(&self, path: Option<&str>, data: bool) -> &WebGlTexture {
        let had = self.pictures.iter().find(|had| Some(had.path.as_str()) == path && had.data == data && had.there);
        had.map_or(&self.white, |had| &had.texture)
    }

    fn program(&mut self, gl: &Gl, defines: String) -> Option<WebGlProgram> {
        if let Some(had) = self.programs.iter().find(|had| had.defines == defines) {
            return Some(had.program.clone());
        }
        let program = gl.create_program()?;
        for (kind, text) in [(Gl::VERTEX_SHADER, VERTEX), (Gl::FRAGMENT_SHADER, FRAGMENT)] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(&shader, &["#version 300 es\nprecision highp float;\n", &defines, text].concat());
            gl.compile_shader(&shader);
            gl.attach_shader(&program, &shader);
            gl.delete_shader(Some(&shader));
        }
        gl.link_program(&program);
        gl.use_program(Some(&program));
        for (unit, name) in (0..).zip(SAMPLERS) {
            gl.uniform1i(gl.get_uniform_location(&program, name).as_ref(), unit);
        }
        self.programs.push(Program { defines, program: program.clone() });
        Some(program)
    }

    fn layer(
        &mut self,
        gl: &Gl,
        effect: &Effect,
        layer: &Layer,
        camera: &Camera,
        (width, height): (u32, u32),
        behind: &[Option<WebGlTexture>; 2],
    ) {
        let count = layer.cards.len() / STRIDE;
        let Some(material) = effect.bundle.materials.get(layer.material.as_str()).filter(|_| count > 0) else { return };
        let Some(program) = self.program(gl, defines(layer)) else { return };
        gl.use_program(Some(&program));
        let (look, moving) = (&layer.look, &layer.moving);

        let at = |name: &str| -> Option<WebGlUniformLocation> { gl.get_uniform_location(&program, name) };
        let one = |name: &str, v: f64| gl.uniform1f(at(name).as_ref(), v as f32);
        let matrix = |name: &str, m: gl::Mat4| {
            gl.uniform_matrix4fv_with_f32_array(at(name).as_ref(), false, &m.to_cols_array());
        };
        matrix("uView", camera.view());
        matrix("uProj", camera.projection(width as f32 / height.max(1) as f32));
        let shift = effect.shift;
        gl.uniform4f(at("uPlace").as_ref(), shift.x as f32, shift.y as f32, shift.z as f32, effect.scale as f32);
        gl.uniform2f(at("uResolution").as_ref(), width as f32, height as f32);
        gl.uniform3f(at("uColor").as_ref(), look.color.x as f32, look.color.y as f32, look.color.z as f32);
        gl.uniform2f(at("uScroll").as_ref(), moving.scroll[0] as f32, moving.scroll[1] as f32);
        if let Some(sizes) = look.sizes {
            let [a, b, c, d] = sizes.map(|size| size as f32);
            gl.uniform4f(at("uSize").as_ref(), a, b, c, d);
        }
        for (name, value) in [
            ("uAlpha", moving.alpha),
            ("uOverbright", look.overbright),
            ("uAddSelf", look.add_self),
            ("uAddSecond", look.add_second),
            ("uAlphaTest", look.alpha_test),
            ("uDepthScale", look.depth_scale),
            ("uRefract", look.refract_amount),
            ("uBlendMode", look.blend_mode),
            ("uZoomSecond", look.zoom_second),
        ] {
            one(name, value);
        }

        let mut textures: Vec<&WebGlTexture> = Vec::with_capacity(SAMPLERS.len());
        for (which, (name, data)) in uses(look).into_iter().enumerate() {
            let texture = name.and_then(|name| material.textures.get(name));
            let frame = if which == 0 { moving.frame } else { 0.0 };
            textures.push(self.found(texture.and_then(|texture| texture.frame(frame)), data));
        }
        textures.extend(behind.iter().map(|had| had.as_ref().unwrap_or(&self.white)));
        for (unit, texture) in (0..).zip(textures) {
            gl.active_texture(Gl::TEXTURE0 + unit);
            gl.bind_texture(Gl::TEXTURE_2D, Some(texture));
        }

        let (from, onto) = if look.mod2x {
            (Gl::DST_COLOR, Gl::SRC_COLOR)
        } else {
            let from = if look.premultiplied { Gl::ONE } else { Gl::SRC_ALPHA };
            (from, if look.additive { Gl::ONE } else { Gl::ONE_MINUS_SRC_ALPHA })
        };
        gl.blend_func_separate(from, onto, Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA);
        if look.depth_test {
            gl.enable(Gl::DEPTH_TEST)
        } else {
            gl.disable(Gl::DEPTH_TEST)
        }
        let numbers = js_sys::Float32Array::from(&layer.cards[..count * STRIDE]);
        gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &numbers, Gl::STREAM_DRAW);
        gl.draw_arrays_instanced(Gl::TRIANGLE_STRIP, 0, 4, count as i32);
    }
}

/// The textures of a layer in the shader's order, and whether each holds numbers and no colours.
fn uses(look: &tf2_loadout::particles::draw::Look) -> [(Option<&'static str>, bool); 3] {
    [(look.base, look.refract || look.green_alpha), (look.second, false), (look.ramp, false)]
}
