//! What the graphics card holds: buffers, pictures and programs, each beside the version of what it was made from.

use std::cell::RefCell;
use std::rc::Rc;

use glam::{Mat4, Vec3};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{
    HtmlImageElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlFramebuffer, WebGlProgram, WebGlRenderbuffer,
    WebGlTexture, WebGlUniformLocation, WebGlVertexArrayObject,
};

use crate::geometry::{Geometry, Topology};
use crate::material::{Shader, Value};
use crate::pool::Id;
use crate::scene::{Instances, Scene};
use crate::texture::{Format, Source, Texture, Wrap};

/// One thing of the card for each place of a pool.
pub struct Kept<T>(Vec<Option<(u32, u32, T)>>);

impl<T> Default for Kept<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Kept<T> {
    fn get<S>(&self, id: Id<S>) -> Option<&T> {
        self.0.get(id.at as usize)?.as_ref().filter(|had| had.0 == id.turn).map(|had| &had.2)
    }
    fn version<S>(&self, id: Id<S>) -> Option<u32> {
        self.0.get(id.at as usize)?.as_ref().filter(|had| had.0 == id.turn).map(|had| had.1)
    }
    fn put<S>(&mut self, id: Id<S>, version: u32, new: T) {
        let at = id.at as usize;
        if self.0.len() <= at {
            self.0.resize_with(at + 1, || None);
        }
        self.0[at] = Some((id.turn, version, new));
    }
    fn take<S>(&mut self, id: Id<S>) -> Option<T> {
        self.0.get_mut(id.at as usize)?.take().map(|had| had.2)
    }
    /// Takes out what is no longer in the scene.
    fn sweep(&mut self, alive: impl Fn(usize, u32) -> bool) -> Vec<T> {
        let dead = |(at, slot): (usize, &mut Option<(u32, u32, T)>)| {
            let turn = slot.as_ref()?.0;
            if alive(at, turn) { None } else { slot.take().map(|had| had.2) }
        };
        self.0.iter_mut().enumerate().filter_map(dead).collect()
    }
}

pub struct Mesh {
    pub vao: WebGlVertexArrayObject,
    buffers: Vec<WebGlBuffer>,
    index: Option<WebGlBuffer>,
    pub mode: u32,
    /// Corners, or indices.
    pub count: i32,
    pub indexed: bool,
    pub ball: (Vec3, f32),
    /// What it had when its arrays were bound; another set needs them bound anew.
    shape: u32,
    /// Another number for each set of buffers.
    made: u32,
}

pub struct Many {
    buffer: WebGlBuffer,
    pub count: i32,
}

pub struct Image {
    pub target: u32,
    pub texture: WebGlTexture,
    pub frame: Option<(WebGlFramebuffer, WebGlRenderbuffer, i32, i32)>,
    /// Not all of it is there yet.
    waiting: bool,
}

/// A file that was decoded, or was not: whose it is, of which version, and which side of a cube (-1: no cube).
/// A decoded file: as the browser read it, or made smaller.
enum Decoded {
    Image(HtmlImageElement),
    Small(web_sys::ImageBitmap),
}

/// The longest side a file's picture may have, and whether its rows are turned over.
type Most = (u32, bool);

fn most(of: &Texture, side: i32) -> Most {
    (if side < 0 { of.max_size } else { 0 }, of.flip)
}

/// The picture at most `how` long on a side, its numbers kept apart from its opacity; None when it is small enough.
async fn smaller(image: &HtmlImageElement, (most, flip): Most) -> Option<web_sys::ImageBitmap> {
    let (width, height) = (image.natural_width(), image.natural_height());
    let long = width.max(height);
    if most == 0 || long <= most {
        return None;
    }
    let side = |of: u32| ((f64::from(of) * f64::from(most) / f64::from(long)).round() as u32).max(1);
    let options = web_sys::ImageBitmapOptions::new();
    options.set_resize_width(side(width));
    options.set_resize_height(side(height));
    options.set_resize_quality(web_sys::ResizeQuality::High);
    options.set_premultiply_alpha(web_sys::PremultiplyAlpha::None);
    options.set_color_space_conversion(web_sys::ColorSpaceConversion::None);
    if flip {
        options.set_image_orientation(web_sys::ImageOrientation::FlipY);
    }
    let promise = web_sys::window()?
        .create_image_bitmap_with_html_image_element_and_image_bitmap_options(image, &options)
        .ok()?;
    wasm_bindgen::JsCast::dyn_into(wasm_bindgen_futures::JsFuture::from(promise).await.ok()?).ok()
}

type File = (Id<Texture>, u32, i32, Option<Decoded>);
type Arrived = Rc<RefCell<Vec<File>>>;
type Theirs = (String, WebGlUniformLocation, Option<(i32, u32)>);

