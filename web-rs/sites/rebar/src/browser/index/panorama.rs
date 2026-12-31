//! `Panorama.tsx` and `motion/panorama-gl.ts`: the lit hall as one WebGL2 fragment shader over the still picture,
//! on the main thread. Its loop runs only for 20 seconds after load or input, while on screen.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use brand::{document, later, on, one, set_attr, window};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    Element, Event, HtmlCanvasElement, HtmlElement, ImageBitmap, KeyboardEvent, PointerEvent,
    WebGl2RenderingContext as Gl, WebGlUniformLocation,
};

use super::super::shell::{call, get, low_end, now, put, watcher};

const TEX_4K: &str = "/images/rebar-rutabaga/hall-4096.webp";
const TEX_2K: &str = "/images/rebar-rutabaga/hall-2048.webp";
/// Base exposure of the hall: the nine per cent of the copy.
const EXPOSURE: f32 = 0.62;
/// How long a burst of movement lasts before the loop rests, in ms.
const ACTIVE_MS: f64 = 20_000.0;
const DRIFT_RAD_PER_S: f64 = 0.6 * std::f64::consts::PI / 180.0;
const PITCH_LIMIT: f64 = 35.0 * std::f64::consts::PI / 180.0;
const FOV: f64 = 78.0 * std::f64::consts::PI / 180.0;
const START_YAW: f64 = -0.4;
const START_PITCH: f64 = 0.26;
/// Where the candle sits before any input, in clip space.
const CANDLE_REST: (f64, f64) = (0.34, -0.08);

const VERT: &str = "#version 300 es
void main(){ vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2); gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0); }";

