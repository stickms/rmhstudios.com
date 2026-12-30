//! WebGL2 for the takeover: the depth-cone Voronoi renderer of the morph (`engine/render/voronoi-gl.ts`, textured and
//! transparent, as the takeover uses it) and the decoder half of the datamosh (`idle/mosh-gl.ts`).

use js_sys::{Float32Array, Object, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlFramebuffer, WebGlProgram, WebGlTexture,
    WebGlUniformLocation, WebGlVertexArrayObject,
};

use super::engine::{canvas, context_2d, release};
use crate::calc::idle::mosh::{DRAG, INTRA, SKIP};

const CONE_SEGMENTS: usize = 12;
const CONE_RADIUS_CELLS: f32 = 4.0;

fn context(canvas: &HtmlCanvasElement, attributes: &[(&str, JsValue)]) -> Option<Gl> {
    let options = Object::new();
    for (name, value) in attributes {
        let _ = Reflect::set(&options, &(*name).into(), value);
    }
    canvas.get_context_with_context_options("webgl2", &options).ok().flatten()?.dyn_into().ok()
}

fn lose(gl: &Gl) {
    if let Ok(Some(extension)) = gl.get_extension("WEBGL_lose_context")
        && let Ok(lose) = super::super::field(&extension, "loseContext").dyn_into::<js_sys::Function>()
    {
        let _ = lose.call0(&extension);
    }
}

/// Whether this browser has WebGL2 at all.
pub fn available() -> bool {
    let probe = canvas(1, 1);
    let Some(gl) = context(&probe, &[]) else { return false };
    lose(&gl);
    true
}

fn link(gl: &Gl, vertex: &str, fragment: &str) -> Option<WebGlProgram> {
    let program = gl.create_program()?;
    for (kind, source) in [(Gl::VERTEX_SHADER, vertex), (Gl::FRAGMENT_SHADER, fragment)] {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(&shader, source);
        gl.compile_shader(&shader);
        gl.attach_shader(&program, &shader);
        gl.delete_shader(Some(&shader));
    }
    gl.link_program(&program);
    if gl.get_program_parameter(&program, Gl::LINK_STATUS).is_truthy() {
        return Some(program);
    }
    gl.delete_program(Some(&program));
    None
}

const CONE_VERTEX: &str = "#version 300 es
precision highp float;
precision highp int;
layout(location = 0) in vec3 aCorner;
layout(location = 1) in vec2 aSeed;
layout(location = 2) in vec4 aColor;
uniform float uSpace;
uniform int uSide;
uniform float uRadius;
flat out vec4 vColor;
out vec2 vOffset;
flat out vec2 vHome;
void main() {
  float radius = uRadius * uSpace / float(uSide);
  vec2 offset = aCorner.xy * radius;
  vec2 p = aSeed + offset;
  gl_Position = vec4(p.x / uSpace * 2.0 - 1.0, 1.0 - p.y / uSpace * 2.0, aCorner.z * 2.0 - 1.0, 1.0);
  vColor = aColor;
  vOffset = offset;
  vec2 cell = vec2(float(gl_InstanceID % uSide), float(gl_InstanceID / uSide));
  vHome = (cell + 0.5) * uSpace / float(uSide);
}
";

const CONE_FRAGMENT: &str = "#version 300 es
precision highp float;
precision highp sampler2D;
flat in vec4 vColor;
in vec2 vOffset;
flat in vec2 vHome;
uniform sampler2D uTex;
uniform float uSpace;
uniform float uMix;
out vec4 outColor;
void main() {
  vec3 page = texture(uTex, (vHome + vOffset) / uSpace).rgb;
  outColor = vec4(mix(page, vColor.rgb, uMix), 1.0);
}
";

pub struct Voronoi {
    gl: Gl,
    canvas: HtmlCanvasElement,
    program: WebGlProgram,
    vao: WebGlVertexArrayObject,
    buffers: Vec<WebGlBuffer>,
    texture: WebGlTexture,
    mix: Option<WebGlUniformLocation>,
    cells: i32,
}