pub struct Program {
    pub program: WebGlProgram,
    /// Those this renderer sets, by their place in [`OURS`].
    ours: Vec<Option<WebGlUniformLocation>>,
    /// The game's: name, where, unit and target if it is a sampler.
    pub theirs: Vec<Theirs>,
    samplers: Vec<Option<i32>>,
}

/// Names of uniforms outside the block, in the order of the constants below.
const OURS: [&str; 14] = [
    "uModel",
    "uColor",
    "uUvAt",
    "uCutoff",
    "uGlow",
    "uRoughMetal",
    "uSheen",
    "uMirror",
    "uTakes",
    "uBumps",
    "uPicture",
    "uStep",
    "uWeights",
    "uHow",
];
pub const MODEL: usize = 0;
pub const COLOR: usize = 1;
pub const UV_AT: usize = 2;
pub const CUTOFF: usize = 3;
pub const GLOW: usize = 4;
pub const ROUGH_METAL: usize = 5;
pub const SHEEN: usize = 6;
pub const MIRROR: usize = 7;
pub const TAKES: usize = 8;
pub const BUMPS: usize = 9;
pub const STEP: usize = 11;
pub const WEIGHTS: usize = 12;
pub const HOW: usize = 13;

/// Samplers this renderer fills, and the unit each has in every program.
const SAMPLERS: [&str; 19] = [
    "uMap",
    "uGlowMap",
    "uDfg",
    "uNormalMap",
    "uBumpMap",
    "uRoughMap",
    "uShadeMap",
    "uEnvironment",
    "uEnvironmentSoft",
    "uShadow",
    "uSpotShadow",
    "uBones",
    "uPicture",
    "uDepth",
    "uBloom0",
    "uBloom1",
    "uBloom2",
    "uBloom3",
    "uBloom4",
];
pub const MAP: usize = 0;
pub const GLOW_MAP: usize = 1;
pub const DFG: usize = 2;
pub const NORMAL_MAP: usize = 3;
pub const BUMP_MAP: usize = 4;
pub const ROUGH_MAP: usize = 5;
pub const SHADE_MAP: usize = 6;
pub const ENVIRONMENT: usize = 7;
pub const ENVIRONMENT_SOFT: usize = 8;
pub const SHADOW: usize = 9;
pub const SPOT_SHADOW: usize = 10;
pub const BONES: usize = 11;
pub const PICTURE: usize = 12;
pub const DEPTH: usize = 13;
pub const BLOOM: usize = 14;

impl Program {
    pub fn at(&self, name: usize) -> Option<&WebGlUniformLocation> {
        self.ours[name].as_ref()
    }
    pub fn has(&self, sampler: usize) -> Option<i32> {
        self.samplers[sampler]
    }
}

pub struct Gpu {
    pub gl: Gl,
    meshes: Kept<Mesh>,
    /// Meshes with instances: an array object for each pair, and which buffers of the mesh it has.
    pairs: Vec<(Id<Geometry>, Id<Instances>, WebGlVertexArrayObject, u32)>,
    /// How many sets of buffers were made.
    made: u32,
    manys: Kept<Many>,
    images: Kept<Image>,
    arrived: Arrived,
    programs: Vec<(Vec<u32>, Option<Program>)>,
    pub white: [WebGlTexture; 3],
    pub waiting: u32,
    anisotropy: Option<f32>,
    /// Half-float pictures may be drawn into.
    pub floats: bool,
}

pub fn texture(gl: &Gl, target: u32, smooth: u32, wrap: u32) -> WebGlTexture {
    let new = gl.create_texture().unwrap_or_else(|| wasm_bindgen::JsValue::NULL.unchecked_into());
    gl.bind_texture(target, Some(&new));
    gl.tex_parameteri(target, Gl::TEXTURE_MIN_FILTER, smooth as i32);
    gl.tex_parameteri(target, Gl::TEXTURE_MAG_FILTER, if smooth == Gl::NEAREST { smooth } else { Gl::LINEAR } as i32);
    gl.tex_parameteri(target, Gl::TEXTURE_WRAP_S, wrap as i32);
    gl.tex_parameteri(target, Gl::TEXTURE_WRAP_T, wrap as i32);
    new
}

fn layout(format: Format, srgb: bool) -> (u32, u32, u32) {
    match format {
        Format::R8 => (Gl::R8, Gl::RED, Gl::UNSIGNED_BYTE),
        Format::Rgba8 if srgb => (Gl::SRGB8_ALPHA8, Gl::RGBA, Gl::UNSIGNED_BYTE),
        Format::Rgba8 => (Gl::RGBA8, Gl::RGBA, Gl::UNSIGNED_BYTE),
        Format::Rgba16F => (Gl::RGBA16F, Gl::RGBA, Gl::HALF_FLOAT),
        Format::Rgba32F => (Gl::RGBA32F, Gl::RGBA, Gl::FLOAT),
    }
}