const FRAG: &str = "#version 300 es
precision highp float;
uniform sampler2D uTex;
uniform vec2 uRes;
uniform vec2 uCandle;
uniform float uYaw, uPitch, uFov, uTime, uExposure;
out vec4 o;
float hash(vec2 p){ return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
float noise(float x){ float i = floor(x); float f = fract(x); return mix(hash(vec2(i, 1.0)), hash(vec2(i + 1.0, 1.0)), f * f * (3.0 - 2.0 * f)); }
vec3 rayAt(vec2 ndc){
  float t = tan(uFov * 0.5);
  vec3 d = normalize(vec3(ndc.x * t * uRes.x / uRes.y, ndc.y * t, -1.0));
  float cp = cos(uPitch), sp = sin(uPitch);
  d = vec3(d.x, d.y * cp - d.z * sp, d.y * sp + d.z * cp);
  float cy = cos(uYaw), sy = sin(uYaw);
  return vec3(d.x * cy + d.z * sy, d.y, -d.x * sy + d.z * cy);
}
void main(){
  vec2 ndc = gl_FragCoord.xy / uRes * 2.0 - 1.0;
  vec3 ray = rayAt(ndc);
  vec2 uv = vec2(atan(ray.x, -ray.z) / 6.2831853 + 0.5, 0.5 - asin(clamp(ray.y, -1.0, 1.0)) / 3.14159265);
  vec3 tex = texture(uTex, uv).rgb;
  float flick = 1.0 + 0.04 * (noise(uTime * 8.0) - 0.5) * 2.0;
  // a portrait frame sees a narrow slice of the hall, so the same pool would fill it: tighten it by 1/aspect so the candle stays a point of light
  float tight = 18.0 * max(1.0, 2.2 * uRes.y / uRes.x);
  float pool = pow(max(dot(ray, rayAt(uCandle)), 0.0), tight) * 0.9 * flick;
  vec3 light = vec3(uExposure) + pool * vec3(1.0, 0.66, 0.35) * 1.5;
  vec3 col = tex * light;
  col = col / (1.0 + col * 0.35);
  vec2 v = ndc * vec2(0.8, 1.0);
  col *= 1.0 - 0.38 * dot(v, v);
  col += (hash(gl_FragCoord.xy + fract(uTime) * 91.0) - 0.5) * 0.03;
  o = vec4(col, 1.0);
}";

struct Uniforms {
    res: Option<WebGlUniformLocation>,
    candle: Option<WebGlUniformLocation>,
    yaw: Option<WebGlUniformLocation>,
    pitch: Option<WebGlUniformLocation>,
    fov: Option<WebGlUniformLocation>,
    time: Option<WebGlUniformLocation>,
    exposure: Option<WebGlUniformLocation>,
}

struct Hall {
    frame: HtmlElement,
    canvas: HtmlCanvasElement,
    gl: Gl,
    at: Uniforms,
    dead: Cell<bool>,
    ready: Cell<bool>,
    yaw: Cell<f64>,
    pitch: Cell<f64>,
    candle: Cell<(f64, f64)>,
    touched: Cell<bool>,
    active_until: Cell<f64>,
    waiting: Cell<bool>,
    last: Cell<f64>,
    on_screen: Cell<bool>,
    drag: RefCell<Option<(f64, f64, i32)>>,
    since: f64,
}

impl Hall {
    fn size(&self) {
        let ratio = get(&window(), "devicePixelRatio").as_f64().filter(|r| *r > 0.0).unwrap_or(1.0).min(1.5);
        let rect = self.frame.get_bounding_client_rect();
        let w = (rect.width() * ratio).round().max(2.0) as u32;
        let h = (rect.height() * ratio).round().max(2.0) as u32;
        if self.canvas.width() != w || self.canvas.height() != h {
            self.canvas.set_width(w);
            self.canvas.set_height(h);
        }
    }

    fn draw(&self, at: f64) {
        if !self.ready.get() || self.dead.get() {
            return;
        }
        let (gl, u) = (&self.gl, &self.at);
        let (w, h) = (self.canvas.width(), self.canvas.height());
        let (cx, cy) = self.candle.get();
        gl.viewport(0, 0, w as i32, h as i32);
        gl.uniform2f(u.res.as_ref(), w as f32, h as f32);
        gl.uniform2f(u.candle.as_ref(), cx as f32, cy as f32);
        gl.uniform1f(u.yaw.as_ref(), self.yaw.get() as f32);
        gl.uniform1f(u.pitch.as_ref(), self.pitch.get() as f32);
        gl.uniform1f(u.fov.as_ref(), FOV as f32);
        gl.uniform1f(u.time.as_ref(), ((at - self.since) / 1000.0) as f32);
        gl.uniform1f(u.exposure.as_ref(), EXPOSURE);
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
    }

    fn running(&self) -> bool {
        !self.dead.get() && self.ready.get() && self.on_screen.get() && !document().hidden()
    }

    fn step(self: Rc<Self>, at: f64) {
        self.waiting.set(false);
        if !self.running() {
            return;
        }
        let dt = if self.last.get() > 0.0 { ((at - self.last.get()) / 1000.0).min(0.1) } else { 0.0 };
        self.last.set(at);
        if !self.touched.get() {
            self.yaw.set(self.yaw.get() + DRIFT_RAD_PER_S * dt);
        }
        self.draw(at);
        if at < self.active_until.get() {
            self.next();
        } else {
            self.last.set(0.0);
        }
    }

    fn next(self: &Rc<Self>) {
        if !self.waiting.replace(true) {
            let this = self.clone();
            brand::frame(move |at| this.step(at));
        }
    }

    fn wake(self: &Rc<Self>) {
        self.active_until.set(now() + ACTIVE_MS);
        if self.running() {
            self.next();
        }
    }

    fn clip(&self, event: &PointerEvent) -> (f64, f64) {
        let rect = self.frame.get_bounding_client_rect();
        (
            (f64::from(event.client_x()) - rect.left()) / rect.width() * 2.0 - 1.0,
            1.0 - (f64::from(event.client_y()) - rect.top()) / rect.height() * 2.0,
        )
    }

    fn moved(self: &Rc<Self>, event: &PointerEvent) {
        let drag = *self.drag.borrow();
        if event.pointer_type() == "touch" && drag.is_none() {
            return;
        }
        self.candle.set(self.clip(event));
        if let Some((x, y, id)) = drag
            && id == event.pointer_id()
        {
            let height = self.frame.get_bounding_client_rect().height();
            let (cx, cy) = (f64::from(event.client_x()), f64::from(event.client_y()));
            self.yaw.set(self.yaw.get() - (cx - x) / height * FOV);
            self.pitch.set((self.pitch.get() + (cy - y) / height * FOV).clamp(-PITCH_LIMIT, PITCH_LIMIT));
            *self.drag.borrow_mut() = Some((cx, cy, id));
            self.touched.set(true);
        }
        self.wake();
    }

    fn down(self: &Rc<Self>, event: &PointerEvent) {
        let control = event
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .and_then(|e| e.closest("a, button, input, select, textarea").ok().flatten());
        if event.button() != 0 || control.is_some() {
            return;
        }
        *self.drag.borrow_mut() = Some((f64::from(event.client_x()), f64::from(event.client_y()), event.pointer_id()));
        self.touched.set(true);
        self.candle.set(self.clip(event));
        set_attr(&self.frame, "data-dragging", Some("true"));
        self.wake();
    }

    fn up(&self) {
        *self.drag.borrow_mut() = None;
        set_attr(&self.frame, "data-dragging", None);
    }

    /// Arrow keys turn the view, Home puts it back.
    fn key(self: &Rc<Self>, event: &KeyboardEvent) {
        let step = 5.0_f64.to_radians();
        match event.key().as_str() {
            "ArrowLeft" => self.yaw.set(self.yaw.get() - step),
            "ArrowRight" => self.yaw.set(self.yaw.get() + step),
            "ArrowUp" => self.pitch.set((self.pitch.get() + step).min(PITCH_LIMIT)),
            "ArrowDown" => self.pitch.set((self.pitch.get() - step).max(-PITCH_LIMIT)),
            "Home" => {
                self.yaw.set(START_YAW);
                self.pitch.set(START_PITCH);
            }
            _ => return,
        }
        event.prevent_default();
        self.touched.set(true);
        self.candle.set((0.0, 0.0));
        self.wake();
    }

    fn lost(&self) {
        self.dead.set(true);
        self.canvas.remove();
        set_attr(&self.frame, "data-live", Some("false"));
    }
}

/// The program, its uniforms and the empty texture, bound.
fn program(gl: &Gl) -> Option<Uniforms> {
    let compile = |kind: u32, source: &str| {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(&shader, source);
        gl.compile_shader(&shader);
        gl.get_shader_parameter(&shader, Gl::COMPILE_STATUS).as_bool().unwrap_or(false).then_some(shader)
    };
    let program = gl.create_program()?;
    gl.attach_shader(&program, &compile(Gl::VERTEX_SHADER, VERT)?);
    gl.attach_shader(&program, &compile(Gl::FRAGMENT_SHADER, FRAG)?);
    gl.link_program(&program);
    if !gl.get_program_parameter(&program, Gl::LINK_STATUS).as_bool().unwrap_or(false) {
        return None;
    }
    gl.use_program(Some(&program));
    gl.bind_vertex_array(gl.create_vertex_array().as_ref());
    let texture = gl.create_texture()?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    for (name, value) in [
        (Gl::TEXTURE_MIN_FILTER, Gl::LINEAR),
        (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR),
        (Gl::TEXTURE_WRAP_S, Gl::REPEAT),
        (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
    ] {
        gl.tex_parameteri(Gl::TEXTURE_2D, name, value as i32);
    }
    let at = |name: &str| gl.get_uniform_location(&program, name);
    Some(Uniforms {
        res: at("uRes"),
        candle: at("uCandle"),
        yaw: at("uYaw"),
        pitch: at("uPitch"),
        fov: at("uFov"),
        time: at("uTime"),
        exposure: at("uExposure"),
    })
}

async fn promised(value: JsValue) -> Result<JsValue, JsValue> {
    JsFuture::from(js_sys::Promise::resolve(&value)).await
}

/// The picture is fetched and decoded off the main thread, then goes up in eight strips, one a task.
async fn upload(hall: &Hall, src: &str) -> Result<(), JsValue> {
    let gl = &hall.gl;
    let response = promised(call(&window(), "fetch", &[src.into()])).await?;
    let blob = promised(call(&response, "blob", &[])).await?;
    let options: JsValue = js_sys::Object::new().into();
    put(&options, "premultiplyAlpha", &"none".into());
    put(&options, "imageOrientation", &"none".into());
    let whole: ImageBitmap = promised(call(&window(), "createImageBitmap", &[blob, options])).await?.dyn_into()?;
    let (w, h) = (whole.width() as i32, whole.height() as i32);
    gl.tex_storage_2d(Gl::TEXTURE_2D, 1, Gl::RGBA8, w, h);
    let rows = (h + 7) / 8;
    let mut y = 0;
    while y < h && !hall.dead.get() {
        let height = rows.min(h - y);
        let options: JsValue = js_sys::Object::new().into();
        put(&options, "premultiplyAlpha", &"none".into());
        let cut = call(
            &window(),
            "createImageBitmap",
            &[whole.clone().into(), 0.into(), y.into(), w.into(), height.into(), options],
        );
        let strip: ImageBitmap = promised(cut).await?.dyn_into()?;
        gl.tex_sub_image_2d_with_i32_and_i32_and_u32_and_type_and_image_bitmap(
            Gl::TEXTURE_2D,
            0,
            0,
            y,
            w,
            height,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            &strip,
        )?;
        strip.close();
        let next = js_sys::Promise::new(&mut |done, _| {
            let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&done, 0);
        });
        JsFuture::from(next).await?;
        y += rows;
    }
    whole.close();
    Ok(())
}

pub fn attach() {
    if brand::still() || low_end() {
        return;
    }
    let (Some(host), Some(scene), Some(pool)) = (one(".ix-scene"), one(".rp-hall"), one(".rp-hall-pool")) else {
        return;
    };
    let Ok(frame) = document().create_element("div") else { return };
    let Ok(frame) = frame.dyn_into::<HtmlElement>() else { return };
    set_attr(&frame, "class", Some("rp-hall-live"));
    set_attr(&frame, "data-live", Some("false"));
    set_attr(&frame, "role", Some("img"));
    set_attr(&frame, "tabindex", Some("0"));
    set_attr(&frame, "aria-label", scene.get_attribute("data-hall-label").as_deref());
    let Some(canvas) = document().create_element("canvas").ok().and_then(|c| c.dyn_into::<HtmlCanvasElement>().ok())
    else {
        return;
    };
    set_attr(&canvas, "class", Some("rp-hall-canvas"));
    set_attr(&canvas, "aria-hidden", Some("true"));
    let ratio = get(&window(), "devicePixelRatio").as_f64().unwrap_or(1.0);
    let src = if ratio >= 3.0 { TEX_2K } else { TEX_4K };
    let _ = scene.insert_before(&frame, Some(&pool));

    let options: JsValue = js_sys::Object::new().into();
    put(&options, "antialias", &false.into());
    put(&options, "alpha", &false.into());
    put(&options, "powerPreference", &"low-power".into());
    let Some(gl) = canvas
        .get_context_with_context_options("webgl2", &options)
        .ok()
        .flatten()
        .and_then(|context| context.dyn_into::<Gl>().ok())
    else {
        return;
    };
    let Some(at) = program(&gl) else { return };
    let hall = Rc::new(Hall {
        frame,
        canvas,
        gl,
        at,
        dead: Cell::new(false),
        ready: Cell::new(false),
        yaw: Cell::new(START_YAW),
        pitch: Cell::new(START_PITCH),
        candle: Cell::new(CANDLE_REST),
        touched: Cell::new(false),
        active_until: Cell::new(now() + ACTIVE_MS),
        waiting: Cell::new(false),
        last: Cell::new(0.0),
        on_screen: Cell::new(true),
        drag: RefCell::new(None),
        since: now(),
    });

    let listen = |target: &web_sys::EventTarget, name: &str, run: fn(&Rc<Hall>, Event)| {
        let hall = hall.clone();
        on(target, name, move |event| run(&hall, event));
    };
    listen(&hall.canvas, "webglcontextlost", |hall, event| {
        event.prevent_default();
        hall.lost();
    });
    listen(&host, "pointermove", |hall, event| {
        if let Some(event) = event.dyn_ref::<PointerEvent>() {
            hall.moved(event);
        }
    });
    listen(&host, "pointerdown", |hall, event| {
        if let Some(event) = event.dyn_ref::<PointerEvent>() {
            hall.down(event);
        }
    });
    listen(&window(), "pointerup", |hall, _| hall.up());
    listen(&window(), "pointercancel", |hall, _| hall.up());
    listen(&hall.frame, "keydown", |hall, event| {
        if let Some(event) = event.dyn_ref::<KeyboardEvent>() {
            hall.key(event);
        }
    });
    listen(&document(), "visibilitychange", |hall, _| hall.wake());
    let seen = hall.clone();
    if let Some(io) = watcher("0px", move |_, yes| {
        seen.on_screen.set(yes);
        if yes {
            seen.wake();
        }
    }) {
        io.observe(&hall.frame);
    }
    let resized = hall.clone();
    let run = Closure::<dyn FnMut()>::new(move || {
        resized.size();
        resized.draw(now());
    });
    let constructor = get(&window(), "ResizeObserver");
    if let Ok(constructor) = constructor.dyn_into::<js_sys::Function>()
        && let Ok(observer) = js_sys::Reflect::construct(&constructor, &js_sys::Array::of1(run.as_ref()))
    {
        call(&observer, "observe", &[JsValue::from(hall.frame.clone())]);
        run.forget();
    }
    let _ = hall.frame.append_child(&hall.canvas);
    hall.size();

    spawn_local(async move {
        if upload(&hall, src).await.is_err() {
            hall.lost();
            return;
        }
        if hall.dead.get() {
            return;
        }
        hall.ready.set(true);
        hall.draw(now());
        // after a paint, so the canvas fades in over the still
        let live = hall.clone();
        later(0, move || {
            set_attr(&live.frame, "data-live", Some("true"));
            live.wake();
        });
    });
}
