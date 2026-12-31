//! The figure drawn in WebGL: the glass and cage of `lib/render/glass-cage.ts`, the layers, springs, ripple and camera
//! of `components/rmhfashion/fashion-scene.ts`.

use std::f64::consts::{PI, TAU};

use brand::{still, window};
use wasm_bindgen::JsCast;
use web_sys::{
    CanvasRenderingContext2d, Element, HtmlCanvasElement, WebGlBuffer, WebGlContextAttributes, WebGlProgram,
    WebGlRenderingContext as Gl, WebGlShader, WebGlUniformLocation,
};

use super::geometry::{self, V3, add, cross, dot, scale, sub, unit};
use crate::data::{Outfit, SWATCHES};

/* ── framing (`lib/fashion/framing.ts`) ── */

const FOV: f64 = 26.0;
const FIT: f64 = 0.86;
/// The tallest a figure can be, so the camera does not move when the height does.
const FRAME_HEIGHT: f64 = 2.1;

/// Where a figure of `height` metres stands in the stage, as fractions of its height from the top: crown and floor.
pub fn figure_span(height: f64) -> (f64, f64) {
    let visible = 2.0 * FRAME_HEIGHT * 0.52 / FIT;
    let top = FRAME_HEIGHT * 0.48 + visible / 2.0;
    ((top - height) / visible, top / visible)
}

const HOME_AZIMUTH: f64 = -0.62;
const HOME_ELEVATION: f64 = 0.06;
const ELEVATION_MIN: f64 = -0.24;
const ELEVATION_MAX: f64 = 0.62;
const AZIMUTH_PER_PX: f64 = 0.0075;
const ELEVATION_PER_PX: f64 = 0.005;
const SETTLE_REST: f64 = 0.004;
const SETTLE_VEL_REST: f64 = 0.02;
const MAX_RIPPLES: usize = 3;
const WOBBLE_RAD: f64 = 0.09;
const WOBBLE_REST: f64 = 0.0006;
const RIPPLE_SPEED: f64 = 3.4;
const RIPPLE_WIDTH: f64 = 0.34;
const RIPPLE_AMPLITUDE: f64 = 0.055;
const RIPPLE_LIFE: f64 = 1.15;
/// `.fast` deceleration, as the distance a px/ms of it still travels.
const COAST: f64 = 0.99 / (1.0 - 0.99);

/* ── springs ── */

struct Spring {
    omega: f64,
    zeta: f64,
}

/// `spring(duration, bounce)`, both of these under-damped.
const SETTLE: Spring = Spring { omega: TAU / 0.62, zeta: 1.0 - 0.1 };
const WOBBLE: Spring = Spring { omega: TAU / 0.62, zeta: 1.0 - 0.36 };

impl Spring {
    fn damped(&self) -> f64 {
        self.omega * (1.0 - self.zeta * self.zeta).max(0.01).sqrt()
    }

    /// The exact solution after `dt` seconds: value and velocity.
    fn step(&self, value: f64, velocity: f64, target: f64, dt: f64) -> (f64, f64) {
        if dt <= 0.0 {
            return (value, velocity);
        }
        let t = dt.min(0.064);
        let (omega, zeta, wd) = (self.omega, self.zeta, self.damped());
        let x0 = value - target;
        let e = (-zeta * omega * t).exp();
        let c2 = (velocity + zeta * omega * x0) / wd;
        let (sin, cos) = (wd * t).sin_cos();
        let x = e * (x0 * cos + c2 * sin);
        let v = e * ((c2 * wd - zeta * omega * x0) * cos - (x0 * wd + zeta * omega * c2) * sin);
        (target + x, v)
    }
}

fn ripple(age: f64, distance: f64) -> f64 {
    if !(0.0..RIPPLE_LIFE).contains(&age) {
        return 0.0;
    }
    let q = (distance - RIPPLE_SPEED * age) / RIPPLE_WIDTH;
    if !(-4.0..=4.0).contains(&q) {
        return 0.0;
    }
    let decay = 1.0 - age / RIPPLE_LIFE;
    RIPPLE_AMPLITUDE * (1.0 - q * q) * (-0.5 * q * q).exp() * decay * decay
}

