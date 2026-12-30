//! The renderer itself.

use std::cell::RefCell;
use std::collections::HashMap;

use js_sys::{Float32Array, Object, Uint32Array};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, HtmlImageElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlFramebuffer, WebGlProgram,
    WebGlRenderbuffer, WebGlTexture, WebGlUniformLocation, WebGlVertexArrayObject,
};

use crate::geo::Geometry;
use crate::math::{Mat4, vec3};
use crate::scene::{Blend, Frame, INSTANCE, Instances, Light, Material, Post, Side, Wrap};
use crate::shaders;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MeshId(pub usize);
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextureId(pub usize);
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProgramId(pub usize);

struct Program {
    handle: WebGlProgram,
    places: RefCell<HashMap<String, Option<WebGlUniformLocation>>>,
}

struct Mesh {
    array: WebGlVertexArrayObject,
    /// Position, normal, uv, colour, instances, index.
    buffers: [WebGlBuffer; 6],
    count: i32,
    indexed: bool,
    colored: bool,
}

struct Target {
    frame: WebGlFramebuffer,
    texture: WebGlTexture,
    depth: Option<WebGlRenderbuffer>,
    width: i32,
    height: i32,
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Triangles,
    Lines,
    Points(f32),
}

/// A game's program, and its uniforms by name.
type Custom = (ProgramId, Vec<(&'static str, Vec<f32>)>);

struct Later {
    far: f32,
    mesh: MeshId,
    material: Material,
    instances: Vec<f32>,
    shape: Shape,
    program: Option<Custom>,
}

/// What a canvas is drawn with. It belongs to one canvas element: when the page makes another, make another renderer.
pub struct Renderer {
    gl: Gl,
    programs: Vec<Program>,
    meshes: Vec<Mesh>,
    textures: Vec<WebGlTexture>,
    /// Surface, bright, blur, finish.
    own: [usize; 4],
    scene: Option<Target>,
    bloom: Vec<(Target, Target)>,
    bloom_scale: f32,
    black: WebGlTexture,
    empty: WebGlVertexArrayObject,
    float: bool,
    frame: Frame,
    view_proj: Mat4,
    later: Vec<Later>,
}

fn numbers(data: &[f32]) -> Float32Array {
    Float32Array::from(data)
}

fn compile(gl: &Gl, vertex: &str, fragment: &str) -> Result<WebGlProgram, String> {
    let program = gl.create_program().ok_or("no program")?;
    for (kind, source) in [(Gl::VERTEX_SHADER, vertex), (Gl::FRAGMENT_SHADER, fragment)] {
        let shader = gl.create_shader(kind).ok_or("no shader")?;
        gl.shader_source(&shader, source);
        gl.compile_shader(&shader);
        gl.attach_shader(&program, &shader);
        gl.delete_shader(Some(&shader));
        if gl.get_shader_parameter(&shader, Gl::COMPILE_STATUS) != JsValue::TRUE && !gl.is_context_lost() {
            return Err(gl.get_shader_info_log(&shader).unwrap_or_default());
        }
    }
    gl.link_program(&program);
    if gl.get_program_parameter(&program, Gl::LINK_STATUS) != JsValue::TRUE && !gl.is_context_lost() {
        return Err(gl.get_program_info_log(&program).unwrap_or_default());
    }
    Ok(program)
}

impl Renderer {
    /// `context` is what `Canvas::gl` of the kit gives.
    pub fn new(context: &Object) -> Result<Self, String> {
        let gl: Gl = context.clone().dyn_into().map_err(|_| "not WebGL 2".to_owned())?;
        let float = ["EXT_color_buffer_float", "EXT_color_buffer_half_float"]
            .iter()
            .any(|name| gl.get_extension(name).ok().flatten().is_some());
        let black = gl.create_texture().ok_or("no texture")?;
        gl.bind_texture(Gl::TEXTURE_2D, Some(&black));
        gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            Gl::TEXTURE_2D,
            0,
            Gl::RGBA as i32,
            1,
            1,
            0,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            Some(&[0, 0, 0, 255]),
        )
        .map_err(|_| "no texture".to_owned())?;
        let empty = gl.create_vertex_array().ok_or("no vertex array")?;
        let mut out = Self {
            gl,
            programs: Vec::new(),
            meshes: Vec::new(),
            textures: Vec::new(),
            own: [0; 4],
            scene: None,
            bloom: Vec::new(),
            bloom_scale: 0.0,
            black,
            empty,
            float,
            frame: Frame::default(),
            view_proj: Mat4::IDENTITY,
            later: Vec::new(),
        };
        let surface = [shaders::HEAD, shaders::COMMON, shaders::SURFACE].concat();
        out.own = [
            out.link(shaders::VERTEX, &surface)?,
            out.link(shaders::QUAD, &[shaders::HEAD, shaders::BRIGHT].concat())?,
            out.link(shaders::QUAD, &[shaders::HEAD, shaders::BLUR].concat())?,
            out.link(shaders::QUAD, &[shaders::HEAD, shaders::FINISH].concat())?,
        ];
        Ok(out)
    }

    /// Whether this renderer draws on `element`.
    pub fn is_on(&self, element: &HtmlCanvasElement) -> bool {
        self.gl.canvas().is_some_and(|c| Object::is(&c, element))
    }

    /// The browser took the context away. Make a new renderer once the canvas is another one.
    pub fn lost(&self) -> bool {
        self.gl.is_context_lost()
    }

    fn link(&mut self, vertex: &str, fragment: &str) -> Result<usize, String> {
        let vertex = [shaders::HEAD, vertex].concat();
        let handle = compile(&self.gl, &vertex, fragment)?;
        self.programs.push(Program { handle, places: RefCell::default() });
        Ok(self.programs.len() - 1)
    }

    /// A fragment program of the game's own, over the same vertex program. It declares its uniforms and `main`, reads
    /// `v_world`, `v_local`, `v_normal`, `v_uv`, `v_color` and `u_camera`, and writes linear light to `o_color`.
    pub fn program(&mut self, fragment: &str) -> Result<ProgramId, String> {
        let source = [shaders::HEAD, shaders::COMMON, fragment].concat();
        self.link(shaders::VERTEX, &source).map(ProgramId)
    }

    // ── What is kept ────────────────────────────────────────────────────────

    pub fn mesh(&mut self, geometry: &Geometry) -> MeshId {
        let gl = &self.gl;
        let array = gl.create_vertex_array().expect("a vertex array");
        let buffers = std::array::from_fn(|_| gl.create_buffer().expect("a buffer"));
        self.meshes.push(Mesh { array, buffers, count: 0, indexed: false, colored: false });
        let id = MeshId(self.meshes.len() - 1);
        self.update(id, geometry);
        id
    }

    /// The same mesh with other corners.
    pub fn update(&mut self, id: MeshId, geometry: &Geometry) {
        let gl = &self.gl;
        let mesh = &mut self.meshes[id.0];
        gl.bind_vertex_array(Some(&mesh.array));
        let parts: [(&Vec<f32>, i32); 4] =
            [(&geometry.position, 3), (&geometry.normal, 3), (&geometry.uv, 2), (&geometry.color, 3)];
        for (at, (data, size)) in parts.into_iter().enumerate() {
            let at = at as u32;
            if data.is_empty() {
                gl.disable_vertex_attrib_array(at);
                continue;
            }
            gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&mesh.buffers[at as usize]));
            gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &numbers(data), Gl::STATIC_DRAW);
            gl.enable_vertex_attrib_array(at);
            gl.vertex_attrib_pointer_with_i32(at, size, Gl::FLOAT, false, 0, 0);
        }
        // The instances: one buffer, filled at each draw.
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&mesh.buffers[4]));
        for column in 0..5 {
            let at = 4 + column as u32;
            gl.enable_vertex_attrib_array(at);
            gl.vertex_attrib_pointer_with_i32(at, 4, Gl::FLOAT, false, (INSTANCE * 4) as i32, column * 16);
            gl.vertex_attrib_divisor(at, 1);
        }
        mesh.indexed = !geometry.index.is_empty();
        mesh.colored = !geometry.color.is_empty();
        mesh.count = geometry.corners() as i32;
        if mesh.indexed {
            gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&mesh.buffers[5]));
            gl.buffer_data_with_array_buffer_view(
                Gl::ELEMENT_ARRAY_BUFFER,
                &Uint32Array::from(geometry.index.as_slice()),
                Gl::STATIC_DRAW,
            );
            mesh.count = geometry.index.len() as i32;
        }
        gl.bind_vertex_array(None);
    }

    fn keep(&mut self, texture: WebGlTexture, srgb_upload: Result<(), JsValue>, wrap: Wrap, mips: bool) -> TextureId {
        let gl = &self.gl;
        if srgb_upload.is_ok() && mips {
            gl.generate_mipmap(Gl::TEXTURE_2D);
        }
        let edge = if wrap == Wrap::Repeat { Gl::REPEAT } else { Gl::CLAMP_TO_EDGE } as i32;
        let small = if mips { Gl::LINEAR_MIPMAP_LINEAR } else { Gl::LINEAR } as i32;
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, edge);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, edge);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, small);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::LINEAR as i32);
        self.textures.push(texture);
        TextureId(self.textures.len() - 1)
    }

    fn new_texture(&self) -> WebGlTexture {
        let texture = self.gl.create_texture().expect("a texture");
        self.gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
        // Row 0 of a picture is v = 1, as three.js has it.
        self.gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, 1);
        texture
    }

    /// From a canvas the game painted. `srgb`: its colours are colours, not numbers.
    pub fn texture_canvas(&mut self, from: &HtmlCanvasElement, srgb: bool, wrap: Wrap, mips: bool) -> TextureId {
        let texture = self.new_texture();
        let inner = if srgb { Gl::SRGB8_ALPHA8 } else { Gl::RGBA8 } as i32;
        let done = self.gl.tex_image_2d_with_u32_and_u32_and_html_canvas_element(
            Gl::TEXTURE_2D,
            0,
            inner,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            from,
        );
        self.keep(texture, done, wrap, mips)
    }

    /// From a picture that has loaded.
    pub fn texture_image(&mut self, from: &HtmlImageElement, srgb: bool, wrap: Wrap, mips: bool) -> TextureId {
        let texture = self.new_texture();
        let inner = if srgb { Gl::SRGB8_ALPHA8 } else { Gl::RGBA8 } as i32;
        let done = self.gl.tex_image_2d_with_u32_and_u32_and_html_image_element(
            Gl::TEXTURE_2D,
            0,
            inner,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            from,
        );
        self.keep(texture, done, wrap, mips)
    }

    /// An equirectangular picture for [`Frame::environment`]: its top row is straight up.
    pub fn environment(&mut self, from: &HtmlCanvasElement) -> TextureId {
        let texture = self.gl.create_texture().expect("a texture");
        self.gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
        self.gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, 0);
        let done = self.gl.tex_image_2d_with_u32_and_u32_and_html_canvas_element(
            Gl::TEXTURE_2D,
            0,
            Gl::SRGB8_ALPHA8 as i32,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            from,
        );
        let id = self.keep(texture, done, Wrap::Repeat, true);
        self.gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
        id
    }

    /// Gives a texture's memory back. Its id draws black afterwards.
    pub fn drop_texture(&mut self, id: TextureId) {
        self.gl.delete_texture(self.textures.get(id.0));
    }

    // ── A frame ─────────────────────────────────────────────────────────────

    fn target(&self, width: i32, height: i32, depth: bool) -> Target {
        let gl = &self.gl;
        let texture = gl.create_texture().expect("a texture");
        gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
        let (inner, kind) = if self.float { (Gl::RGBA16F, Gl::HALF_FLOAT) } else { (Gl::RGBA8, Gl::UNSIGNED_BYTE) };
        let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            Gl::TEXTURE_2D,
            0,
            inner as i32,
            width,
            height,
            0,
            Gl::RGBA,
            kind,
            None,
        );
        for (name, value) in [
            (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
            (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
            (Gl::TEXTURE_MIN_FILTER, Gl::LINEAR),
            (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR),
        ] {
            gl.tex_parameteri(Gl::TEXTURE_2D, name, value as i32);
        }
        let frame = gl.create_framebuffer().expect("a framebuffer");
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&frame));
        gl.framebuffer_texture_2d(Gl::FRAMEBUFFER, Gl::COLOR_ATTACHMENT0, Gl::TEXTURE_2D, Some(&texture), 0);
        let depth = depth.then(|| {
            let buffer = gl.create_renderbuffer().expect("a renderbuffer");
            gl.bind_renderbuffer(Gl::RENDERBUFFER, Some(&buffer));
            gl.renderbuffer_storage(Gl::RENDERBUFFER, Gl::DEPTH_COMPONENT24, width, height);
            gl.framebuffer_renderbuffer(Gl::FRAMEBUFFER, Gl::DEPTH_ATTACHMENT, Gl::RENDERBUFFER, Some(&buffer));
            buffer
        });
        Target { frame, texture, depth, width, height }
    }

    fn free(&self, target: &Target) {
        self.gl.delete_framebuffer(Some(&target.frame));
        self.gl.delete_texture(Some(&target.texture));
        self.gl.delete_renderbuffer(target.depth.as_ref());
    }

    /// Begins a picture of `width` by `height` pixels. It is stretched over the canvas by [`Renderer::end`].
    pub fn begin(&mut self, width: u32, height: u32, frame: &Frame) {
        let (width, height) = (width.max(1) as i32, height.max(1) as i32);
        if self.scene.as_ref().is_none_or(|t| (t.width, t.height) != (width, height)) {
            if let Some(old) = self.scene.take() {
                self.free(&old);
            }
            self.scene = Some(self.target(width, height, true));
            self.bloom_scale = 0.0;
        }
        self.frame = frame.clone();
        self.view_proj = frame.camera.projection() * frame.camera.view();
        self.later.clear();
        let gl = &self.gl;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, self.scene.as_ref().map(|t| &t.frame));
        gl.viewport(0, 0, width, height);
        gl.depth_mask(true);
        let c = frame.clear;
        gl.clear_color(c.r, c.g, c.b, 1.0);
        gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);
    }

    fn submit(
        &mut self,
        mesh: MeshId,
        material: &Material,
        instances: &Instances,
        shape: Shape,
        program: Option<Custom>,
    ) {
        if instances.is_empty() {
            return;
        }
        if material.blend == Blend::Opaque {
            self.paint(mesh, material, &instances.0, shape, program.as_ref());
            return;
        }
        let m = &instances.0;
        let far = (vec3(m[12], m[13], m[14]) - self.frame.camera.eye).length();
        self.later.push(Later { far, mesh, material: *material, instances: m.clone(), shape, program });
    }

    pub fn draw(&mut self, mesh: MeshId, material: &Material, instances: &Instances) {
        self.submit(mesh, material, instances, Shape::Triangles, None);
    }

    /// A mesh of pairs of corners ([`crate::geo::lines`]).
    pub fn lines(&mut self, mesh: MeshId, material: &Material, instances: &Instances) {
        self.submit(mesh, material, instances, Shape::Lines, None);
    }

    /// Square points at the mesh's corners, `size` in the world (`PointsMaterial`, sizeAttenuation).
    pub fn points(&mut self, mesh: MeshId, material: &Material, instances: &Instances, size: f32) {
        self.submit(mesh, material, instances, Shape::Points(size), None);
    }

    /// With the game's own program. A uniform of 1, 2, 3, 4 or 16 numbers is a float, vec2, vec3, vec4 or mat4.
    /// Of the material only blend, side and depth are used.
    pub fn custom(
        &mut self,
        program: ProgramId,
        mesh: MeshId,
        material: &Material,
        instances: &Instances,
        uniforms: &[(&'static str, &[f32])],
    ) {
        let owned = uniforms.iter().map(|(name, v)| (*name, v.to_vec())).collect();
        self.submit(mesh, material, instances, Shape::Triangles, Some((program, owned)));
    }

    fn place(&self, program: usize, name: &str) -> Option<WebGlUniformLocation> {
        let program = &self.programs[program];
        if let Some(found) = program.places.borrow().get(name) {
            return found.clone();
        }
        let found = self.gl.get_uniform_location(&program.handle, name);
        program.places.borrow_mut().insert(name.to_owned(), found.clone());
        found
    }

    fn set(&self, program: usize, name: &str, v: &[f32]) {
        let at = self.place(program, name);
        let at = at.as_ref();
        match v.len() {
            1 => self.gl.uniform1f(at, v[0]),
            2 => self.gl.uniform2f(at, v[0], v[1]),
            3 => self.gl.uniform3f(at, v[0], v[1], v[2]),
            4 => self.gl.uniform4f(at, v[0], v[1], v[2], v[3]),
            16 => self.gl.uniform_matrix4fv_with_f32_array(at, false, v),
            _ => {}
        }
    }

    fn flag(&self, program: usize, name: &str, value: i32) {
        self.gl.uniform1i(self.place(program, name).as_ref(), value);
    }

    fn texture(&self, unit: u32, texture: &WebGlTexture) {
        self.gl.active_texture(Gl::TEXTURE0 + unit);
        self.gl.bind_texture(Gl::TEXTURE_2D, Some(texture));
    }

    fn lights(&self, p: usize) {
        let (mut ambient, mut sky, mut ground) = ([0.0; 3], [0.0; 3], [0.0; 3]);
        let mut suns = [([0.0, 1.0, 0.0], [0.0; 3]); 2];
        let mut points = [([0.0; 4], [0.0, 0.0, 0.0, 2.0]); 4];
        let mut spot = ([0.0; 4], [0.0, 1.0, 0.0, 2.0], [0.0, 0.0, 0.0, 2.0], 3.0_f32);
        let (mut sun, mut point) = (0, 0);
        for light in &self.frame.lights {
            match *light {
                Light::Ambient(c) => ambient = c.array(),
                Light::Hemisphere(a, b) => (sky, ground) = (a.array(), b.array()),
                Light::Sun { color, from } if sun < 2 => {
                    let d = from.unit();
                    suns[sun] = ([d.x, d.y, d.z], color.array());
                    sun += 1;
                }
                Light::Point { color, at, reach, decay } if point < 4 => {
                    points[point] = ([at.x, at.y, at.z, reach], [color.r, color.g, color.b, decay]);
                    point += 1;
                }
                Light::Spot { color, at, to, reach, angle, penumbra, decay } => {
                    let d = (at - to).unit();
                    spot = (
                        [at.x, at.y, at.z, reach],
                        [d.x, d.y, d.z, angle.cos()],
                        [color.r, color.g, color.b, decay],
                        (angle * (1.0 - penumbra)).cos(),
                    );
                }
                _ => {}
            }
        }
        self.set(p, "u_ambient", &ambient);
        self.set(p, "u_sky", &sky);
        self.set(p, "u_ground", &ground);
        for (i, name) in ["u_sun_dir[0]", "u_sun_dir[1]"].into_iter().enumerate() {
            self.set(p, name, &suns[i].0);
        }
        for (i, name) in ["u_sun_color[0]", "u_sun_color[1]"].into_iter().enumerate() {
            self.set(p, name, &suns[i].1);
        }
        let at = ["u_point_at[0]", "u_point_at[1]", "u_point_at[2]", "u_point_at[3]"];
        let color = ["u_point_color[0]", "u_point_color[1]", "u_point_color[2]", "u_point_color[3]"];
        for i in 0..4 {
            self.set(p, at[i], &points[i].0);
            self.set(p, color[i], &points[i].1);
        }
        self.set(p, "u_spot_at", &spot.0);
        self.set(p, "u_spot_dir", &spot.1);
        self.set(p, "u_spot_color", &spot.2);
        self.set(p, "u_spot_inner", &[spot.3.max(spot.1[3] + 1e-4)]);
    }

    fn paint(&self, mesh: MeshId, m: &Material, instances: &[f32], shape: Shape, custom: Option<&Custom>) {
        let gl = &self.gl;
        let p = custom.map_or(self.own[0], |(id, _)| id.0);
        let mesh = &self.meshes[mesh.0];
        gl.use_program(Some(&self.programs[p].handle));
        match m.blend {
            Blend::Opaque => gl.disable(Gl::BLEND),
            Blend::Alpha => {
                gl.enable(Gl::BLEND);
                gl.blend_func_separate(Gl::SRC_ALPHA, Gl::ONE_MINUS_SRC_ALPHA, Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA);
            }
            Blend::Additive => {
                gl.enable(Gl::BLEND);
                gl.blend_func(Gl::SRC_ALPHA, Gl::ONE);
            }
        }
        if m.side == Side::Both {
            gl.disable(Gl::CULL_FACE);
        } else {
            gl.enable(Gl::CULL_FACE);
            gl.cull_face(if m.side == Side::Front { Gl::BACK } else { Gl::FRONT });
        }
        if m.depth_test {
            gl.enable(Gl::DEPTH_TEST)
        } else {
            gl.disable(Gl::DEPTH_TEST)
        }
        gl.depth_func(Gl::LEQUAL);
        gl.depth_mask(m.depth_write);

        let eye = self.frame.camera.eye;
        self.set(p, "u_view_proj", &self.view_proj.0);
        self.set(p, "u_camera", &[eye.x, eye.y, eye.z]);
        self.set(p, "u_uv", &[m.uv_scale[0], m.uv_scale[1], m.uv_offset[0], m.uv_offset[1]]);
        let height = self.scene.as_ref().map_or(1, |t| t.height) as f32;
        self.set(
            p,
            "u_point",
            &[match shape {
                Shape::Points(size) => size * height / 2.0,
                _ => 0.0,
            }],
        );
        if let Some((_, uniforms)) = custom {
            for (name, value) in uniforms {
                self.set(p, name, value);
            }
        } else {
            self.set(p, "u_color", &m.color.array());
            self.set(p, "u_opacity", &[m.opacity]);
            self.set(p, "u_emissive", &m.emissive.array());
            self.set(p, "u_glow", &[m.glow_from_color]);
            self.set(p, "u_rough", &[m.roughness]);
            self.set(p, "u_metal", &[m.metalness]);
            self.flag(p, "u_lit", i32::from(m.lit));
            for (unit, texture, sampler, has) in
                [(0, m.map, "u_map", "u_has_map"), (1, m.emissive_map, "u_emissive_map", "u_has_emissive_map")]
            {
                let found = texture.and_then(|t| self.textures.get(t.0));
                self.texture(unit, found.unwrap_or(&self.black));
                self.flag(p, sampler, unit as i32);
                self.flag(p, has, i32::from(found.is_some()));
            }
            let fog = self.frame.fog.filter(|_| m.fog);
            self.flag(p, "u_fogged", i32::from(fog.is_some()));
            if let Some(fog) = fog {
                self.set(p, "u_fog_color", &fog.color.array());
                self.set(p, "u_fog", &[fog.near, fog.far]);
            }
            let env = self.frame.environment.and_then(|(t, s)| Some((self.textures.get(t.0)?, s)));
            self.texture(2, env.map_or(&self.black, |e| e.0));
            self.flag(p, "u_env", 2);
            self.set(p, "u_env_strength", &[env.map_or(0.0, |e| e.1)]);
            // The smallest level of a 128 by 64 picture is its eighth.
            self.set(p, "u_env_top", &[6.0]);
            if m.lit {
                self.lights(p);
            }
        }

        gl.bind_vertex_array(Some(&mesh.array));
        if !mesh.colored {
            gl.vertex_attrib3f(3, 1.0, 1.0, 1.0);
        }
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&mesh.buffers[4]));
        gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &numbers(instances), Gl::STREAM_DRAW);
        let count = (instances.len() / INSTANCE) as i32;
        let mode = match shape {
            Shape::Triangles => Gl::TRIANGLES,
            Shape::Lines => Gl::LINES,
            Shape::Points(_) => Gl::POINTS,
        };
        if mesh.indexed {
            gl.draw_elements_instanced_with_i32(mode, mesh.count, Gl::UNSIGNED_INT, 0, count);
        } else {
            gl.draw_arrays_instanced(mode, 0, mesh.count, count);
        }
        gl.bind_vertex_array(None);
    }

    fn quad(&self, to: Option<&Target>, size: (i32, i32)) {
        let gl = &self.gl;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, to.map(|t| &t.frame));
        gl.viewport(0, 0, size.0, size.1);
        gl.bind_vertex_array(Some(&self.empty));
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
        gl.bind_vertex_array(None);
    }

    fn glow(&mut self, scale: f32, threshold: f32) {
        let Some((width, height)) = self.scene.as_ref().map(|t| (t.width, t.height)) else { return };
        if self.bloom_scale != scale {
            let old = std::mem::take(&mut self.bloom);
            for (a, b) in &old {
                self.free(a);
                self.free(b);
            }
            let mut w = (width as f32 * scale).round() as i32;
            let mut h = (height as f32 * scale).round() as i32;
            for _ in 0..5 {
                let (a, b) = (self.target(w.max(1), h.max(1), false), self.target(w.max(1), h.max(1), false));
                self.bloom.push((a, b));
                w = (w + 1) / 2;
                h = (h + 1) / 2;
            }
            self.bloom_scale = scale;
        }
        let Some(scene) = &self.scene else { return };
        let [_, bright, blur, _] = self.own;
        self.gl.use_program(Some(&self.programs[bright].handle));
        self.texture(0, &scene.texture);
        self.flag(bright, "u_tex", 0);
        self.set(bright, "u_threshold", &[threshold]);
        // The first level's second target holds what is bright until it is blurred across.
        let first = &self.bloom[0].1;
        self.quad(Some(first), (first.width, first.height));
        self.gl.use_program(Some(&self.programs[blur].handle));
        self.flag(blur, "u_tex", 0);
        for (level, radius) in [3, 5, 7, 9, 11].into_iter().enumerate() {
            let (a, b) = &self.bloom[level];
            let from = if level == 0 { &b.texture } else { &self.bloom[level - 1].0.texture };
            self.flag(blur, "u_radius", radius);
            self.texture(0, from);
            self.set(blur, "u_step", &[1.0 / a.width as f32, 0.0]);
            // Level 0 cannot read `b` while it writes it, so across goes to `a` and down back to `b`.
            let (across, down) = if level == 0 { (a, b) } else { (b, a) };
            self.quad(Some(across), (across.width, across.height));
            self.texture(0, &across.texture);
            self.set(blur, "u_step", &[0.0, 1.0 / a.height as f32]);
            self.quad(Some(down), (down.width, down.height));
            if level == 0 {
                // What the next level and the finish read is `a`.
                self.texture(0, &b.texture);
                self.set(blur, "u_step", &[0.0, 0.0]);
                self.quad(Some(a), (a.width, a.height));
            }
        }
    }

    /// Draws what was kept for last, then the effects, onto the canvas.
    pub fn end(&mut self, post: &Post) {
        let mut later = std::mem::take(&mut self.later);
        // Farthest first. Few of them, and no standard sort in the download.
        for i in 1..later.len() {
            let mut j = i;
            while j > 0 && later[j - 1].far < later[j].far {
                later.swap(j - 1, j);
                j -= 1;
            }
        }
        for draw in &later {
            self.paint(draw.mesh, &draw.material, &draw.instances, draw.shape, draw.program.as_ref());
        }
        later.clear();
        self.later = later;

        self.gl.disable(Gl::BLEND);
        self.gl.disable(Gl::DEPTH_TEST);
        self.gl.disable(Gl::CULL_FACE);
        self.gl.depth_mask(true);
        if let Some(bloom) = post.bloom {
            self.glow(bloom.scale, bloom.threshold);
        }
        let Some(scene) = &self.scene else { return };
        let finish = self.own[3];
        self.gl.use_program(Some(&self.programs[finish].handle));
        self.texture(0, &scene.texture);
        self.flag(finish, "u_tex", 0);
        let samplers = ["u_bloom[0]", "u_bloom[1]", "u_bloom[2]", "u_bloom[3]", "u_bloom[4]"];
        let weights = ["u_weight[0]", "u_weight[1]", "u_weight[2]", "u_weight[3]", "u_weight[4]"];
        for (i, factor) in [1.0, 0.8, 0.6, 0.4, 0.2].into_iter().enumerate() {
            let unit = i as u32 + 1;
            let level = post.bloom.and_then(|b| Some((b, self.bloom.get(i)?)));
            self.texture(unit, level.map_or(&self.black, |(_, l)| &l.0.texture));
            self.flag(finish, samplers[i], unit as i32);
            let weight = level.map_or(0.0, |(b, _)| b.strength * (factor + (1.2 - factor - factor) * b.radius));
            self.set(finish, weights[i], &[weight]);
        }
        self.set(finish, "u_exposure", &[post.tone.unwrap_or(0.0)]);
        self.set(finish, "u_shift", &[post.shift]);
        let (offset, darkness) = post.vignette.unwrap_or((0.0, 0.0));
        self.set(finish, "u_vignette", &[offset, darkness]);
        let (grain, seconds) = post.grain.unwrap_or((0.0, 0.0));
        self.set(finish, "u_grain", &[grain, seconds]);
        self.quad(None, (self.gl.drawing_buffer_width(), self.gl.drawing_buffer_height()));
    }
}
