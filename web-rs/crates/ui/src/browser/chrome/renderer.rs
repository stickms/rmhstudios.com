//! The WebGL side (`lib/chrome/renderer.ts`).

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    CanvasRenderingContext2d, Element, Event, HtmlCanvasElement, HtmlElement, WebGlProgram,
    WebGlRenderingContext as Gl, WebGlTexture, WebGlUniformLocation,
};

use super::shaders;

const MAX_DPR: f64 = 2.0;

/// A ball that is a body: its owner mutates this and asks for a frame; the renderer only reads it.
pub struct Ball {
    /// Body to view rotation, row-major.
    pub rot: [f32; 9],
    /// Up to three ripples: view-space direction and age in seconds (negative: none).
    pub ripples: [f32; 12],
    /// The dough field (RGBA float, `field_size` squared), and a version that changes when it does.
    pub field: Vec<f32>,
    pub field_size: i32,
    pub version: u32,
    /// True while the field is deformed.
    pub soft: bool,
    /// Grid (0 docked, 1 open), destination-dot strength, graticule strength.
    pub dots: [f32; 3],
    /// The destinations as body-space directions, and how many are set.
    pub pins: [f32; 72],
    pub pin_count: f32,
    /// How far the canvas hangs outside the disc, as a fraction of its diameter.
    pub bleed: f64,
    /// Twelve colours and tones (`browser::globe::palette`).
    pub palette: [f32; 36],
}

const UNIFORMS: [&str; 11] =
    ["u_viewport", "u_dpr", "u_hs", "u_field", "u_soft", "u_rot", "u_rip", "u_dots", "u_pin", "u_pins", "u_pal"];
const VIEWPORT: usize = 0;
const DPR: usize = 1;
const HS: usize = 2;
const FIELD: usize = 3;
const SOFT: usize = 4;
const ROT: usize = 5;
const RIP: usize = 6;
const DOTS: usize = 7;
const PIN: usize = 8;
const PINS: usize = 9;
const PAL: usize = 10;

pub(super) struct Program {
    pub(super) program: WebGlProgram,
    uniforms: [Option<WebGlUniformLocation>; UNIFORMS.len()],
}

impl Program {
    fn at(&self, uniform: usize) -> Option<&WebGlUniformLocation> {
        self.uniforms[uniform].as_ref()
    }
}

struct Entry {
    el: Element,
    canvas: HtmlCanvasElement,
    ctx: CanvasRenderingContext2d,
    ball: Option<Rc<RefCell<Ball>>>,
    /// The field version last uploaded for this ball.
    uploaded: Option<u32>,
}

pub struct Renderer {
    gl: Gl,
    canvas: HtmlCanvasElement,
    body: Option<Program>,
    field: Option<WebGlTexture>,
    entries: Vec<Entry>,
    pending: Vec<(Element, Rc<RefCell<Ball>>)>,
    lost: bool,
}

fn compile(gl: &Gl, kind: u32, source: &str) -> Option<web_sys::WebGlShader> {
    let shader = gl.create_shader(kind)?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);
    gl.get_shader_parameter(&shader, Gl::COMPILE_STATUS).is_truthy().then_some(shader)
}

pub(super) fn link(gl: &Gl, fragment: &str) -> Option<Program> {
    let vertex = compile(gl, Gl::VERTEX_SHADER, shaders::VERTEX)?;
    let fragment = compile(gl, Gl::FRAGMENT_SHADER, fragment)?;
    let program = gl.create_program()?;
    gl.attach_shader(&program, &vertex);
    gl.attach_shader(&program, &fragment);
    gl.bind_attrib_location(&program, 0, "a_pos");
    gl.link_program(&program);
    if !gl.get_program_parameter(&program, Gl::LINK_STATUS).is_truthy() {
        return None;
    }
    gl.use_program(Some(&program));
    let uniforms = UNIFORMS.map(|name| gl.get_uniform_location(&program, name));
    Some(Program { program, uniforms })
}

