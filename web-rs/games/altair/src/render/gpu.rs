//! The browser's side: the pictures, WebGL 2 (`webgl/`), the text bitmaps and the corridor's canvas.

use std::cell::RefCell;
use std::collections::HashMap;

use js_sys::Float32Array;
use kit::browser::Canvas;
use wasm_bindgen::{Clamped, JsCast};
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, HtmlImageElement, ImageData, WebGl2RenderingContext as Gl,
    WebGlProgram, WebGlShader, WebGlTexture, WebGlUniformLocation,
};

use super::Scene;
use super::batch::{Batch, FLOATS, WHITE};
use super::corridor::{Corridor, buffer_size_for};
use super::world::{self, Art, Frame, Label};
use crate::engine::data::SPRITES;
use crate::engine::multiplayer::snapshot_view::PlayerMarker;
use crate::engine::tile_generator::TileGenerator;
use crate::engine::types::GameWorld;

pub fn window_size() -> (f64, f64) {
    let window = kit::browser::window();
    let side =
        |v: Result<wasm_bindgen::JsValue, _>| v.ok().and_then(|v| v.as_f64()).filter(|v| *v > 0.0).unwrap_or(1.0);
    (side(window.inner_width()), side(window.inner_height()))
}

struct Images {
    /// By their place in `SPRITES.sheets`.
    all: Vec<Option<HtmlImageElement>>,
    since: f64,
}

thread_local! {
    static IMAGES: RefCell<Option<Images>> = const { RefCell::new(None) };
}

/// The pictures, asked for on the first use.
fn images<R>(with: impl FnOnce(&Images) -> R) -> R {
    IMAGES.with_borrow_mut(|images| {
        let images = images.get_or_insert_with(|| {
            let load = |src: &str| {
                let image = HtmlImageElement::new().ok()?;
                image.set_cross_origin(Some("anonymous"));
                image.set_src(src);
                Some(image)
            };
            Images { all: SPRITES.sheets.iter().map(|s| load(&s.src)).collect(), since: kit::browser::now() }
        });
        with(images)
    })
}

pub fn loading() -> (usize, usize) {
    images(|images| {
        let total = images.all.len();
        // A request that never ends must not hold the run up.
        if kit::browser::now() - images.since > 20_000.0 {
            return (total, total);
        }
        (images.all.iter().filter(|i| i.as_ref().is_none_or(HtmlImageElement::complete)).count(), total)
    })
}

/// A picture that has arrived whole.
fn arrived(sheet: usize) -> Option<HtmlImageElement> {
    images(|images| images.all.get(sheet)?.clone()).filter(|i| i.complete() && i.natural_width() > 0)
}

struct Arrived;

impl Art for Arrived {
    fn size(&self, sheet: usize) -> Option<(f64, f64)> {
        arrived(sheet).map(|i| (f64::from(i.natural_width()), f64::from(i.natural_height())))
    }
}

const VERTEX: &str = "
attribute vec2 aPos; attribute vec2 aUV; attribute vec4 aColor;
uniform vec2 uSize;
varying vec2 vUV; varying vec4 vColor;
void main() {
  vUV = aUV; vColor = aColor;
  gl_Position = vec4(aPos.x / uSize.x * 2.0 - 1.0, 1.0 - aPos.y / uSize.y * 2.0, 0.0, 1.0);
}";

const FRAGMENT: &str = "
precision mediump float;
varying vec2 vUV; varying vec4 vColor;
uniform sampler2D uTex;
void main() { gl_FragColor = texture2D(uTex, vUV) * vColor; }";

/// A line of text as a texture: its size in world pixels, and where the baseline or middle lies in it.
struct Written {
    tex: WebGlTexture,
    w: f64,
    h: f64,
    anchor: f64,
}

struct Webgl {
    element: HtmlCanvasElement,
    gl: Gl,
    size: Option<WebGlUniformLocation>,
    white: WebGlTexture,
    sheets: Vec<Option<WebGlTexture>>,
    written: HashMap<String, Written>,
    frame: Frame,
    label: Batch,
}