impl Voronoi {
    /// `colors`: RGBA per cell. `picture`: what each cell shows of the page before it takes its own colour.
    pub fn new(
        canvas: &HtmlCanvasElement,
        side: usize,
        space: f32,
        colors: &[u8],
        picture: &HtmlCanvasElement,
    ) -> Option<Self> {
        let gl = context(
            canvas,
            &[
                ("alpha", true.into()),
                ("antialias", false.into()),
                ("depth", true.into()),
                ("stencil", false.into()),
                ("premultipliedAlpha", true.into()),
                ("preserveDrawingBuffer", false.into()),
            ],
        )?;
        let program = link(&gl, CONE_VERTEX, CONE_FRAGMENT)?;
        // The rim polygon contains the unit circle, so a rim pixel is never cut short of the radius.
        let rim = 1.0 / (std::f32::consts::PI / CONE_SEGMENTS as f32).cos();
        let mut vertices = [0.0f32; (CONE_SEGMENTS + 1) * 3];
        let mut indices = [0u8; CONE_SEGMENTS * 3];
        for i in 0..CONE_SEGMENTS {
            let a = i as f32 / CONE_SEGMENTS as f32 * std::f32::consts::TAU;
            vertices[(i + 1) * 3..(i + 2) * 3].copy_from_slice(&[a.cos() * rim, a.sin() * rim, 1.0]);
            indices[i * 3..i * 3 + 3].copy_from_slice(&[0, 1 + i as u8, 1 + ((i + 1) % CONE_SEGMENTS) as u8]);
        }
        let vao = gl.create_vertex_array()?;
        let cone = gl.create_buffer()?;
        let index = gl.create_buffer()?;
        let seeds = gl.create_buffer()?;
        let color = gl.create_buffer()?;
        gl.use_program(Some(&program));
        gl.bind_vertex_array(Some(&vao));
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&cone));
        gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &Float32Array::from(&vertices[..]), Gl::STATIC_DRAW);
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_with_i32(0, 3, Gl::FLOAT, false, 0, 0);
        gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&index));
        gl.buffer_data_with_array_buffer_view(
            Gl::ELEMENT_ARRAY_BUFFER,
            &Uint8Array::from(&indices[..]),
            Gl::STATIC_DRAW,
        );
        let cells = side * side;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&color));
        gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &Uint8Array::from(colors), Gl::STATIC_DRAW);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_with_i32(2, 4, Gl::UNSIGNED_BYTE, true, 0, 0);
        gl.vertex_attrib_divisor(2, 1);
        // The seed buffer stays bound, so a draw uploads positions without a rebind.
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&seeds));
        gl.buffer_data_with_i32(Gl::ARRAY_BUFFER, (cells * 8) as i32, Gl::DYNAMIC_DRAW);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_with_i32(1, 2, Gl::FLOAT, false, 0, 0);
        gl.vertex_attrib_divisor(1, 1);
        let at = |name| gl.get_uniform_location(&program, name);
        gl.uniform1f(at("uRadius").as_ref(), CONE_RADIUS_CELLS);
        gl.uniform1i(at("uTex").as_ref(), 0);
        gl.uniform1f(at("uSpace").as_ref(), space);
        gl.uniform1i(at("uSide").as_ref(), side as i32);
        let mix = at("uMix");
        let texture = gl.create_texture()?;
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
        gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, 0);
        gl.tex_image_2d_with_u32_and_u32_and_html_canvas_element(
            Gl::TEXTURE_2D,
            0,
            Gl::RGBA as i32,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            picture,
        )
        .ok()?;
        for (name, value) in [
            (Gl::TEXTURE_MIN_FILTER, Gl::LINEAR),
            (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR),
            (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
            (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameteri(Gl::TEXTURE_2D, name, value as i32);
        }
        gl.enable(Gl::DEPTH_TEST);
        gl.depth_func(Gl::LESS);
        gl.clear_depth(1.0);
        gl.clear_color(0.0, 0.0, 0.0, 0.0);
        gl.disable(Gl::BLEND);
        gl.disable(Gl::CULL_FACE);
        Some(Self {
            gl,
            canvas: canvas.clone(),
            program,
            vao,
            buffers: vec![cone, index, seeds, color],
            texture,
            mix,
            cells: cells as i32,
        })
    }

    pub fn resize(&self, side: u32) {
        let side = side.max(1);
        self.canvas.set_width(side);
        self.canvas.set_height(side);
        self.gl.viewport(0, 0, side as i32, side as i32);
    }

    /// A lost context draws nothing: the page shows through until the visitor moves.
    pub fn draw(&self, positions: &[f32], mix: f32) {
        if self.gl.is_context_lost() {
            return;
        }
        let gl = &self.gl;
        gl.buffer_sub_data_with_i32_and_array_buffer_view(Gl::ARRAY_BUFFER, 0, &Float32Array::from(positions));
        gl.uniform1f(self.mix.as_ref(), mix);
        gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);
        gl.draw_elements_instanced_with_i32(
            Gl::TRIANGLES,
            (CONE_SEGMENTS * 3) as i32,
            Gl::UNSIGNED_BYTE,
            0,
            self.cells,
        );
    }
}