fn rubber_band(value: f64, low: f64, high: f64) -> f64 {
    let band = |over: f64| (over.abs() * 0.6 * 0.55 / (0.6 + 0.55 * over.abs())).copysign(over);
    if value < low {
        low + band(value - low)
    } else if value > high {
        high + band(value - high)
    } else {
        value
    }
}

fn seconds() -> f64 {
    window().performance().map_or(0.0, |p| p.now()) / 1000.0
}

/* ── matrices, column by column ── */

type M4 = [f64; 16];

fn times(a: &M4, b: &M4) -> M4 {
    let mut out = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            out[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    out
}

fn turn_y(a: f64) -> M4 {
    let (s, c) = a.sin_cos();
    [c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0, 0.0, 0.0, 0.0, 1.0]
}

fn turn_z(a: f64) -> M4 {
    let (s, c) = a.sin_cos();
    [c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]
}

/// A direction or point turned back out of a rotation.
fn unturned(m: &M4, v: V3) -> V3 {
    [0, 1, 2].map(|c| m[c * 4] * v[0] + m[c * 4 + 1] * v[1] + m[c * 4 + 2] * v[2])
}

fn perspective(aspect: f64) -> M4 {
    let (near, far) = (0.1, 200.0);
    let f = 1.0 / (FOV * PI / 360.0).tan();
    let mut m = [0.0; 16];
    m[0] = f / aspect;
    m[5] = f;
    m[10] = (far + near) / (near - far);
    m[11] = -1.0;
    m[14] = 2.0 * far * near / (near - far);
    m
}

/* ── ink ── */

/// Colours in linear light, as the shaders mix them.
struct Paint {
    ink: [f32; 3],
    accent: [f32; 3],
    minor: f32,
    parallel: f32,
    major: f32,
    swatches: [[f32; 3]; SWATCHES.len()],
}

/// A colour the browser can parse, as it paints it.
fn colour(value: &str) -> Option<[f32; 3]> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let canvas: HtmlCanvasElement = brand::document().create_element("canvas").ok()?.dyn_into().ok()?;
    canvas.set_width(1);
    canvas.set_height(1);
    let context: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.dyn_into().ok()?;
    context.set_fill_style_str(value);
    context.fill_rect(0.0, 0.0, 1.0, 1.0);
    let pixel = context.get_image_data(0.0, 0.0, 1.0, 1.0).ok()?.data();
    let linear = |byte: u8| {
        let c = f32::from(byte) / 255.0;
        if c < 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    Some([linear(*pixel.first()?), linear(*pixel.get(1)?), linear(*pixel.get(2)?)])
}

/* ── programs ── */

const POSITION: u32 = 0;
const NORMAL: u32 = 1;
const WAVE: u32 = 2;

const GLASS_VERTEX: &str = "
attribute vec3 position;
attribute vec3 normal;
attribute float aWave;
uniform mat4 modelView;
uniform mat4 projection;
varying vec3 vNormal;
varying vec3 vView;
varying float vWave;
void main() {
  vec4 mv = modelView * vec4(position, 1.0);
  vNormal = normalize(mat3(modelView) * normal);
  vView = normalize(-mv.xyz);
  vWave = aWave;
  gl_Position = projection * mv;
}";

/// `linearToOutputTexel`, as three.js appends it.
macro_rules! srgb {
    () => {
        "
vec3 srgb(vec3 c) {
  return mix(pow(c, vec3(0.41666)) * 1.055 - 0.055, c * 12.92, vec3(lessThanEqual(c, vec3(0.0031308))));
}"
    };
}

const GLASS_FRAGMENT: &str = concat!(
    "precision mediump float;
uniform vec3 uInk;
uniform vec3 uAccent;
uniform float uAccentMix;
uniform float uStrength;
varying vec3 vNormal;
varying vec3 vView;
varying float vWave;",
    srgb!(),
    "
void main() {
  vec3 n = normalize(vNormal);
  vec3 v = normalize(vView);
  vec3 sun = normalize(vec3(-0.42, 0.78, 0.46));
  float rim = pow(1.0 - abs(dot(n, v)), 2.6);
  float spec = pow(max(dot(reflect(-sun, n), v), 0.0), 44.0);
  float wave = clamp(abs(vWave), 0.0, 1.0);
  vec3 tint = mix(uInk, uAccent, clamp(uAccentMix + wave * 0.35, 0.0, 1.0));
  vec3 colour = mix(tint, uAccent, rim * 0.5) + spec * 0.6;
  float alpha = uStrength * (0.07 + 0.5 * rim + 0.28 * spec + 0.24 * wave);
  gl_FragColor = vec4(srgb(colour), clamp(alpha, 0.0, 1.0));
}"
);

const CAGE_VERTEX: &str = "
attribute vec3 position;
attribute float aWave;
uniform mat4 modelView;
uniform mat4 projection;
varying float vWave;
void main() {
  vWave = aWave;
  gl_Position = projection * modelView * vec4(position, 1.0);
}";

const CAGE_FRAGMENT: &str = concat!(
    "precision mediump float;
uniform vec3 uColor;
uniform vec3 uCrest;
uniform float uAlpha;
varying float vWave;",
    srgb!(),
    "
void main() {
  float wave = clamp(abs(vWave), 0.0, 1.0);
  gl_FragColor = vec4(srgb(mix(uColor, uCrest, wave)), min(1.0, uAlpha + wave * 0.6));
}"
);

struct Program {
    program: WebGlProgram,
    model_view: Option<WebGlUniformLocation>,
    projection: Option<WebGlUniformLocation>,
    own: Vec<Option<WebGlUniformLocation>>,
}

fn shader(gl: &Gl, kind: u32, source: &str) -> Option<WebGlShader> {
    let shader = gl.create_shader(kind)?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);
    Some(shader)
}