/// The corridor's small picture and the canvas it goes through.
struct Menu {
    scene: Corridor,
    small: HtmlCanvasElement,
    bytes: Vec<u8>,
    since: f64,
    last: f64,
    pointer: (f64, f64),
}

#[derive(Default)]
pub struct Gpu {
    webgl: Option<Webgl>,
    failed: bool,
    menu: Option<Menu>,
}

impl Gpu {
    pub fn lost(&self) -> bool {
        self.failed || self.webgl.as_ref().is_some_and(|w| w.gl.is_context_lost())
    }
}

fn new_canvas() -> Option<(HtmlCanvasElement, CanvasRenderingContext2d)> {
    let canvas: HtmlCanvasElement = kit::browser::document().create_element("canvas").ok()?.dyn_into().ok()?;
    let context = canvas.get_context("2d").ok()??.dyn_into().ok()?;
    Some((canvas, context))
}

fn shader(gl: &Gl, kind: u32, source: &str) -> Option<WebGlShader> {
    let shader = gl.create_shader(kind)?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);
    Some(shader)
}

fn program(gl: &Gl) -> Option<WebGlProgram> {
    let program = gl.create_program()?;
    gl.attach_shader(&program, &shader(gl, Gl::VERTEX_SHADER, VERTEX)?);
    gl.attach_shader(&program, &shader(gl, Gl::FRAGMENT_SHADER, FRAGMENT)?);
    for (at, name) in ["aPos", "aUV", "aColor"].into_iter().enumerate() {
        gl.bind_attrib_location(&program, at as u32, name);
    }
    gl.link_program(&program);
    gl.get_program_parameter(&program, Gl::LINK_STATUS).as_bool()?.then_some(program)
}