/// A texture on `unit` that clamps and filters linearly.
pub(super) fn texture(gl: &Gl, unit: u32) -> Option<WebGlTexture> {
    let texture = gl.create_texture();
    gl.active_texture(unit);
    gl.bind_texture(Gl::TEXTURE_2D, texture.as_ref());
    for (name, value) in [
        (Gl::TEXTURE_MIN_FILTER, Gl::LINEAR),
        (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR),
        (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
        (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
    ] {
        gl.tex_parameteri(Gl::TEXTURE_2D, name, value as i32);
    }
    gl.active_texture(Gl::TEXTURE0);
    texture
}

pub(super) fn listen(target: &web_sys::EventTarget, kind: &str, then: impl FnMut(Event) + 'static) {
    // The listeners last as long as the page.
    let then: Box<dyn FnMut(Event)> = Box::new(then);
    let then = Closure::wrap(then);
    let _ = target.add_event_listener_with_callback(kind, then.as_ref().unchecked_ref());
    then.forget();
}

/// The one quad every element is drawn on.
fn quad(gl: &Gl) {
    let buffer = gl.create_buffer();
    gl.bind_buffer(Gl::ARRAY_BUFFER, buffer.as_ref());
    let corners = js_sys::Float32Array::from([-1.0_f32, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0].as_slice());
    gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &corners, Gl::STATIC_DRAW);
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_with_i32(0, 2, Gl::FLOAT, false, 0, 0);
    gl.disable(Gl::DEPTH_TEST);
    gl.disable(Gl::BLEND);
}

impl Renderer {
    pub fn new() -> Option<Self> {
        let canvas: HtmlCanvasElement = document().create_element("canvas").ok()?.unchecked_into();
        let options = js_sys::Object::new();
        for (name, value) in [("alpha", true), ("premultipliedAlpha", true), ("antialias", false)] {
            let _ = js_sys::Reflect::set(&options, &name.into(), &JsValue::from_bool(value));
        }
        // Without WebGL the element's own first paint is the whole design.
        let gl: Gl = canvas.get_context_with_context_options("webgl", &options).ok()??.unchecked_into();
        quad(&gl);
        // A lost context hides the copies, so the first paint shows, until it is restored.
        listen(&canvas, "webglcontextlost", |e| {
            e.prevent_default();
            super::RENDERER.with_borrow_mut(|r| {
                if let Some(r) = r {
                    r.lost = true;
                    r.show(false);
                }
            });
        });
        listen(&canvas, "webglcontextrestored", |_| {
            super::RENDERER.with_borrow_mut(|r| {
                if let Some(r) = r {
                    r.restore();
                }
            });
            super::draw();
        });
        listen(&window(), "resize", |_| super::draw());
        Some(Self { gl, canvas, body: None, field: None, entries: Vec::new(), pending: Vec::new(), lost: false })
    }

    pub fn alive(&self) -> bool {
        !self.lost
    }

    fn show(&self, shown: bool) {
        for entry in &self.entries {
            let style = HtmlElement::style(&entry.canvas);
            let _ = if shown {
                style.remove_property("display")
            } else {
                style.set_property("display", "none").map(|()| String::new())
            };
        }
    }

    fn restore(&mut self) {
        self.lost = false;
        quad(&self.gl);
        self.body = None;
        self.field = None;
        for entry in &mut self.entries {
            entry.uploaded = None;
        }
        self.show(true);
    }

    /// The body program and its field texture, built on first use and again after a restore. None without float
    /// textures, or if it does not link.
    fn build_body(&mut self) -> bool {
        if self.body.is_none() {
            let float = |name| self.gl.get_extension(name).ok().flatten().is_some();
            if !float("OES_texture_float") || !float("OES_texture_float_linear") {
                return false;
            }
            let Some(body) = link(&self.gl, shaders::BALL) else { return false };
            self.gl.uniform1i(body.at(FIELD), 1);
            self.field = texture(&self.gl, Gl::TEXTURE1);
            self.body = Some(body);
        }
        true
    }

    pub fn attach_ball(&mut self, el: &Element, ball: Rc<RefCell<Ball>>) -> bool {
        let able = self.build_body();
        if able {
            self.pending.push((el.clone(), ball));
        }
        able
    }

    /// Gives new chrome elements a canvas, forgets removed ones, and hands waiting balls to theirs.
    fn sync(&mut self) {
        let Ok(found) = document().query_selector_all("[data-chrome]") else { return };
        self.entries.retain(|e| {
            let keep = e.el.is_connected();
            if !keep {
                e.canvas.remove();
            }
            keep
        });
        for i in 0..found.length() {
            let Some(el) = found.get(i).map(JsCast::unchecked_into::<Element>) else { continue };
            if self.entries.iter().any(|e| e.el == el) {
                continue;
            }
            let Ok(canvas) = document().create_element("canvas").map(JsCast::unchecked_into::<HtmlCanvasElement>)
            else {
                continue;
            };
            let _ = canvas.set_attribute("aria-hidden", "true");
            let _ = canvas.set_attribute("data-chrome-canvas", "");
            let style = HtmlElement::style(&canvas);
            style.set_css_text(
                "position:absolute;inset:0;width:100%;height:100%;pointer-events:none;border-radius:inherit",
            );
            let Ok(Some(ctx)) = canvas.get_context("2d") else { continue };
            let _ = el.append_child(&canvas);
            self.entries.push(Entry { el, canvas, ctx: ctx.unchecked_into(), ball: None, uploaded: None });
        }
        for (el, ball) in self.pending.drain(..) {
            let Some(entry) = self.entries.iter_mut().find(|e| e.el == el) else { continue };
            let bleed = ball.borrow().bleed;
            let over = percent(-bleed * 100.0);
            let size = percent((1.0 + 2.0 * bleed) * 100.0);
            let style = HtmlElement::style(&entry.canvas);
            for (name, value) in [("inset", &over), ("width", &size), ("height", &size)] {
                let _ = style.set_property(name, value);
            }
            let _ = style.set_property("border-radius", "0");
            entry.ball = Some(ball);
            entry.uploaded = None;
        }
    }

    /// One frame.
    pub fn draw(&mut self) {
        if self.lost {
            return;
        }
        self.sync();
        if self.entries.is_empty() {
            return;
        }
        if self.entries.iter().any(|e| e.ball.is_some()) {
            self.build_body();
        }

        let window = window();
        let dpr_cap = window.device_pixel_ratio().clamp(0.1, MAX_DPR);
        let px = |v: Result<JsValue, JsValue>| v.ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
        let (view_w, view_h) = (px(window.inner_width()), px(window.inner_height()));
        let gl = &self.gl;
        for entry in &mut self.entries {
            let Some((ball, body)) = entry.ball.as_ref().zip(self.body.as_ref()) else { continue };
            let rect = entry.el.get_bounding_client_rect();
            let (width, height) = (rect.width(), rect.height());
            if width < 1.0 || height < 1.0 {
                continue;
            }
            if rect.bottom() < 0.0 || rect.top() > view_h || rect.right() < 0.0 || rect.left() > view_w {
                continue;
            }
            // The backing size is the element's CSS size, or the largest it declares (a globe scaled up when open).
            let declared = entry.el.get_attribute("data-chrome-max").and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
            let over = 1.0 + 2.0 * ball.borrow().bleed;
            let w = (width.max(f64::from(declared)) * dpr_cap * over).round().max(1.0);
            let h = (w * height / width).round().max(1.0);
            let (w, h) = (w as u32, h as u32);
            if entry.canvas.width() != w || entry.canvas.height() != h {
                entry.canvas.set_width(w);
                entry.canvas.set_height(h);
            }
            if self.canvas.width() < w {
                self.canvas.set_width(w);
            }
            if self.canvas.height() < h {
                self.canvas.set_height(h);
            }
            let tall = self.canvas.height() as i32;

            gl.use_program(Some(&body.program));
            let ball = ball.borrow();
            gl.active_texture(Gl::TEXTURE1);
            gl.bind_texture(Gl::TEXTURE_2D, self.field.as_ref());
            if entry.uploaded != Some(ball.version) {
                let data = js_sys::Float32Array::from(ball.field.as_slice());
                let size = ball.field_size;
                let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
                    Gl::TEXTURE_2D,
                    0,
                    Gl::RGBA as i32,
                    size,
                    size,
                    0,
                    Gl::RGBA,
                    Gl::FLOAT,
                    Some(&data),
                );
                entry.uploaded = Some(ball.version);
            }
            gl.active_texture(Gl::TEXTURE0);
            gl.uniform1f(body.at(SOFT), f32::from(ball.soft));
            gl.uniform_matrix3fv_with_f32_array(body.at(ROT), false, &ball.rot);
            gl.uniform4fv_with_f32_array(body.at(RIP), &ball.ripples);
            gl.uniform3fv_with_f32_array(body.at(DOTS), &ball.dots);
            gl.uniform3fv_with_f32_array(body.at(PIN), &ball.pins);
            gl.uniform1f(body.at(PINS), ball.pin_count);
            gl.uniform3fv_with_f32_array(body.at(PAL), &ball.palette);
            if !entry.el.has_attribute("data-chrome-live") {
                let _ = entry.el.set_attribute("data-chrome-live", "");
            }

            gl.viewport(0, tall - h as i32, w as i32, h as i32);
            gl.enable(Gl::SCISSOR_TEST);
            gl.scissor(0, tall - h as i32, w as i32, h as i32);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(Gl::COLOR_BUFFER_BIT);
            // gl_FragCoord.y counts from the canvas bottom.
            gl.uniform2f(body.at(VIEWPORT), w as f32, tall as f32);
            gl.uniform1f(body.at(DPR), (f64::from(w) / (width * over)) as f32);
            gl.uniform2f(body.at(HS), (width / 2.0) as f32, (height / 2.0) as f32);
            gl.draw_arrays(Gl::TRIANGLE_STRIP, 0, 4);

            let (w, h) = (f64::from(w), f64::from(h));
            entry.ctx.clear_rect(0.0, 0.0, w, h);
            let _ = entry.ctx.draw_image_with_html_canvas_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
                &self.canvas,
                0.0,
                0.0,
                w,
                h,
                0.0,
                0.0,
                w,
                h,
            );
        }
    }
}

/// A CSS percentage, without the float formatting code.
fn percent(value: f64) -> String {
    let mut out = crate::browser::globe::fixed(value, 2);
    out.push('%');
    out
}