fn program(gl: &Gl, vertex: &str, fragment: &str, own: &[&str]) -> Option<Program> {
    let program = gl.create_program()?;
    gl.attach_shader(&program, &shader(gl, Gl::VERTEX_SHADER, vertex)?);
    gl.attach_shader(&program, &shader(gl, Gl::FRAGMENT_SHADER, fragment)?);
    gl.bind_attrib_location(&program, POSITION, "position");
    gl.bind_attrib_location(&program, NORMAL, "normal");
    gl.bind_attrib_location(&program, WAVE, "aWave");
    gl.link_program(&program);
    if !gl.get_program_parameter(&program, Gl::LINK_STATUS).as_bool().unwrap_or(false) {
        return None;
    }
    Some(Program {
        model_view: gl.get_uniform_location(&program, "modelView"),
        projection: gl.get_uniform_location(&program, "projection"),
        own: own.iter().map(|name| gl.get_uniform_location(&program, name)).collect(),
        program,
    })
}

/* ── buffers ── */

struct Buffer {
    buffer: WebGlBuffer,
    count: i32,
}

fn points(gl: &Gl, data: &[f32], usage: u32) -> Option<Buffer> {
    let buffer = gl.create_buffer()?;
    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer));
    let array = js_sys::Float32Array::from(data);
    gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &array, usage);
    Some(Buffer { buffer, count: data.len() as i32 })
}

fn elements(gl: &Gl, data: &[u16]) -> Option<Buffer> {
    let buffer = gl.create_buffer()?;
    gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&buffer));
    let array = js_sys::Uint16Array::from(data);
    gl.buffer_data_with_array_buffer_view(Gl::ELEMENT_ARRAY_BUFFER, &array, Gl::STATIC_DRAW);
    Some(Buffer { buffer, count: data.len() as i32 })
}

fn flat(points: &[V3]) -> Vec<f32> {
    points.iter().flat_map(|p| p.map(|v| v as f32)).collect()
}

fn attribute(gl: &Gl, at: u32, buffer: &Buffer, size: i32) {
    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer.buffer));
    gl.enable_vertex_attrib_array(at);
    gl.vertex_attrib_pointer_with_i32(at, size, Gl::FLOAT, false, 0, 0);
}