/// A new texture, bound, with hard pixels and no bleeding.
fn texture(gl: &Gl) -> Option<WebGlTexture> {
    let texture = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    for (name, value) in [
        (Gl::TEXTURE_MIN_FILTER, Gl::NEAREST),
        (Gl::TEXTURE_MAG_FILTER, Gl::NEAREST),
        (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
        (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
    ] {
        gl.tex_parameteri(Gl::TEXTURE_2D, name, value as i32);
    }
    Some(texture)
}

impl Webgl {
    fn new(canvas: &Canvas) -> Option<Self> {
        let options = [("alpha", true), ("premultipliedAlpha", true), ("antialias", false), ("desynchronized", true)];
        let gl: Gl = canvas.gl(&options)?.dyn_into().ok()?;
        let program = program(&gl)?;
        gl.use_program(Some(&program));
        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA);
        let buffer = gl.create_buffer()?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer));
        let stride = (FLOATS * 4) as i32;
        for (at, (count, offset)) in [(2, 0), (2, 8), (4, 16)].into_iter().enumerate() {
            gl.enable_vertex_attrib_array(at as u32);
            gl.vertex_attrib_pointer_with_i32(at as u32, count, Gl::FLOAT, false, stride, offset);
        }
        gl.pixel_storei(Gl::UNPACK_PREMULTIPLY_ALPHA_WEBGL, 1);
        let white = texture(&gl)?;
        gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            Gl::TEXTURE_2D,
            0,
            Gl::RGBA as i32,
            1,
            1,
            0,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            Some(&[255; 4]),
        )
        .ok()?;
        Some(Self {
            element: canvas.element.clone(),
            size: gl.get_uniform_location(&program, "uSize"),
            gl,
            white,
            sheets: vec![None; SPRITES.sheets.len()],
            written: HashMap::new(),
            frame: Frame::default(),
            label: Batch::default(),
        })
    }

    /// Uploads the sheets the frame uses for the first time.
    fn upload(&mut self) {
        let gl = &self.gl;
        for run in &self.frame.batch.runs {
            let Some(at) = (run.tex as usize).checked_sub(1) else { continue };
            if self.sheets[at].is_none()
                && let Some(image) = arrived(at)
                && let Some(tex) = texture(gl)
                && gl
                    .tex_image_2d_with_u32_and_u32_and_html_image_element(
                        Gl::TEXTURE_2D,
                        0,
                        Gl::RGBA as i32,
                        Gl::RGBA,
                        Gl::UNSIGNED_BYTE,
                        &image,
                    )
                    .is_ok()
            {
                self.sheets[at] = Some(tex);
            }
        }
    }

    fn triangles(&self, batch: &Batch, only: Option<&WebGlTexture>) {
        if batch.verts.is_empty() {
            return;
        }
        let gl = &self.gl;
        let data = Float32Array::from(batch.verts.as_slice());
        gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &data, Gl::STREAM_DRAW);
        for run in &batch.runs {
            let tex = only.or_else(|| match run.tex {
                WHITE => Some(&self.white),
                sheet => self.sheets.get(sheet as usize - 1)?.as_ref(),
            });
            if let Some(tex) = tex {
                gl.bind_texture(Gl::TEXTURE_2D, Some(tex));
                gl.draw_arrays(Gl::TRIANGLES, run.first as i32, run.count as i32);
            }
        }
    }

    /// The text as a bitmap of `k` pixels for one of the world.
    fn write(&self, label: &Label, k: f64) -> Option<Written> {
        let (canvas, context) = new_canvas()?;
        let weight = if label.plain { "" } else { "bold " };
        let font = format!("{weight}{}px monospace", label.size);
        context.set_font(&font);
        let size = f64::from(label.size);
        let pad = 3.0;
        let w = context.measure_text(&label.text).ok()?.width().ceil() + 2.0 * pad;
        let h = (size * 1.5).ceil() + 2.0 * pad;
        canvas.set_width((w * k).ceil() as u32);
        canvas.set_height((h * k).ceil() as u32);
        // Sizing a canvas forgets its settings.
        context.scale(k, k).ok()?;
        context.set_font(&font);
        context.set_text_baseline(if label.middle { "middle" } else { "alphabetic" });
        let anchor = if label.middle { h / 2.0 } else { pad + size };
        if let Some(outline) = label.outline {
            context.set_line_width(3.0);
            context.set_stroke_style_str(outline);
            context.stroke_text(&label.text, pad, anchor).ok()?;
        }
        context.set_fill_style_str(&label.color);
        context.fill_text(&label.text, pad, anchor).ok()?;
        let tex = texture(&self.gl)?;
        self.gl
            .tex_image_2d_with_u32_and_u32_and_html_canvas_element(
                Gl::TEXTURE_2D,
                0,
                Gl::RGBA as i32,
                Gl::RGBA,
                Gl::UNSIGNED_BYTE,
                &canvas,
            )
            .ok()?;
        Some(Written { tex, w: f64::from(canvas.width()) / k, h: f64::from(canvas.height()) / k, anchor })
    }

    fn labels(&mut self, labels: &[Label], k: f64) {
        for label in labels {
            let key = format!(
                "{}{}{}{}{}{}|{}",
                label.size,
                u8::from(label.plain),
                u8::from(label.middle),
                label.outline.unwrap_or_default(),
                label.color,
                (k * 100.0) as u32,
                label.text,
            );
            if !self.written.contains_key(&key) {
                if self.written.len() >= 256 {
                    for (_, old) in self.written.drain() {
                        self.gl.delete_texture(Some(&old.tex));
                    }
                }
                let Some(written) = self.write(label, k) else { continue };
                self.written.insert(key.clone(), written);
            }
            let Some(written) = self.written.get(&key) else { continue };
            // Centred on `x`, on whole pixels of the canvas.
            let snap = |v: f64| (v * k).round() / k;
            let (x, y) = (snap(label.x - written.w / 2.0), snap(label.y - written.anchor));
            self.label.clear();
            let alpha = label.alpha as f32;
            self.label.quad(WHITE, x, y, written.w, written.h, [0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 1.0, alpha]);
            self.triangles(&self.label, Some(&written.tex));
        }
    }

    /// Draws `self.frame`, whose `width` by `height` world pixels fill the canvas.
    fn show(&mut self, width: f64, height: f64) {
        let pixels = (self.element.width(), self.element.height());
        let gl = &self.gl;
        gl.viewport(0, 0, pixels.0 as i32, pixels.1 as i32);
        gl.clear_color(0.067, 0.067, 0.067, 1.0);
        gl.clear(Gl::COLOR_BUFFER_BIT);
        gl.uniform2f(self.size.as_ref(), width as f32, height as f32);
        self.upload();
        let frame = std::mem::take(&mut self.frame);
        let k = (f64::from(pixels.0) / width).clamp(0.5, 3.0);
        self.triangles(&frame.batch, None);
        self.labels(&frame.labels, k);
        self.triangles(&frame.over, None);
        self.labels(&frame.over_labels, k);
        // Kept for its room.
        self.frame = frame;
    }
}