/// Bytes of a list for the card, as the view its numbers need.
fn numbers(format: Format, data: &[u8]) -> js_sys::Object {
    match format {
        Format::R8 | Format::Rgba8 => js_sys::Uint8Array::from(data).into(),
        Format::Rgba16F => js_sys::Uint16Array::new(&js_sys::Uint8Array::from(data).buffer()).into(),
        Format::Rgba32F => js_sys::Float32Array::new(&js_sys::Uint8Array::from(data).buffer()).into(),
    }
}

impl Gpu {
    pub fn new(gl: Gl) -> Self {
        let floats = gl.get_extension("EXT_color_buffer_float").ok().flatten().is_some()
            || gl.get_extension("EXT_color_buffer_half_float").ok().flatten().is_some();
        let _ = gl.get_extension("OES_texture_float_linear");
        let most = gl.get_extension("EXT_texture_filter_anisotropic").ok().flatten();
        // MAX_TEXTURE_MAX_ANISOTROPY_EXT
        let anisotropy = most.and_then(|_| gl.get_parameter(0x84FF).ok()?.as_f64()).map(|most| most as f32);
        gl.pixel_storei(Gl::UNPACK_COLORSPACE_CONVERSION_WEBGL, 0);
        gl.pixel_storei(Gl::UNPACK_ALIGNMENT, 1);
        let one = |target: u32| {
            let new = texture(&gl, target, Gl::NEAREST, Gl::CLAMP_TO_EDGE);
            let (white, rgba, byte) = ([255u8; 4], Gl::RGBA, Gl::UNSIGNED_BYTE);
            if target == Gl::TEXTURE_2D_ARRAY {
                let _ = gl.tex_image_3d_with_opt_u8_array(
                    target,
                    0,
                    Gl::RGBA8 as i32,
                    1,
                    1,
                    1,
                    0,
                    rgba,
                    byte,
                    Some(&white),
                );
                return new;
            }
            let sides = if target == Gl::TEXTURE_CUBE_MAP { 6 } else { 1 };
            let first = if sides == 6 { Gl::TEXTURE_CUBE_MAP_POSITIVE_X } else { target };
            for side in 0..sides {
                let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                    first + side,
                    0,
                    Gl::RGBA8 as i32,
                    1,
                    1,
                    0,
                    rgba,
                    byte,
                    Some(&white),
                );
            }
            new
        };
        let white = [one(Gl::TEXTURE_2D), one(Gl::TEXTURE_CUBE_MAP), one(Gl::TEXTURE_2D_ARRAY)];
        // What a mesh has not: white corners, instances that change nothing.
        for (at, v) in [(1, [0.0, 1.0, 0.0, 0.0]), (2, [0.0; 4]), (3, [1.0; 4]), (10, [1.0; 4]), (11, [0.0; 4])] {
            gl.vertex_attrib4f(at, v[0], v[1], v[2], v[3]);
        }
        Self {
            gl,
            meshes: Kept::default(),
            pairs: Vec::new(),
            made: 0,
            manys: Kept::default(),
            images: Kept::default(),
            arrived: Arrived::default(),
            programs: Vec::new(),
            white,
            waiting: 0,
            anisotropy,
            floats,
        }
    }

    /// Forgets what left the scene.
    pub fn sweep(&mut self, scene: &Scene) {
        let gl = &self.gl;
        for mesh in self.meshes.sweep(|at, turn| scene.geometries.alive(at, turn)) {
            gl.delete_vertex_array(Some(&mesh.vao));
            mesh.buffers.iter().chain(&mesh.index).for_each(|buffer| gl.delete_buffer(Some(buffer)));
        }
        for many in self.manys.sweep(|at, turn| scene.instances.alive(at, turn)) {
            gl.delete_buffer(Some(&many.buffer));
        }
        for image in self.images.sweep(|at, turn| scene.textures.alive(at, turn)) {
            drop_image(gl, &image);
        }
        self.pairs.retain(|(geometry, instances, vao, _)| {
            let alive = scene.geometries.get(*geometry).is_some() && scene.instances.get(*instances).is_some();
            if !alive {
                gl.delete_vertex_array(Some(vao));
            }
            alive
        });
    }

    fn buffer(&self, had: Option<WebGlBuffer>, target: u32, data: &[u8], lively: bool) -> Option<WebGlBuffer> {
        let buffer = had.or_else(|| self.gl.create_buffer())?;
        self.gl.bind_buffer(target, Some(&buffer));
        let usage = if lively { Gl::DYNAMIC_DRAW } else { Gl::STATIC_DRAW };
        self.gl.buffer_data_with_u8_array(target, data, usage);
        Some(buffer)
    }

    /// Sends a mesh if the card has not this version of it.
    pub fn mesh(&mut self, scene: &Scene, id: Id<Geometry>) -> Option<&Mesh> {
        let of = scene.geometries.get(id)?;
        let version = scene.geometries.version(id);
        if self.meshes.version(id) != Some(version) {
            let had = self.meshes.take(id);
            let new = self.send(of, had)?;
            self.meshes.put(id, version, new);
        }
        self.meshes.get(id)
    }

    fn send(&mut self, of: &Geometry, had: Option<Mesh>) -> Option<Mesh> {
        self.made += 1;
        let gl = &self.gl;
        let n = of.positions.len();
        let all: [(u32, i32, u32, usize, &[u8]); 6] = [
            (0, 3, Gl::FLOAT, n, bytemuck::cast_slice(&of.positions)),
            (1, 3, Gl::FLOAT, of.normals.len(), bytemuck::cast_slice(&of.normals)),
            (2, 2, Gl::FLOAT, of.uvs.len(), bytemuck::cast_slice(&of.uvs)),
            (3, 4, Gl::FLOAT, of.colors.len(), bytemuck::cast_slice(&of.colors)),
            (4, 4, Gl::UNSIGNED_SHORT, of.joints.len(), bytemuck::cast_slice(&of.joints)),
            (5, 4, Gl::FLOAT, of.weights.len(), bytemuck::cast_slice(&of.weights)),
        ];
        let extra = of.extra.iter().take(4).enumerate().map(|(i, extra)| {
            let size = i32::from(extra.size);
            (12 + i as u32, size, Gl::FLOAT, extra.data.len() / size as usize, bytemuck::cast_slice(&extra.data))
        });
        // A list of another length is no list for these corners.
        let lists: Vec<_> = all.into_iter().chain(extra).filter(|list| list.3 == n && n > 0).collect();
        let shape = lists.iter().fold(0, |shape, list| shape | 1 << list.0);
        let same = had.as_ref().is_some_and(|had| had.shape == shape && had.index.is_some() == !of.index.is_empty());
        let (vao, buffers, index, made) = match had {
            Some(had) if same => (had.vao, had.buffers, had.index, had.made),
            had => {
                if let Some(had) = had {
                    gl.delete_vertex_array(Some(&had.vao));
                    had.buffers.iter().chain(&had.index).for_each(|buffer| gl.delete_buffer(Some(buffer)));
                }
                (gl.create_vertex_array()?, Vec::new(), None, self.made)
            }
        };
        gl.bind_vertex_array(Some(&vao));
        let mut had = buffers.into_iter();
        let mut buffers = Vec::with_capacity(lists.len());
        for (at, size, kind, _, data) in lists {
            buffers.push(self.buffer(had.next(), Gl::ARRAY_BUFFER, data, of.lively)?);
            gl.enable_vertex_attrib_array(at);
            if at == 4 {
                gl.vertex_attrib_i_pointer_with_i32(at, size, kind, 0, 0);
            } else {
                gl.vertex_attrib_pointer_with_i32(at, size, kind, false, 0, 0);
            }
        }
        let indexed = !of.index.is_empty();
        let index = if indexed {
            Some(self.buffer(index, Gl::ELEMENT_ARRAY_BUFFER, bytemuck::cast_slice(&of.index), of.lively)?)
        } else {
            index
        };
        gl.bind_vertex_array(None);
        let mode = match of.topology {
            Topology::Triangles => Gl::TRIANGLES,
            Topology::Lines => Gl::LINES,
            Topology::Points => Gl::POINTS,
        };
        let all = if indexed { of.index.len() } else { n } as u32;
        let count = of.count.map_or(all, |count| count.min(all)) as i32;
        Some(Mesh { vao, buffers, index, mode, count, indexed, ball: of.sphere(), shape, made })
    }

    /// The array object for a mesh with instances, and how many there are.
    pub fn pair(
        &mut self,
        scene: &Scene,
        mesh: Id<Geometry>,
        id: Id<Instances>,
    ) -> Option<(WebGlVertexArrayObject, i32)> {
        self.mesh(scene, mesh)?;
        let all = scene.instances.get(id)?;
        let version = scene.instances.version(id);
        let mut fresh = false;
        if self.manys.version(id) != Some(version) {
            let had = self.manys.take(id);
            fresh = had.is_none();
            let buffer =
                self.buffer(had.map(|had| had.buffer), Gl::ARRAY_BUFFER, bytemuck::cast_slice(&all.0), true)?;
            self.manys.put(id, version, Many { buffer, count: all.0.len() as i32 });
        }
        let gl = &self.gl;
        let of = self.meshes.get(mesh)?;
        // A mesh made anew has other buffers than its pairs had bound.
        let at = self.pairs.iter().position(|pair| (pair.0, pair.1) == (mesh, id));
        if fresh || at.is_none_or(|at| self.pairs[at].3 != of.made) {
            let at = match at {
                Some(at) => at,
                None => {
                    self.pairs.push((mesh, id, gl.create_vertex_array()?, 0));
                    self.pairs.len() - 1
                }
            };
            gl.bind_vertex_array(Some(&self.pairs[at].2));
            let sizes = |at: u32| match at {
                0 | 1 => 3,
                2 => 2,
                _ => 4,
            };
            let extra = &scene.geometries.get(mesh)?.extra;
            for (slot, buffer) in (0..16).filter(|slot| of.shape & (1 << slot) != 0).zip(&of.buffers) {
                gl.bind_buffer(Gl::ARRAY_BUFFER, Some(buffer));
                gl.enable_vertex_attrib_array(slot);
                match slot {
                    4 => gl.vertex_attrib_i_pointer_with_i32(slot, 4, Gl::UNSIGNED_SHORT, 0, 0),
                    12.. => {
                        let size = i32::from(extra[slot as usize - 12].size);
                        gl.vertex_attrib_pointer_with_i32(slot, size, Gl::FLOAT, false, 0, 0);
                    }
                    _ => gl.vertex_attrib_pointer_with_i32(slot, sizes(slot), Gl::FLOAT, false, 0, 0),
                }
            }
            gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, of.index.as_ref());
            gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.manys.get(id)?.buffer));
            for i in 0..6 {
                gl.enable_vertex_attrib_array(6 + i);
                gl.vertex_attrib_pointer_with_i32(6 + i, 4, Gl::FLOAT, false, 96, i as i32 * 16);
                gl.vertex_attrib_divisor(6 + i, 1);
            }
            gl.bind_vertex_array(None);
            self.pairs[at].3 = of.made;
        }
        let vao = self.pairs.iter().find(|pair| (pair.0, pair.1) == (mesh, id))?.2.clone();
        Some((vao, self.manys.get(id)?.count))
    }

    /// The card's picture of a texture: None until some of it is there.
    pub fn image(&mut self, scene: &Scene, id: Id<Texture>) -> Option<&Image> {
        let of = scene.textures.get(id)?;
        let version = scene.textures.version(id);
        if self.images.version(id) != Some(version) {
            if let Some(had) = self.images.take(id) {
                drop_image(&self.gl, &had);
            }
            if let Some(new) = self.picture(id, version, of) {
                self.images.put(id, version, new);
            }
        }
        self.images.get(id).filter(|image| !image.waiting)
    }

    /// Puts files that were decoded since the last picture where they belong.
    pub fn receive(&mut self, scene: &Scene) {
        let all = std::mem::take(&mut *self.arrived.borrow_mut());
        for (id, version, side, image) in all {
            self.waiting = self.waiting.saturating_sub(1);
            let (Some(of), Some(image)) = (scene.textures.get(id), image) else { continue };
            if self.images.version(id) != Some(version) {
                continue;
            }
            let gl = &self.gl;
            let Some(slot) = self.images.0[id.at as usize].as_mut() else { continue };
            let had = &mut slot.2;
            gl.bind_texture(had.target, Some(&had.texture));
            let (inner, outer, kind) = layout(Format::Rgba8, of.srgb);
            gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, i32::from(of.flip));
            let place = if side < 0 { had.target } else { Gl::TEXTURE_CUBE_MAP_POSITIVE_X + side as u32 };
            match &image {
                Decoded::Image(image) => {
                    let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_html_image_element(
                        place,
                        0,
                        inner as i32,
                        image.natural_width() as i32,
                        image.natural_height() as i32,
                        0,
                        outer,
                        kind,
                        image,
                    );
                }
                // The flip is in the bitmap already: the browser does not flip one as it is sent.
                Decoded::Small(small) => {
                    let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_image_bitmap(
                        place,
                        0,
                        inner as i32,
                        small.width() as i32,
                        small.height() as i32,
                        0,
                        outer,
                        kind,
                        small,
                    );
                }
            }
            gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, 0);
            // A cube is whole when its last side came; until then its mips cannot be made.
            if of.mips {
                gl.generate_mipmap(had.target);
            }
            had.waiting = false;
        }
    }

    fn picture(&mut self, id: Id<Texture>, version: u32, of: &Texture) -> Option<Image> {
        if matches!(of.source, Source::Pending) {
            return None;
        }
        let target = match &of.source {
            Source::Cube(_) => Gl::TEXTURE_CUBE_MAP,
            Source::Layers { .. } => Gl::TEXTURE_2D_ARRAY,
            _ => Gl::TEXTURE_2D,
        };
        let filter = match (of.smooth, of.mips) {
            (false, _) => Gl::NEAREST,
            (true, false) => Gl::LINEAR,
            (true, true) => Gl::LINEAR_MIPMAP_LINEAR,
        };
        let new = texture(&self.gl, target, filter, Gl::CLAMP_TO_EDGE);
        let gl = &self.gl;
        let wrap = |wrap| match wrap {
            Wrap::Clamp => Gl::CLAMP_TO_EDGE,
            Wrap::Repeat => Gl::REPEAT,
            Wrap::Mirror => Gl::MIRRORED_REPEAT,
        } as i32;
        gl.tex_parameteri(target, Gl::TEXTURE_WRAP_S, wrap(of.wrap.0));
        gl.tex_parameteri(target, Gl::TEXTURE_WRAP_T, wrap(of.wrap.1));
        if let Some(most) = self.anisotropy.filter(|_| of.anisotropy > 1.0) {
            // TEXTURE_MAX_ANISOTROPY_EXT
            gl.tex_parameterf(target, 0x84FE, of.anisotropy.min(most));
        }
        let mut image = Image { target, texture: new, frame: None, waiting: false };
        match &of.source {
            Source::Target { width, height } => {
                let (w, h) = (*width as i32, *height as i32);
                let floats = if self.floats { Format::Rgba16F } else { Format::Rgba8 };
                gl.tex_storage_2d(target, 1, layout(floats, false).0, w, h);
                let (frame, depth) = (gl.create_framebuffer()?, gl.create_renderbuffer()?);
                gl.bind_renderbuffer(Gl::RENDERBUFFER, Some(&depth));
                gl.renderbuffer_storage(Gl::RENDERBUFFER, Gl::DEPTH_COMPONENT24, w, h);
                gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&frame));
                let color = Gl::COLOR_ATTACHMENT0;
                gl.framebuffer_texture_2d(Gl::FRAMEBUFFER, color, target, Some(&image.texture), 0);
                gl.framebuffer_renderbuffer(Gl::FRAMEBUFFER, Gl::DEPTH_ATTACHMENT, Gl::RENDERBUFFER, Some(&depth));
                gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
                gl.tex_parameteri(target, Gl::TEXTURE_MIN_FILTER, Gl::LINEAR as i32);
                image.frame = Some((frame, depth, w, h));
            }
            Source::Layers { width, height, layers, format, data } => {
                let (inner, outer, kind) = layout(*format, of.srgb);
                let (w, h, n) = (*width as i32, *height as i32, *layers as i32);
                let _ = gl.tex_image_3d_with_opt_array_buffer_view(
                    target,
                    0,
                    inner as i32,
                    w,
                    h,
                    n,
                    0,
                    outer,
                    kind,
                    Some(&numbers(*format, data)),
                );
            }
            Source::Cube(sides) => {
                for (i, side) in sides.iter().enumerate() {
                    image.waiting |= self.side(id, version, of, side, i as i32);
                }
            }
            flat => image.waiting = self.side(id, version, of, flat, -1),
        }
        if of.mips && !image.waiting && image.frame.is_none() {
            self.gl.generate_mipmap(target);
        }
        Some(image)
    }

    /// Fills one picture of the texture that is bound, and says whether it is still to come.
    fn side(&mut self, id: Id<Texture>, version: u32, of: &Texture, source: &Source, side: i32) -> bool {
        let place = if side < 0 { Gl::TEXTURE_2D } else { Gl::TEXTURE_CUBE_MAP_POSITIVE_X + side as u32 };
        match source {
            Source::Pixels { width, height, format, data } => {
                let (inner, outer, kind) = layout(*format, of.srgb);
                let (w, h) = (*width as i32, *height as i32);
                let _ = self.gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
                    place,
                    0,
                    inner as i32,
                    w,
                    h,
                    0,
                    outer,
                    kind,
                    Some(&numbers(*format, data)),
                );
                false
            }
            Source::Picture(picture) => {
                let (inner, outer, kind) = layout(Format::Rgba8, of.srgb);
                let (gl, canvas) = (&self.gl, &picture.0);
                gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, i32::from(of.flip));
                let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_html_canvas_element(
                    place,
                    0,
                    inner as i32,
                    canvas.width() as i32,
                    canvas.height() as i32,
                    0,
                    outer,
                    kind,
                    canvas,
                );
                gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, 0);
                false
            }
            Source::Url(url) => self.fetch(id, version, side, url, false, most(of, side)),
            Source::Encoded(bytes, kind) => {
                let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(&bytes[..]));
                let bag = web_sys::BlobPropertyBag::new();
                bag.set_type(kind);
                let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &bag);
                let url = blob.and_then(|blob| web_sys::Url::create_object_url_with_blob(&blob));
                url.is_ok_and(|url| self.fetch(id, version, side, &url, true, most(of, side)))
            }
            _ => false,
        }
    }

    fn fetch(&mut self, id: Id<Texture>, version: u32, side: i32, url: &str, ours: bool, how: Most) -> bool {
        let Ok(image) = HtmlImageElement::new() else { return false };
        image.set_cross_origin(Some("anonymous"));
        image.set_src(url);
        self.waiting += 1;
        let (arrived, url) = (self.arrived.clone(), url.to_owned());
        wasm_bindgen_futures::spawn_local(async move {
            let decoded = wasm_bindgen_futures::JsFuture::from(image.decode()).await.is_ok();
            if ours {
                let _ = web_sys::Url::revoke_object_url(&url);
            }
            let picture = match decoded {
                true => Some(match smaller(&image, how).await {
                    Some(small) => Decoded::Small(small),
                    None => Decoded::Image(image),
                }),
                false => None,
            };
            arrived.borrow_mut().push((id, version, side, picture));
        });
        true
    }

    /// Binds what a sampler reads, white where there is nothing.
    pub fn bind(&mut self, scene: &Scene, unit: i32, target: u32, id: Option<Id<Texture>>) {
        self.gl.active_texture(Gl::TEXTURE0 + unit as u32);
        let blank = match target {
            Gl::TEXTURE_CUBE_MAP => 1,
            Gl::TEXTURE_2D_ARRAY => 2,
            _ => 0,
        };
        let found = id.and_then(|id| self.image(scene, id)).filter(|image| image.target == target);
        let found = found.map(|image| image.texture.clone());
        self.gl.active_texture(Gl::TEXTURE0 + unit as u32);
        self.gl.bind_texture(target, Some(found.as_ref().unwrap_or(&self.white[blank])));
    }

    /// A program by its key, made when it is first asked for. None when a shader does not compile: that is said once,
    /// on the console.
    pub fn program(
        &mut self,
        key: &[u32],
        sources: impl FnOnce() -> (String, String, Vec<&'static str>),
    ) -> Option<usize> {
        if let Some(at) = self.programs.iter().position(|(had, _)| had == key) {
            return self.programs[at].1.is_some().then_some(at);
        }
        let (vertex, fragment, extra) = sources();
        let new = self.link(&vertex, &fragment, &extra);
        let there = new.is_some();
        self.programs.push((key.to_vec(), new));
        there.then_some(self.programs.len() - 1)
    }

    pub fn use_program(&self, at: usize) -> &Program {
        let program = self.programs[at].1.as_ref().expect("only those that compiled have a number");
        self.gl.use_program(Some(&program.program));
        program
    }
    pub fn known(&self, at: usize) -> &Program {
        self.programs[at].1.as_ref().expect("only those that compiled have a number")
    }

    fn link(&self, vertex: &str, fragment: &str, extra: &[&'static str]) -> Option<Program> {
        let gl = &self.gl;
        let program = gl.create_program()?;
        for (kind, text) in [(Gl::VERTEX_SHADER, vertex), (Gl::FRAGMENT_SHADER, fragment)] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(&shader, text);
            gl.compile_shader(&shader);
            gl.attach_shader(&program, &shader);
            if !gl.get_shader_parameter(&shader, Gl::COMPILE_STATUS).is_truthy() && !gl.is_context_lost() {
                complain(&gl.get_shader_info_log(&shader).unwrap_or_default(), text);
            }
            gl.delete_shader(Some(&shader));
        }
        for (i, name) in extra.iter().take(4).enumerate() {
            gl.bind_attrib_location(&program, 12 + i as u32, name);
        }
        gl.link_program(&program);
        if !gl.get_program_parameter(&program, Gl::LINK_STATUS).is_truthy() {
            if !gl.is_context_lost() {
                complain(&gl.get_program_info_log(&program).unwrap_or_default(), "");
            }
            return None;
        }
        gl.use_program(Some(&program));
        let block = gl.get_uniform_block_index(&program, "Frame");
        if block != Gl::INVALID_INDEX {
            gl.uniform_block_binding(&program, block, 0);
        }
        let (mut ours, mut theirs) = (vec![None; OURS.len()], Vec::new());
        let (mut samplers, mut unit) = (vec![None; SAMPLERS.len()], 0);
        let count = gl.get_program_parameter(&program, Gl::ACTIVE_UNIFORMS).as_f64().unwrap_or(0.0) as u32;
        for i in 0..count {
            let Some(info) = gl.get_active_uniform(&program, i) else { continue };
            let name = info.name();
            let name = name.split('[').next().unwrap_or_default();
            // None for those in the block.
            let Some(at) = gl.get_uniform_location(&program, name) else { continue };
            let target = match info.type_() {
                Gl::SAMPLER_CUBE => Some(Gl::TEXTURE_CUBE_MAP),
                Gl::SAMPLER_2D_ARRAY => Some(Gl::TEXTURE_2D_ARRAY),
                Gl::SAMPLER_2D | Gl::SAMPLER_2D_SHADOW => Some(Gl::TEXTURE_2D),
                _ => None,
            };
            let sampler = target.map(|target| {
                gl.uniform1i(Some(&at), unit);
                unit += 1;
                (unit - 1, target)
            });
            if let (Some((unit, _)), Some(ours)) = (sampler, SAMPLERS.iter().position(|had| *had == name)) {
                samplers[ours] = Some(unit);
            } else if let Some(place) = OURS.iter().position(|had| *had == name) {
                ours[place] = Some(at);
            } else {
                theirs.push((name.to_owned(), at, sampler));
            }
        }
        Some(Program { program, ours, theirs, samplers })
    }

    pub fn uniform(&mut self, scene: &Scene, at: &WebGlUniformLocation, sampler: Option<(i32, u32)>, value: &Value) {
        if let Some((unit, target)) = sampler {
            let id = if let Value::Tex(id) = value { Some(*id) } else { None };
            return self.bind(scene, unit, target, id);
        }
        let (gl, at) = (&self.gl, Some(at));
        match value {
            Value::F(v) => gl.uniform1f(at, *v),
            Value::I(v) => gl.uniform1i(at, *v),
            Value::V2(v) => gl.uniform2f(at, v.x, v.y),
            Value::V3(v) => gl.uniform3f(at, v.x, v.y, v.z),
            Value::V4(v) => gl.uniform4f(at, v.x, v.y, v.z, v.w),
            Value::M4(v) => self.matrix(at, v),
            Value::Fs(v) => gl.uniform1fv_with_f32_array(at, v),
            Value::V3s(v) => gl.uniform3fv_with_f32_array(at, bytemuck::cast_slice(v)),
            Value::V4s(v) => gl.uniform4fv_with_f32_array(at, bytemuck::cast_slice(v)),
            Value::Tex(_) => {}
        }
    }

    pub fn matrix(&self, at: Option<&WebGlUniformLocation>, m: &Mat4) {
        self.gl.uniform_matrix4fv_with_f32_array(at, false, &m.to_cols_array());
    }
}