/// One drawn surface with its own dye: the body, or one garment.
struct Layer {
    swatch: usize,
    body: bool,
    mesh: geometry::Mesh,
    now: Vec<V3>,
    position: Buffer,
    normal: Buffer,
    wave: Buffer,
    triangles: Buffer,
    cage: Vec<Buffer>,
}

/// A wire accessory: no glass, no ripple.
struct Wire {
    swatch: usize,
    lines: Buffer,
}

pub struct Scene {
    gl: Gl,
    canvas: HtmlCanvasElement,
    glass: Program,
    cage: Program,
    layers: Vec<Layer>,
    wires: Vec<Wire>,
    ground: Option<Buffer>,
    origin: V3,
    paint: Paint,
    aspect: f64,
    azimuth: f64,
    azimuth_vel: f64,
    elevation: f64,
    elevation_vel: f64,
    settle_to: Option<(f64, f64)>,
    dragging: bool,
    /// The ray to where it was struck, and when, in seconds.
    ripples: Vec<(V3, f64)>,
    /// Yaw and roll, each with its velocity.
    wobble: Option<[f64; 4]>,
    displaced: bool,
    last_frame: f64,
}

fn swatch_at(id: &str) -> usize {
    SWATCHES.iter().position(|s| *s == id).unwrap_or(0)
}

/// The mark on the ground, dashed by omission.
fn ground(radius: f64) -> Vec<V3> {
    let at = |i: usize| {
        let a = i as f64 / 96.0 * TAU;
        [a.cos() * radius, 0.0, a.sin() * radius]
    };
    (0..96).filter(|i| i % 3 != 2).flat_map(|i| [at(i), at(i + 1)]).collect()
}

impl Scene {
    pub fn new(canvas: &HtmlCanvasElement, antialias: bool) -> Option<Scene> {
        let options = WebGlContextAttributes::new();
        options.set_alpha(true);
        options.set_antialias(antialias);
        options.set_power_preference(web_sys::WebGlPowerPreference::LowPower);
        let gl: Gl = canvas.get_context_with_context_options("webgl", &options).ok()??.dyn_into().ok()?;
        let glass = program(&gl, GLASS_VERTEX, GLASS_FRAGMENT, &["uInk", "uAccent", "uAccentMix", "uStrength"])?;
        let cage = program(&gl, CAGE_VERTEX, CAGE_FRAGMENT, &["uColor", "uCrest", "uAlpha"])?;
        let grey = [0.216; 3];
        Some(Scene {
            gl,
            canvas: canvas.clone(),
            glass,
            cage,
            layers: Vec::new(),
            wires: Vec::new(),
            ground: None,
            origin: [0.0, 1.0, 0.0],
            paint: Paint {
                ink: grey,
                accent: grey,
                minor: 0.26,
                parallel: 0.18,
                major: 0.5,
                swatches: [grey; SWATCHES.len()],
            },
            aspect: 0.8,
            azimuth: HOME_AZIMUTH,
            azimuth_vel: 0.0,
            elevation: HOME_ELEVATION,
            elevation_vel: 0.0,
            settle_to: None,
            dragging: false,
            ripples: Vec::new(),
            wobble: None,
            displaced: false,
            last_frame: 0.0,
        })
    }

    /// Reads the ink from the stage's own tokens.
    pub fn set_paint(&mut self, host: &Element) {
        let Some(style) = window().get_computed_style(host).ok().flatten() else { return };
        let value = |name: &str| style.get_property_value(name).unwrap_or_default();
        let fallback = colour(&value("color")).unwrap_or([0.216; 3]);
        let read = |name: &str| colour(&value(name)).unwrap_or(fallback);
        let alpha = |name: &str, or: f32| value(name).trim().parse().unwrap_or(or);
        let mut swatches = [fallback; SWATCHES.len()];
        for (slot, id) in swatches.iter_mut().zip(SWATCHES) {
            *slot = read(&format!("--rmhfash-swatch-{id}"));
        }
        self.paint = Paint {
            ink: read("--site-text"),
            accent: read("--site-accent"),
            minor: alpha("--rmhfash-cage-minor", 0.26),
            parallel: alpha("--rmhfash-cage-parallel", 0.18),
            major: alpha("--rmhfash-cage-major", 0.5),
            swatches,
        };
    }