impl Drop for Voronoi {
    fn drop(&mut self) {
        let gl = &self.gl;
        gl.delete_program(Some(&self.program));
        gl.delete_vertex_array(Some(&self.vao));
        for buffer in &self.buffers {
            gl.delete_buffer(Some(buffer));
        }
        gl.delete_texture(Some(&self.texture));
        lose(gl);
    }
}

const QUAD_VERTEX: &str = "#version 300 es
layout(location = 0) in vec2 aPos;
void main() {
  gl_Position = vec4(aPos, 0.0, 1.0);
}
";

/// One frame from the last: per block keep the pixel, carry it along the scroll (with the page's change added where the
/// encoder knows the page), or clear it so the live page shows. Colors are premultiplied.
fn step_fragment() -> String {
    format!(
        "#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
precision highp usampler2D;
uniform sampler2D uPrev;
uniform sampler2D uBefore;
uniform sampler2D uAfter;
uniform usampler2D uModes;
uniform float uSize;
uniform float uSide;
uniform float uBlock;
uniform ivec2 uShift;
uniform vec2 uBeforeOff;
uniform vec2 uAfterOff;
uniform float uGain;
out vec4 outColor;
void main() {{
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec2 css = (vec2(p) + 0.5) * uSize / uSide;
  uint mode = texelFetch(uModes, ivec2(floor(css / uBlock)), 0).r;
  vec4 prev = texelFetch(uPrev, p, 0);
  if (mode == {INTRA}u) {{
    outColor = vec4(0.0);
    return;
  }}
  if (mode == {SKIP}u) {{
    outColor = prev;
    return;
  }}
  vec4 c = texelFetch(uPrev, clamp(p + uShift, ivec2(0), ivec2(int(uSide) - 1)), 0);
  if (mode == {DRAG}u) {{
    outColor = c;
    return;
  }}
  vec3 change = texture(uAfter, (css + uAfterOff) / uSize).rgb - texture(uBefore, (css + uBeforeOff) / uSize).rgb;
  outColor = vec4(clamp(c.rgb + change * uGain * c.a, vec3(0.0), vec3(c.a)), c.a);
}}
"
    )
}

const COPY_FRAGMENT: &str = "#version 300 es
precision highp float;
uniform sampler2D uSrc;
uniform float uSide;
uniform bool uFlip;
out vec4 outColor;
void main() {
  vec2 uv = gl_FragCoord.xy / uSide;
  if (uFlip) uv.y = 1.0 - uv.y;
  outColor = texture(uSrc, uv);
}
";

pub struct MoshOptions {
    /// The frame's side in device pixels.
    pub side: u32,
    pub size_css: f64,
    pub block_css: f64,
    /// Blocks a side.
    pub blocks: i32,
    pub gain: f32,
}

struct Frames {
    frames: Vec<(WebGlTexture, WebGlFramebuffer)>,
    /// The page the encoder has seen, and the slot a recapture is uploaded to before it takes that place.
    seen: WebGlTexture,
    incoming: WebGlTexture,
    modes: WebGlTexture,
    current: usize,
}

/// Made while the takeover prepares, so the shaders compile off the scroll path; its frames are allocated when the first
/// scroll begins it.
pub struct MoshGl {
    gl: Gl,
    pub canvas: HtmlCanvasElement,
    options: MoshOptions,
    step: WebGlProgram,
    copy: WebGlProgram,
    quad: WebGlBuffer,
    vao: WebGlVertexArrayObject,
    frames: Option<Frames>,
    scratch: Option<HtmlCanvasElement>,
}