fn drop_image(gl: &Gl, image: &Image) {
    gl.delete_texture(Some(&image.texture));
    if let Some((frame, depth, ..)) = &image.frame {
        gl.delete_framebuffer(Some(frame));
        gl.delete_renderbuffer(Some(depth));
    }
}

fn complain(log: &str, text: &str) {
    // The lines a message names, for `ERROR: 0:123:`.
    let near = log.split(':').nth(2).and_then(|line| line.trim().parse::<usize>().ok()).unwrap_or(1);
    let lines: Vec<&str> = text.lines().skip(near.saturating_sub(3)).take(5).collect();
    let said = format!("a shader does not compile: {log}\n{}", lines.join("\n"));
    let _ = js_sys::Reflect::get(&js_sys::global(), &"console".into())
        .and_then(|console| js_sys::Reflect::get(&console, &"error".into()))
        .and_then(|error| error.unchecked_into::<js_sys::Function>().call1(&wasm_bindgen::JsValue::NULL, &said.into()));
}

/// The pieces of a game's shader put into ours.
pub fn assemble(defines: &str, own: Option<&Shader>, depth: bool) -> (String, String) {
    const HEAD: &str = kit::shader!("head.glsl");
    const VERTEX: &str = kit::shader!("vertex.glsl");
    const TONE: &str = kit::shader!("tone.glsl");
    const START: &str = "#version 300 es\nprecision highp float;\nprecision highp int;\n";
    const LINKS: &str = "vec3 vWorld;\nIO vec3 vNormal;\nIO vec3 vTo;\nIO vec2 vUv;\nIO vec4 vColor;\nIO vec4 vTint;\nIO vec4 vData;\nIO float vDepth;\n";
    let own_defines = own.map_or(String::new(), |own| own.defines.iter().map(|d| format!("#define {d}\n")).collect());
    if let Some((vertex, fragment)) = own.and_then(|own| own.whole.as_ref()).filter(|_| !depth) {
        return (
            format!("{START}{defines}{own_defines}{HEAD}{VERTEX}{vertex}"),
            format!("{START}{defines}{own_defines}{HEAD}out vec4 outColor;\n{TONE}{fragment}"),
        );
    }
    let blank = Shader::default();
    let own = own.filter(|own| own.whole.is_none()).unwrap_or(&blank);
    let links = |io: &str| format!("{io} {}", LINKS.replace("IO", io));
    let vertex = kit::shader!("mesh.vert.glsl").replace("@VERTEX", &own.vertex).replace("@WORLD", &own.vertex_world);
    let body = if depth { kit::shader!("depth.frag.glsl") } else { kit::shader!("mesh.frag.glsl") };
    let fragment = body
        .replace("@HEAD", &own.fragment_head)
        .replace("@COLOR", &own.color)
        .replace("@NORMAL", &own.normal)
        .replace("@LIGHT", &own.light)
        .replace("@OUTPUT", &own.output)
        .replace("@FOGS", &if own.fog.is_empty() { String::new() } else { format!("{}\n#define OWN_FOG\n", own.fog) });
    let (io, head) = (links("out"), &own.vertex_head);
    (
        format!("{START}{defines}{own_defines}{HEAD}{VERTEX}{io}{head}\n{vertex}"),
        format!("{START}{defines}{own_defines}{HEAD}{}out vec4 outColor;\n{TONE}{fragment}", links("in")),
    )
}

/// Keeps the page from giving a lost context up for good.
pub fn keep_alive(canvas: &web_sys::HtmlCanvasElement) {
    let stay = Closure::<dyn FnMut(web_sys::Event)>::new(|event: web_sys::Event| event.prevent_default());
    let _ = canvas.add_event_listener_with_callback("webglcontextlost", stay.as_ref().unchecked_ref());
    stay.forget();
}