    fn drop_buffers(&mut self) {
        let gl = &self.gl;
        for layer in self.layers.drain(..) {
            let own = [&layer.position, &layer.normal, &layer.wave, &layer.triangles];
            for buffer in own.into_iter().chain(&layer.cage) {
                gl.delete_buffer(Some(&buffer.buffer));
            }
        }
        for wire in self.wires.drain(..) {
            gl.delete_buffer(Some(&wire.lines.buffer));
        }
        if let Some(ring) = self.ground.take() {
            gl.delete_buffer(Some(&ring.buffer));
        }
    }

    fn layer(&mut self, swatch: &str, body: bool, mesh: geometry::Mesh) {
        if mesh.positions.is_empty() {
            return;
        }
        let gl = &self.gl;
        let waves = vec![0.0_f32; mesh.positions.len()];
        let buffers = (
            points(gl, &flat(&mesh.positions), Gl::DYNAMIC_DRAW),
            points(gl, &flat(&mesh.normals), Gl::STATIC_DRAW),
            points(gl, &waves, Gl::DYNAMIC_DRAW),
            elements(gl, &mesh.indices),
        );
        let (Some(position), Some(normal), Some(wave), Some(triangles)) = buffers else { return };
        let cage = mesh.cage.iter().filter_map(|tier| elements(gl, tier)).collect();
        let now = mesh.positions.clone();
        self.layers.push(Layer { swatch: swatch_at(swatch), body, mesh, now, position, normal, wave, triangles, cage });
    }

    /// Rebuilds the figure and everything on it.
    pub fn set_outfit(&mut self, outfit: &Outfit) {
        self.drop_buffers();
        self.ripples.clear();
        self.wobble = None;
        self.displaced = false;

        let segments = geometry::figure(outfit.figure);
        self.origin = geometry::origin(&segments);
        // The body first, then each garment outward.
        self.layer(outfit.tone, true, geometry::body(&segments, self.origin));
        for (id, swatch, garment) in outfit.layered() {
            if let Some(wire) = geometry::trinket(id, &segments) {
                if let Some(lines) = points(&self.gl, &flat(&wire), Gl::STATIC_DRAW) {
                    self.wires.push(Wire { swatch: swatch_at(swatch), lines });
                }
                continue;
            }
            self.layer(swatch, false, geometry::garment(id, garment.offset, &segments, self.origin));
        }
        let radius = (geometry::width(&segments) * 0.78).max(0.34);
        self.ground = points(&self.gl, &flat(&ground(radius)), Gl::STATIC_DRAW);
    }

    pub fn resize(&mut self, width: f64, height: f64, dpr: f64) {
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        self.canvas.set_width((width * dpr).floor() as u32);
        self.canvas.set_height((height * dpr).floor() as u32);
        self.aspect = width / height;
    }

    /// Where the camera stands, and its up and back directions.
    fn camera(&self) -> (V3, V3, V3) {
        let half_v = (FOV * PI / 360.0).tan();
        let half_h = half_v * self.aspect;
        let aim = FRAME_HEIGHT * 0.48;
        let distance = (FRAME_HEIGHT * 0.52 / (half_v * FIT)).max(FRAME_HEIGHT * 0.3 / (half_h * FIT));
        let (sin, cos) = self.elevation.sin_cos();
        let at = [0.0, aim + distance * sin, distance * cos];
        let back = unit(sub(at, [0.0, aim, 0.0]));
        (at, cross(back, [1.0, 0.0, 0.0]), back)
    }

    /// The figure's two rotations: the rock, and the rock with the turn.
    fn models(&self) -> (M4, M4) {
        let [yaw, _, roll, _] = self.wobble.unwrap_or_default();
        let wobbler = times(&turn_y(yaw), &turn_z(roll));
        (wobbler, times(&wobbler, &turn_y(self.azimuth)))
    }