impl Scene {
    /// `renderFrame` of `world` on the run's canvas. Co-op passes the players' markers; solo, `&[]`.
    pub fn draw_game(&mut self, canvas: &Canvas, world: &GameWorld, tiles: &TileGenerator, players: &[PlayerMarker]) {
        let camera = &world.camera;
        if camera.width < 1.0 || camera.height < 1.0 {
            return;
        }
        if self.gpu.webgl.as_ref().is_none_or(|w| w.element != canvas.element) {
            self.gpu.webgl = Webgl::new(canvas);
            self.gpu.failed = self.gpu.webgl.is_none();
        }
        let Some(webgl) = &mut self.gpu.webgl else { return };
        world::draw(&mut webgl.frame, &mut self.state, &Arrived, world, tiles, players);
        webgl.show(camera.width, camera.height);
    }

    /// One frame of the corridor on the menu's canvas, at most 30 a second. `pointer` is the finger or mouse from
    /// the canvas's corner in CSS pixels (`Hands::at`).
    pub fn draw_menu_backdrop(&mut self, canvas: &Canvas, pointer: Option<(f64, f64)>) {
        let now = kit::browser::now();
        let (w, h) = buffer_size_for(canvas.width, canvas.height);
        if self.gpu.menu.as_ref().is_none_or(|m| (m.scene.width, m.scene.height) != (w, h)) {
            let Some((small, _)) = new_canvas() else { return };
            small.set_width(w as u32);
            small.set_height(h as u32);
            let since = self.gpu.menu.as_ref().map_or(now, |m| m.since);
            self.gpu.menu = Some(Menu {
                scene: Corridor::new(w, h),
                small,
                bytes: Vec::new(),
                since,
                last: f64::NEG_INFINITY,
                pointer: (0.0, 0.0),
            });
        }
        let Some(menu) = &mut self.gpu.menu else { return };
        // A canvas that was not touched still shows the last picture.
        if !canvas.fresh && now - menu.last < 1000.0 / 30.0 - 1.0 {
            return;
        }
        menu.last = now;
        let to = pointer.map_or((0.0, 0.0), |(x, y)| {
            let side = |v: f64, of: f64| (v / of.max(1.0) * 2.0 - 1.0).clamp(-1.0, 1.0);
            (side(x, canvas.width), side(y, canvas.height))
        });
        menu.pointer.0 += (to.0 - menu.pointer.0) * 0.06;
        menu.pointer.1 += (to.1 - menu.pointer.1) * 0.06;
        menu.scene.render((now - menu.since).max(0.0) / 1000.0, menu.pointer.0, menu.pointer.1);
        menu.bytes.clear();
        menu.bytes.extend(menu.scene.buf.iter().flat_map(|c| c.to_le_bytes()));
        let Ok(image) = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&menu.bytes), w as u32, h as u32) else {
            return;
        };
        let small = menu.small.get_context("2d").ok().flatten();
        let Some(small) = small.and_then(|c| c.dyn_into::<CanvasRenderingContext2d>().ok()) else { return };
        let Some(context) = canvas.flat() else { return };
        context.set_image_smoothing_enabled(false);
        if small.put_image_data(&image, 0.0, 0.0).is_ok() {
            let _ = context.draw_image_with_html_canvas_element_and_dw_and_dh(
                &menu.small,
                0.0,
                0.0,
                canvas.width,
                canvas.height,
            );
        }
    }
}