impl MoshGl {
    pub fn new(canvas: HtmlCanvasElement, options: MoshOptions) -> Option<Self> {
        // A pixel until it is begun.
        canvas.set_width(1);
        canvas.set_height(1);
        let gl = context(
            &canvas,
            &[
                ("alpha", true.into()),
                ("antialias", false.into()),
                ("depth", false.into()),
                ("stencil", false.into()),
                ("premultipliedAlpha", true.into()),
                ("preserveDrawingBuffer", false.into()),
                ("powerPreference", "low-power".into()),
            ],
        )?;
        let (Some(step), Some(copy)) =
            (link(&gl, QUAD_VERTEX, &step_fragment()), link(&gl, QUAD_VERTEX, COPY_FRAGMENT))
        else {
            lose(&gl);
            return None;
        };
        let quad = gl.create_buffer()?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&quad));
        let corners = [-1.0f32, -1.0, 3.0, -1.0, -1.0, 3.0];
        gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &Float32Array::from(&corners[..]), Gl::STATIC_DRAW);
        let vao = gl.create_vertex_array()?;
        gl.bind_vertex_array(Some(&vao));
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_with_i32(0, 2, Gl::FLOAT, false, 0, 0);
        gl.disable(Gl::BLEND);
        gl.disable(Gl::DEPTH_TEST);
        gl.pixel_storei(Gl::UNPACK_ALIGNMENT, 1);
        gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, 0);
        gl.use_program(Some(&step));
        let at = |name| gl.get_uniform_location(&step, name);
        for (i, name) in ["uPrev", "uBefore", "uAfter", "uModes"].into_iter().enumerate() {
            gl.uniform1i(at(name).as_ref(), i as i32);
        }
        gl.uniform1f(at("uSize").as_ref(), options.size_css as f32);
        gl.uniform1f(at("uSide").as_ref(), options.side as f32);
        gl.uniform1f(at("uBlock").as_ref(), options.block_css as f32);
        gl.uniform1f(at("uGain").as_ref(), options.gain);
        gl.use_program(Some(&copy));
        gl.uniform1i(gl.get_uniform_location(&copy, "uSrc").as_ref(), 0);
        gl.uniform1f(gl.get_uniform_location(&copy, "uSide").as_ref(), options.side as f32);
        Some(Self { gl, canvas, options, step, copy, quad, vao, frames: None, scratch: None })
    }

    pub fn side(&self) -> u32 {
        self.options.side
    }

    fn texture(&self, filter: u32, format: u32, side: i32) -> Option<WebGlTexture> {
        let gl = &self.gl;
        let t = gl.create_texture()?;
        gl.bind_texture(Gl::TEXTURE_2D, Some(&t));
        for (name, value) in [
            (Gl::TEXTURE_MIN_FILTER, filter),
            (Gl::TEXTURE_MAG_FILTER, filter),
            (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
            (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameteri(Gl::TEXTURE_2D, name, value as i32);
        }
        gl.tex_storage_2d(Gl::TEXTURE_2D, 1, format, side, side);
        Some(t)
    }

    fn allocate(&self) -> Option<Frames> {
        let gl = &self.gl;
        let side = self.options.side;
        self.canvas.set_width(side);
        self.canvas.set_height(side);
        let side = side as i32;
        gl.viewport(0, 0, side, side);
        let mut frames = Vec::new();
        for _ in 0..2 {
            let t = self.texture(Gl::NEAREST, Gl::RGBA8, side)?;
            let fb = gl.create_framebuffer()?;
            gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fb));
            gl.framebuffer_texture_2d(Gl::FRAMEBUFFER, Gl::COLOR_ATTACHMENT0, Gl::TEXTURE_2D, Some(&t), 0);
            frames.push((t, fb));
        }
        Some(Frames {
            frames,
            seen: self.texture(Gl::LINEAR, Gl::RGBA8, side)?,
            incoming: self.texture(Gl::LINEAR, Gl::RGBA8, side)?,
            modes: self.texture(Gl::NEAREST, Gl::R8UI, self.options.blocks)?,
            current: 0,
        })
    }

    /// Draws `source` at the frame's size into `texture`. Captures arrive at the screen's density.
    fn upload(&mut self, texture: &WebGlTexture, source: &HtmlCanvasElement, premultiply: bool) -> bool {
        let side = self.options.side;
        let fitted = if source.width() == side && source.height() == side {
            source.clone()
        } else {
            let scratch = self.scratch.get_or_insert_with(|| canvas(side, side));
            let Some(ctx) = context_2d(scratch, false) else { return false };
            ctx.clear_rect(0.0, 0.0, side.into(), side.into());
            if ctx
                .draw_image_with_html_canvas_element_and_dw_and_dh(source, 0.0, 0.0, side.into(), side.into())
                .is_err()
            {
                return false;
            }
            scratch.clone()
        };
        let gl = &self.gl;
        gl.bind_texture(Gl::TEXTURE_2D, Some(texture));
        gl.pixel_storei(Gl::UNPACK_PREMULTIPLY_ALPHA_WEBGL, premultiply.into());
        gl.tex_sub_image_2d_with_u32_and_u32_and_html_canvas_element(
            Gl::TEXTURE_2D,
            0,
            0,
            0,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            &fitted,
        )
        .is_ok()
    }

    /// Draws `texture` into `into` (None: the canvas, flipped to its bottom-up rows).
    fn copy_to(&self, texture: &WebGlTexture, into: Option<&WebGlFramebuffer>, flip: bool) {
        let gl = &self.gl;
        gl.use_program(Some(&self.copy));
        gl.bind_framebuffer(Gl::FRAMEBUFFER, into);
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(texture));
        gl.uniform1i(gl.get_uniform_location(&self.copy, "uFlip").as_ref(), flip.into());
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
    }

    /// Starts from `frame`, the takeover's picture, and `capture`, the page the encoder last saw.
    pub fn begin(&mut self, frame: &HtmlCanvasElement, capture: &HtmlCanvasElement) -> bool {
        if self.gl.is_context_lost() || self.frames.is_some() {
            return false;
        }
        let Some(bufs) = self.allocate() else { return false };
        if !self.upload(&bufs.incoming, frame, true) {
            return false;
        }
        self.copy_to(&bufs.incoming, Some(&bufs.frames[0].1), false);
        if !self.upload(&bufs.seen, capture, false) {
            return false;
        }
        self.copy_to(&bufs.frames[0].0, None, true);
        self.frames = Some(bufs);
        true
    }

    /// One step. `modes` has a byte per block; `shift` is in frame pixels, the offsets in CSS pixels into the captures.
    pub fn step(
        &mut self,
        modes: &[u8],
        shift: (i32, i32),
        before_off: (f64, f64),
        after_off: (f64, f64),
        next_capture: Option<&HtmlCanvasElement>,
    ) -> bool {
        if self.gl.is_context_lost() {
            return false;
        }
        let Some(mut b) = self.frames.take() else { return false };
        if let Some(capture) = next_capture
            && !self.upload(&b.incoming, capture, false)
        {
            self.frames = Some(b);
            return false;
        }
        let gl = &self.gl;
        let blocks = self.options.blocks;
        gl.active_texture(Gl::TEXTURE3);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&b.modes));
        let sent = gl.tex_sub_image_2d_with_i32_and_i32_and_u32_and_type_and_opt_u8_array(
            Gl::TEXTURE_2D,
            0,
            0,
            0,
            blocks,
            blocks,
            Gl::RED_INTEGER,
            Gl::UNSIGNED_BYTE,
            Some(modes),
        );
        let next = 1 - b.current;
        gl.use_program(Some(&self.step));
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&b.frames[next].1));
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&b.frames[b.current].0));
        gl.active_texture(Gl::TEXTURE1);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&b.seen));
        gl.active_texture(Gl::TEXTURE2);
        gl.bind_texture(Gl::TEXTURE_2D, Some(if next_capture.is_some() { &b.incoming } else { &b.seen }));
        let at = |name| gl.get_uniform_location(&self.step, name);
        gl.uniform2i(at("uShift").as_ref(), shift.0, shift.1);
        gl.uniform2f(at("uBeforeOff").as_ref(), before_off.0 as f32, before_off.1 as f32);
        gl.uniform2f(at("uAfterOff").as_ref(), after_off.0 as f32, after_off.1 as f32);
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        b.current = next;
        if next_capture.is_some() {
            std::mem::swap(&mut b.seen, &mut b.incoming);
        }
        self.copy_to(&b.frames[b.current].0, None, true);
        self.frames = Some(b);
        sent.is_ok()
    }
}

impl Drop for MoshGl {
    fn drop(&mut self) {
        let gl = &self.gl;
        if let Some(b) = self.frames.take() {
            for (t, fb) in &b.frames {
                gl.delete_framebuffer(Some(fb));
                gl.delete_texture(Some(t));
            }
            for t in [&b.seen, &b.incoming, &b.modes] {
                gl.delete_texture(Some(t));
            }
        }
        gl.delete_buffer(Some(&self.quad));
        gl.delete_vertex_array(Some(&self.vao));
        gl.delete_program(Some(&self.step));
        gl.delete_program(Some(&self.copy));
        lose(gl);
        if let Some(scratch) = self.scratch.take() {
            release(&scratch);
        }
        release(&self.canvas);
    }
}