    pub fn grab(&mut self) {
        self.dragging = true;
        self.settle_to = None;
        self.azimuth_vel = 0.0;
        self.elevation_vel = 0.0;
    }

    pub fn drag(&mut self, dx: f64, dy: f64) {
        self.azimuth += dx * AZIMUTH_PER_PX;
        self.elevation = rubber_band(self.elevation + dy * ELEVATION_PER_PX, ELEVATION_MIN, ELEVATION_MAX);
    }

    pub fn release(&mut self, vx: f64, vy: f64) {
        self.dragging = false;
        self.azimuth_vel = vx * AZIMUTH_PER_PX;
        self.elevation_vel = vy * ELEVATION_PER_PX;
        let coast = if still() { 0.0 } else { vx * AZIMUTH_PER_PX / 1000.0 * COAST };
        self.settle_to = Some((self.azimuth + coast, self.elevation.clamp(ELEVATION_MIN, ELEVATION_MAX)));
    }

    fn go(&mut self, azimuth: f64, elevation: f64) {
        if still() {
            (self.azimuth, self.elevation) = (azimuth, elevation);
            self.settle_to = None;
        } else {
            self.settle_to = Some((azimuth, elevation));
        }
    }

    pub fn home(&mut self) {
        self.dragging = false;
        self.azimuth_vel = 0.0;
        self.elevation_vel = 0.0;
        let laps = crate::data::round((self.azimuth - HOME_AZIMUTH) / TAU);
        self.go(HOME_AZIMUTH + laps * TAU, HOME_ELEVATION);
    }

    pub fn nudge(&mut self, turn: f64) {
        self.dragging = false;
        self.azimuth_vel = 0.0;
        self.elevation_vel = 0.0;
        let (azimuth, elevation) = self.settle_to.unwrap_or((self.azimuth, self.elevation));
        self.go(azimuth + turn, elevation.clamp(ELEVATION_MIN, ELEVATION_MAX));
    }

    /// A ray against the body's near faces; a hit sends one wave over the whole outfit.
    pub fn poke(&mut self, x: f64, y: f64) {
        if still() || self.gl.is_context_lost() {
            return;
        }
        let Some(body) = self.layers.iter().find(|l| l.body) else { return };
        let (at, up, back) = self.camera();
        let half = (FOV * PI / 360.0).tan();
        let ray =
            unit(add(add(scale([1.0, 0.0, 0.0], x * half * self.aspect), scale(up, y * half)), scale(back, -1.0)));
        let (_, turntable) = self.models();
        let (from, ray) = (unturned(&turntable, at), unturned(&turntable, ray));
        let mut nearest: Option<f64> = None;
        for triangle in body.mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|k| body.now[usize::from(triangle[k])]);
            let (e1, e2) = (sub(b, a), sub(c, a));
            let p = cross(ray, e2);
            let det = dot(e1, p);
            // Only faces turned this way, as the near pass draws them.
            if det < 1e-12 {
                continue;
            }
            let t = sub(from, a);
            let u = dot(t, p) / det;
            let q = cross(t, e1);
            let v = dot(ray, q) / det;
            let distance = dot(e2, q) / det;
            if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && distance > 0.0 && nearest.is_none_or(|n| distance < n) {
                nearest = Some(distance);
            }
        }
        let Some(distance) = nearest else { return };
        let hit = unit(sub(add(from, scale(ray, distance)), self.origin));
        if self.ripples.len() >= MAX_RIPPLES {
            self.ripples.remove(0);
        }
        self.ripples.push((hit, seconds()));
        let off = WOBBLE.damped() * WOBBLE_RAD;
        let [yaw, v_yaw, roll, v_roll] = self.wobble.unwrap_or_default();
        self.wobble = Some([yaw, v_yaw - off * hit[0], roll, v_roll + off * hit[1]]);
    }

    /// Advances and draws one frame; true while anything still moves.
    pub fn frame(&mut self, now: f64) -> bool {
        if self.gl.is_context_lost() {
            return false;
        }
        let dt = if self.last_frame > 0.0 { ((now - self.last_frame) / 1000.0).min(0.064) } else { 1.0 / 60.0 };
        self.last_frame = now;
        let mut moving = self.dragging;
        moving |= self.step_settle(dt);
        moving |= self.step_wobble(dt);
        moving |= self.step_ripples(now / 1000.0);
        self.draw();
        if !moving {
            self.last_frame = 0.0;
        }
        moving
    }

    fn step_settle(&mut self, dt: f64) -> bool {
        let Some((azimuth, elevation)) = self.settle_to else { return false };
        if self.dragging {
            return false;
        }
        (self.azimuth, self.azimuth_vel) = SETTLE.step(self.azimuth, self.azimuth_vel, azimuth, dt);
        (self.elevation, self.elevation_vel) = SETTLE.step(self.elevation, self.elevation_vel, elevation, dt);
        if (self.azimuth - azimuth).abs() < SETTLE_REST
            && (self.elevation - elevation).abs() < SETTLE_REST
            && self.azimuth_vel.abs() < SETTLE_VEL_REST
            && self.elevation_vel.abs() < SETTLE_VEL_REST
        {
            (self.azimuth, self.elevation) = (azimuth, elevation);
            (self.azimuth_vel, self.elevation_vel) = (0.0, 0.0);
            self.settle_to = None;
        }
        true
    }

    fn step_wobble(&mut self, dt: f64) -> bool {
        let Some([yaw, v_yaw, roll, v_roll]) = self.wobble else { return false };
        let (yaw, v_yaw) = WOBBLE.step(yaw, v_yaw, 0.0, dt);
        let (roll, v_roll) = WOBBLE.step(roll, v_roll, 0.0, dt);
        let rest = [yaw, v_yaw, roll, v_roll].iter().all(|v| v.abs() < WOBBLE_REST);
        self.wobble = (!rest).then_some([yaw, v_yaw, roll, v_roll]);
        !rest
    }

    fn step_ripples(&mut self, now: f64) -> bool {
        self.ripples.retain(|&(_, t0)| now - t0 < RIPPLE_LIFE);
        if self.ripples.is_empty() && !self.displaced {
            return false;
        }
        for layer in &mut self.layers {
            let mesh = &layer.mesh;
            let mut waves = vec![0.0_f32; layer.now.len()];
            for (v, position) in layer.now.iter_mut().enumerate() {
                let sum: f64 = self
                    .ripples
                    .iter()
                    .map(|&(ray, t0)| ripple(now - t0, dot(mesh.rays[v], ray).clamp(-1.0, 1.0).acos()))
                    .sum();
                *position = add(mesh.positions[v], scale(mesh.normals[v], sum * mesh.radii[v]));
                waves[v] = (sum / RIPPLE_AMPLITUDE) as f32;
            }
            for (buffer, data) in [(&layer.position, flat(&layer.now)), (&layer.wave, waves)] {
                self.gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer.buffer));
                let array = js_sys::Float32Array::from(data.as_slice());
                self.gl.buffer_sub_data_with_i32_and_array_buffer_view(Gl::ARRAY_BUFFER, 0, &array);
            }
        }
        self.displaced = !self.ripples.is_empty();
        self.displaced
    }

    fn matrix(&self, at: Option<&WebGlUniformLocation>, m: &M4) {
        let m = m.map(|v| v as f32);
        self.gl.uniform_matrix4fv_with_f32_array(at, false, &m);
    }

    /// Takes the line program with one colour and strength.
    fn ink(&self, colour: [f32; 3], alpha: f32, model_view: &M4, projection: &M4) {
        let gl = &self.gl;
        gl.use_program(Some(&self.cage.program));
        self.matrix(self.cage.projection.as_ref(), projection);
        self.matrix(self.cage.model_view.as_ref(), model_view);
        if let [own, crest, strength] = &self.cage.own[..] {
            gl.uniform3fv_with_f32_array(own.as_ref(), &colour);
            gl.uniform3fv_with_f32_array(crest.as_ref(), &self.paint.accent);
            gl.uniform1f(strength.as_ref(), alpha);
        }
    }

    fn unrippled(&self, buffer: &Buffer) {
        let gl = &self.gl;
        attribute(gl, POSITION, buffer, 3);
        gl.disable_vertex_attrib_array(NORMAL);
        gl.disable_vertex_attrib_array(WAVE);
        gl.vertex_attrib1f(WAVE, 0.0);
        gl.draw_arrays(Gl::LINES, 0, buffer.count / 3);
    }

    fn draw(&self) {
        let gl = &self.gl;
        gl.viewport(0, 0, self.canvas.width() as i32, self.canvas.height() as i32);
        gl.clear_color(0.0, 0.0, 0.0, 0.0);
        gl.clear(Gl::COLOR_BUFFER_BIT);
        gl.enable(Gl::BLEND);
        gl.blend_func_separate(Gl::SRC_ALPHA, Gl::ONE_MINUS_SRC_ALPHA, Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA);

        let (at, up, back) = self.camera();
        let right = [1.0, 0.0, 0.0];
        let view: M4 = [
            right[0],
            up[0],
            back[0],
            0.0,
            right[1],
            up[1],
            back[1],
            0.0,
            right[2],
            up[2],
            back[2],
            0.0,
            -dot(right, at),
            -dot(up, at),
            -dot(back, at),
            1.0,
        ];
        let projection = perspective(self.aspect);
        let (wobbler, turntable) = self.models();
        let (wobbler, turntable) = (times(&view, &wobbler), times(&view, &turntable));
        let paint = &self.paint;

        if let Some(ring) = &self.ground {
            self.ink(paint.ink, paint.parallel, &wobbler, &projection);
            self.unrippled(ring);
        }

        // The far side of every pane of glass, then the near sides over them.
        gl.use_program(Some(&self.glass.program));
        self.matrix(self.glass.projection.as_ref(), &projection);
        self.matrix(self.glass.model_view.as_ref(), &turntable);
        gl.enable(Gl::CULL_FACE);
        if let [ink, accent, mix, strength] = &self.glass.own[..] {
            for (cull, far) in [(Gl::FRONT, true), (Gl::BACK, false)] {
                gl.cull_face(cull);
                for layer in &self.layers {
                    let colour = paint.swatches[layer.swatch];
                    gl.uniform3fv_with_f32_array(ink.as_ref(), &colour);
                    gl.uniform3fv_with_f32_array(accent.as_ref(), &colour);
                    gl.uniform1f(mix.as_ref(), if layer.body { 0.1 } else { 0.24 });
                    let share = if far {
                        0.5
                    } else if layer.body {
                        0.85
                    } else {
                        1.0
                    };
                    gl.uniform1f(strength.as_ref(), share);
                    attribute(gl, POSITION, &layer.position, 3);
                    attribute(gl, NORMAL, &layer.normal, 3);
                    attribute(gl, WAVE, &layer.wave, 1);
                    gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&layer.triangles.buffer));
                    gl.draw_elements_with_i32(Gl::TRIANGLES, layer.triangles.count, Gl::UNSIGNED_SHORT, 0);
                }
            }
        }
        gl.disable(Gl::CULL_FACE);
        gl.disable_vertex_attrib_array(NORMAL);

        for layer in &self.layers {
            for (buffer, alpha) in layer.cage.iter().zip([paint.minor, paint.parallel, paint.major]) {
                self.ink(paint.swatches[layer.swatch], alpha, &turntable, &projection);
                attribute(gl, POSITION, &layer.position, 3);
                attribute(gl, WAVE, &layer.wave, 1);
                gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&buffer.buffer));
                gl.draw_elements_with_i32(Gl::LINES, buffer.count, Gl::UNSIGNED_SHORT, 0);
            }
        }
        for wire in &self.wires {
            self.ink(paint.swatches[wire.swatch], paint.major, &turntable, &projection);
            self.unrippled(&wire.lines);
        }
    }
}
