//! The car on the turntable, in WebGL: the hull and its cage (`lib/loft/grid.ts`, `car-hull.ts`), the ink of
//! `lib/render/glass-cage.ts`, the springs and the ripple of `lib/fluid.ts`, and the camera of `liquid-car-scene.ts`.
//! Nothing here is read back from the page but its two colours and the cage's three strengths.

use std::f64::consts::{PI, TAU};

use brand::window;
use wasm_bindgen::JsCast;
use web_sys::{
    CanvasRenderingContext2d, Element, HtmlCanvasElement, WebGlBuffer, WebGlContextAttributes, WebGlProgram,
    WebGlRenderingContext as Gl, WebGlUniformLocation,
};

use crate::data::{self, BODIES, Body};

/* ── framing ── */

/// A long lens: a 5 m body still reads as 5 m.
const FOV: f64 = 26.0;
const HOME_AZIMUTH: f64 = -0.98;
const HOME_ELEVATION: f64 = 0.2;
const ELEVATION_MIN: f64 = -0.1;
const ELEVATION_MAX: f64 = 0.75;
/// Radians of turn to a pixel dragged.
const AZIMUTH_PER_PX: f64 = 0.0075;
const ELEVATION_PER_PX: f64 = 0.005;
const FIT: f64 = 0.93;
/// Where the camera aims, as a share of the fleet's height.
const AIM_HEIGHT: f64 = 0.44;

/* ── motion ── */

const SETTLE_REST: f64 = 0.004;
const SETTLE_VEL_REST: f64 = 0.02;
const WOBBLE_RAD: f64 = 0.16;
const WOBBLE_REST: f64 = 0.0006;
const RIPPLE_SPEED: f64 = 3.4;
const RIPPLE_WIDTH: f64 = 0.34;
const RIPPLE_AMPLITUDE: f64 = 0.055;
const RIPPLE_LIFE: f64 = 1.15;
/// `.fast` deceleration, as the distance a px/ms of it still travels.
const COAST: f64 = 0.99 / (1.0 - 0.99);

/* ── the loft ── */

const STATIONS: usize = 44;
const SAMPLES: usize = 36;
const RING_EVERY: usize = 4;
const MERIDIAN_EVERY: usize = 3;
const CIRCLE_SAMPLES: usize = 28;

type V3 = [f64; 3];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: V3) -> V3 {
    let length = dot(a, a).sqrt();
    if length > 0.0 { scale(a, 1.0 / length) } else { a }
}

struct Hull {
    rest: Vec<V3>,
    normals: Vec<V3>,
    rays: Vec<V3>,
    radii: Vec<f64>,
    indices: Vec<u16>,
    /// Minor, parallel, major: the order they are drawn in.
    cage: [Vec<u16>; 3],
    centre: V3,
}

fn signed_pow(v: f64, e: f64) -> f64 {
    if v.abs() < 1e-9 { 0.0 } else { v.signum() * v.abs().powf(e) }
}

fn hull(body: &Body) -> Hull {
    let mut rest: Vec<V3> = Vec::with_capacity(STATIONS * SAMPLES);
    for s in 0..STATIONS {
        let t = s as f64 / (STATIONS - 1) as f64;
        let section = data::section_at(body, t);
        let centre = [body.length * (0.5 - t), (section.top + section.floor) / 2.0, 0.0];
        let half_up = ((section.top - section.floor) / 2.0).max(0.0);
        let e = 2.0 / section.round;
        for r in 0..SAMPLES {
            let theta = r as f64 / SAMPLES as f64 * TAU;
            let up = signed_pow(theta.sin(), e);
            let taper = if up > 0.0 { 1.0 - section.crown * up * up } else { 1.0 };
            let across = section.half_width * signed_pow(theta.cos(), e) * taper;
            rest.push([centre[0], centre[1] + half_up * up, centre[2] + across]);
        }
    }
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in &rest {
        for k in 0..3 {
            low[k] = low[k].min(p[k]);
            high[k] = high[k].max(p[k]);
        }
    }
    let centre = scale(add(low, high), 0.5);
    let radii: Vec<f64> = rest.iter().map(|&p| dot(sub(p, centre), sub(p, centre)).sqrt()).collect();
    let rays: Vec<V3> = rest.iter().map(|&p| unit(sub(p, centre))).collect();

    let at = |s: usize, r: usize| rest[s * SAMPLES + r % SAMPLES];
    let mut normals = Vec::with_capacity(rest.len());
    for s in 0..STATIONS {
        for r in 0..SAMPLES {
            let along = sub(at((s + 1).min(STATIONS - 1), r), at(s.saturating_sub(1), r));
            let round = sub(at(s, r + 1), at(s, r + SAMPLES - 1));
            let n = cross(along, round);
            let ray = rays[s * SAMPLES + r];
            normals.push(if dot(n, n).sqrt() < 1e-7 {
                ray
            } else {
                let n = unit(n);
                if dot(n, ray) < 0.0 { scale(n, -1.0) } else { n }
            });
        }
    }

    let v = |s: usize, r: usize| (s * SAMPLES + r % SAMPLES) as u16;
    let mut indices = Vec::new();
    for s in 0..STATIONS - 1 {
        for r in 0..SAMPLES {
            let (a, b, c, d) = (v(s, r), v(s, r + 1), v(s + 1, r), v(s + 1, r + 1));
            indices.extend([a, c, b, b, c, d]);
        }
    }
    let (mut minor, mut parallel, mut major) = (Vec::new(), Vec::new(), Vec::new());
    for r in 0..SAMPLES {
        let is_major = r % (SAMPLES / 4) == 0;
        if !is_major && r % MERIDIAN_EVERY != 0 {
            continue;
        }
        let tier: &mut Vec<u16> = if is_major { &mut major } else { &mut minor };
        for s in 0..STATIONS - 1 {
            tier.extend([v(s, r), v(s + 1, r)]);
        }
    }
    for s in (0..STATIONS).step_by(RING_EVERY) {
        for r in 0..SAMPLES {
            parallel.extend([v(s, r), v(s, r + 1)]);
        }
    }
    Hull { rest, normals, rays, radii, indices, cage: [minor, parallel, major], centre }
}

fn flat(points: &[V3]) -> Vec<f32> {
    points.iter().flat_map(|p| p.map(|v| v as f32)).collect()
}

/// The wheels: two rings and six spokes each.
fn wheel_lines(body: &Body) -> Vec<V3> {
    let mut out = Vec::new();
    for (x, y, z, radius) in data::wheels(body) {
        let at = |a: f64, r: f64| [x + a.cos() * r, y + a.sin() * r, z];
        for ring in [radius, radius * 0.58] {
            for i in 0..CIRCLE_SAMPLES {
                let step = |i: usize| i as f64 / CIRCLE_SAMPLES as f64 * TAU;
                out.extend([at(step(i), ring), at(step(i + 1), ring)]);
            }
        }
        for i in 0..6 {
            let a = f64::from(i) / 6.0 * TAU;
            out.extend([at(a, radius * 0.28), at(a, radius * 0.96)]);
        }
    }
    out
}

/// The rotor about its own hub: the mast down to the pod, the rim and the blades.
fn rotor_lines(radius: f64, blades: u32, mast: f64) -> Vec<V3> {
    let at = |a: f64| [a.cos() * radius, 0.0, a.sin() * radius];
    let mut out = vec![[0.0; 3], [0.0, -mast, 0.0]];
    let n = CIRCLE_SAMPLES * 2;
    for i in 0..n {
        let step = |i: usize| i as f64 / n as f64 * TAU;
        out.extend([at(step(i)), at(step(i + 1))]);
    }
    for b in 0..blades {
        out.extend([[0.0; 3], at(f64::from(b) / f64::from(blades) * TAU)]);
    }
    out
}

/// The mark on the ground, dashed by omission.
fn ring_lines(radius: f64) -> Vec<V3> {
    let at = |i: usize| {
        let a = i as f64 / 96.0 * TAU;
        [a.cos() * radius, 0.0, a.sin() * radius]
    };
    (0..96).filter(|i| i % 3 != 2).flat_map(|i| [at(i), at(i + 1)]).collect()
}

/* ── springs ── */

struct Spring {
    omega: f64,
    zeta: f64,
}

/// `spring(duration, bounce)`, both of these under-damped.
const fn spring(duration: f64, bounce: f64) -> Spring {
    Spring { omega: TAU / duration, zeta: 1.0 - bounce }
}

/// The throw's return.
const SETTLE: Spring = spring(0.62, 0.1);
/// The rock's return.
const WOBBLE: Spring = spring(0.62, 0.36);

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

/// The wave's height `distance` radians from where it was struck, `age` seconds on.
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
    // Over a travel of 0.6 radians, at the constant of a scroll view.
    let band = |over: f64| (over.abs() * 0.6 * 0.55 / (0.6 + 0.55 * over.abs())).copysign(over);
    if value < low {
        low + band(value - low)
    } else if value > high {
        high + band(value - high)
    } else {
        value
    }
}

/// The speed of a gesture over its last 100 ms.
#[derive(Default)]
pub struct VelocityTracker(Vec<(f64, f64)>);

impl VelocityTracker {
    pub fn add(&mut self, position: f64, time: f64) {
        self.0.push((position, time));
        while self.0.len() > 2 && self.0.first().is_some_and(|s| s.1 < time - 100.0) {
            self.0.remove(0);
        }
    }

    pub fn get(&self) -> f64 {
        match (self.0.first(), self.0.last()) {
            (Some(a), Some(b)) if self.0.len() > 1 && b.1 > a.1 => (b.0 - a.0) / (b.1 - a.1) * 1000.0,
            _ => 0.0,
        }
    }
}

/* ── matrices ── */

/// Column by column.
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

fn shift(by: V3) -> M4 {
    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, by[0], by[1], by[2], 1.0]
}

/// The camera: where it stands and its three directions.
struct Eye {
    at: V3,
    right: V3,
    up: V3,
    forward: V3,
}

impl Eye {
    fn view(&self) -> M4 {
        let (r, u, f) = (self.right, self.up, self.forward);
        [
            r[0],
            u[0],
            -f[0],
            0.0,
            r[1],
            u[1],
            -f[1],
            0.0,
            r[2],
            u[2],
            -f[2],
            0.0,
            -dot(r, self.at),
            -dot(u, self.at),
            dot(f, self.at),
            1.0,
        ]
    }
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

#[derive(Clone, Copy)]
struct Paint {
    /// Linear light, as the shaders mix it.
    ink: [f32; 3],
    accent: [f32; 3],
    minor: f32,
    parallel: f32,
    major: f32,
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

fn read_paint(host: &Element) -> Paint {
    let style = window().get_computed_style(host).ok().flatten();
    let get = |name: &str| style.as_ref().and_then(|s| s.get_property_value(name).ok()).unwrap_or_default();
    let fallback = colour(&get("color")).unwrap_or([0.216, 0.216, 0.216]);
    let alpha = |name: &str, or: f32| get(name).trim().parse::<f32>().ok().filter(|a| a.is_finite()).unwrap_or(or);
    Paint {
        ink: colour(&get("--site-text")).unwrap_or(fallback),
        accent: colour(&get("--site-accent")).unwrap_or(fallback),
        minor: alpha("--rmhcar-cage-minor", 0.28),
        parallel: alpha("--rmhcar-cage-parallel", 0.2),
        major: alpha("--rmhcar-cage-major", 0.52),
    }
}

/* ── shaders ── */

const GLASS_VERTEX: &str = "
attribute vec3 position;
attribute vec3 normal;
attribute float aWave;
uniform mat4 projectionMatrix;
uniform mat4 modelViewMatrix;
varying vec3 vNormal;
varying vec3 vView;
varying float vWave;
void main() {
  vec4 mv = modelViewMatrix * vec4(position, 1.0);
  vNormal = normalize((modelViewMatrix * vec4(normal, 0.0)).xyz);
  vView = normalize(-mv.xyz);
  vWave = aWave;
  gl_Position = projectionMatrix * mv;
}";

const TO_SRGB: &str = "
precision mediump float;
vec3 toSrgb(vec3 c) {
  return mix(pow(c, vec3(0.41666)) * 1.055 - vec3(0.055), c * 12.92, vec3(lessThanEqual(c, vec3(0.0031308))));
}";

const GLASS_FRAGMENT: &str = "
uniform vec3 uInk;
uniform vec3 uAccent;
uniform float uAccentMix;
uniform float uStrength;
varying vec3 vNormal;
varying vec3 vView;
varying float vWave;
void main() {
  vec3 uSun = normalize(vec3(-0.42, 0.78, 0.46));
  vec3 n = normalize(vNormal);
  vec3 v = normalize(vView);
  float rim = pow(max(1.0 - abs(dot(n, v)), 0.0), 2.6);
  float spec = pow(max(dot(reflect(-uSun, n), v), 0.0), 44.0);
  float wave = clamp(abs(vWave), 0.0, 1.0);
  vec3 tint = mix(uInk, uAccent, clamp(uAccentMix + wave * 0.35, 0.0, 1.0));
  vec3 colour = mix(tint, uAccent, rim * 0.5) + spec * 0.6;
  float alpha = uStrength * (0.07 + 0.5 * rim + 0.28 * spec + 0.24 * wave);
  gl_FragColor = vec4(toSrgb(colour), clamp(alpha, 0.0, 1.0));
}";

const CAGE_VERTEX: &str = "
attribute vec3 position;
attribute float aWave;
uniform mat4 projectionMatrix;
uniform mat4 modelViewMatrix;
varying float vWave;
void main() {
  vWave = aWave;
  gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
}";

const CAGE_FRAGMENT: &str = "
uniform vec3 uColor;
uniform vec3 uCrest;
uniform float uAlpha;
varying float vWave;
void main() {
  float wave = clamp(abs(vWave), 0.0, 1.0);
  gl_FragColor = vec4(toSrgb(mix(uColor, uCrest, wave)), min(1.0, uAlpha + wave * 0.6));
}";

const POSITION: u32 = 0;
const NORMAL: u32 = 1;
const WAVE: u32 = 2;

struct Program {
    program: WebGlProgram,
    projection: Option<WebGlUniformLocation>,
    model_view: Option<WebGlUniformLocation>,
    /// The glass's ink, accent, accent share and strength, or the cage's colour, crest and alpha.
    own: Vec<Option<WebGlUniformLocation>>,
}

fn program(gl: &Gl, vertex: &str, fragment: &str, own: &[&str]) -> Option<Program> {
    let program = gl.create_program()?;
    for (kind, source) in
        [(Gl::VERTEX_SHADER, vertex.to_owned()), (Gl::FRAGMENT_SHADER, format!("{TO_SRGB}{fragment}"))]
    {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(&shader, &source);
        gl.compile_shader(&shader);
        gl.attach_shader(&program, &shader);
    }
    gl.bind_attrib_location(&program, POSITION, "position");
    gl.bind_attrib_location(&program, NORMAL, "normal");
    gl.bind_attrib_location(&program, WAVE, "aWave");
    gl.link_program(&program);
    if !gl.get_program_parameter(&program, Gl::LINK_STATUS).as_bool().unwrap_or(false) {
        return None;
    }
    let at = |name: &str| gl.get_uniform_location(&program, name);
    Some(Program {
        projection: at("projectionMatrix"),
        model_view: at("modelViewMatrix"),
        own: own.iter().map(|name| at(name)).collect(),
        program,
    })
}

struct Buffer {
    buffer: WebGlBuffer,
    count: i32,
}

fn floats(gl: &Gl, data: &[f32], usage: u32) -> Option<Buffer> {
    let buffer = gl.create_buffer()?;
    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer));
    let array = js_sys::Float32Array::from(data);
    gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &array, usage);
    Some(Buffer { buffer, count: data.len() as i32 })
}

fn indices(gl: &Gl, data: &[u16]) -> Option<Buffer> {
    let buffer = gl.create_buffer()?;
    gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&buffer));
    let array = js_sys::Uint16Array::from(data);
    gl.buffer_data_with_array_buffer_view(Gl::ELEMENT_ARRAY_BUFFER, &array, Gl::STATIC_DRAW);
    Some(Buffer { buffer, count: data.len() as i32 })
}

fn attribute(gl: &Gl, at: u32, buffer: &Buffer, size: i32) {
    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer.buffer));
    gl.enable_vertex_attrib_array(at);
    gl.vertex_attrib_pointer_with_i32(at, size, Gl::FLOAT, false, 0, 0);
}

/// One body's buffers.
struct Model {
    hull: Hull,
    /// The surface as it stands, rippled or not.
    positions: Vec<V3>,
    position: Buffer,
    normal: Buffer,
    wave: Buffer,
    triangles: Buffer,
    cage: [Buffer; 3],
    wheels: Buffer,
    rotor: Option<(Buffer, V3)>,
    ring: Buffer,
    accent: f32,
}

impl Model {
    fn new(gl: &Gl, body: &Body, radius: f64) -> Option<Model> {
        let hull = hull(body);
        let rotor = body.rotor.as_ref().and_then(|rotor| {
            let (x, y) = data::rotor_hub(body, rotor);
            let mast = (rotor.y - data::section_at(body, rotor.t).top).max(0.0);
            let lines = floats(gl, &flat(&rotor_lines(rotor.radius, rotor.blades, mast)), Gl::STATIC_DRAW)?;
            Some((lines, [x, y, 0.0]))
        });
        Some(Model {
            positions: hull.rest.clone(),
            position: floats(gl, &flat(&hull.rest), Gl::DYNAMIC_DRAW)?,
            normal: floats(gl, &flat(&hull.normals), Gl::STATIC_DRAW)?,
            wave: floats(gl, &vec![0.0; hull.rest.len()], Gl::DYNAMIC_DRAW)?,
            triangles: indices(gl, &hull.indices)?,
            cage: [indices(gl, &hull.cage[0])?, indices(gl, &hull.cage[1])?, indices(gl, &hull.cage[2])?],
            wheels: floats(gl, &flat(&wheel_lines(body)), Gl::STATIC_DRAW)?,
            rotor,
            // Sized to the body, never past what the camera frames.
            ring: floats(gl, &flat(&ring_lines((body.length * 0.62).min(radius * 0.78))), Gl::STATIC_DRAW)?,
            accent: body.accent as f32,
            hull,
        })
    }

    fn delete(&self, gl: &Gl) {
        let rotor = self.rotor.iter().map(|(buffer, _)| buffer);
        for buffer in [&self.position, &self.normal, &self.wave, &self.triangles, &self.wheels, &self.ring]
            .into_iter()
            .chain(&self.cage)
            .chain(rotor)
        {
            gl.delete_buffer(Some(&buffer.buffer));
        }
    }
}

pub struct Scene {
    gl: Gl,
    canvas: HtmlCanvasElement,
    glass: Program,
    cage: Program,
    model: Option<Model>,
    paint: Paint,
    reduced: bool,
    /// The fleet's widest reach and its height: every body is shot from the same distance.
    radius: f64,
    height: f64,
    aspect: f64,
    azimuth: f64,
    azimuth_vel: f64,
    last_azimuth: f64,
    elevation: f64,
    elevation_vel: f64,
    settle_to: Option<(f64, f64)>,
    dragging: bool,
    /// The ray to where it was struck, and when, in seconds.
    ripples: Vec<(V3, f64)>,
    /// Yaw and roll, each with its velocity.
    wobble: Option<[f64; 4]>,
    displaced: bool,
    rotor_angle: f64,
    last_frame: f64,
}

impl Scene {
    pub fn new(canvas: &HtmlCanvasElement, antialias: bool, reduced: bool) -> Option<Scene> {
        let options = WebGlContextAttributes::new();
        options.set_alpha(true);
        options.set_antialias(antialias);
        options.set_power_preference(web_sys::WebGlPowerPreference::LowPower);
        let gl: Gl = canvas.get_context_with_context_options("webgl", &options).ok()??.dyn_into().ok()?;
        let glass = program(&gl, GLASS_VERTEX, GLASS_FRAGMENT, &["uInk", "uAccent", "uAccentMix", "uStrength"])?;
        let cage = program(&gl, CAGE_VERTEX, CAGE_FRAGMENT, &["uColor", "uCrest", "uAlpha"])?;
        let radius = BODIES.iter().fold(0.0_f64, |m, b| {
            let disc = b.rotor.as_ref().map_or(0.0, |r| data::rotor_hub(b, r).0.abs() + r.radius);
            m.max(b.length / 2.0).max(disc)
        });
        let height = BODIES.iter().fold(0.0_f64, |m, b| {
            b.sections.iter().fold(m.max(b.rotor.as_ref().map_or(0.0, |r| r.y)), |m, s| m.max(s.top))
        });
        let grey = [0.216; 3];
        Some(Scene {
            gl,
            canvas: canvas.clone(),
            glass,
            cage,
            model: None,
            paint: Paint { ink: grey, accent: grey, minor: 0.28, parallel: 0.2, major: 0.52 },
            reduced,
            radius,
            height,
            aspect: 2.0,
            azimuth: HOME_AZIMUTH,
            azimuth_vel: 0.0,
            last_azimuth: HOME_AZIMUTH,
            elevation: HOME_ELEVATION,
            elevation_vel: 0.0,
            settle_to: None,
            dragging: false,
            ripples: Vec::new(),
            wobble: None,
            displaced: false,
            rotor_angle: 0.0,
            last_frame: 0.0,
        })
    }

    pub fn set_paint(&mut self, host: &Element) {
        self.paint = read_paint(host);
    }

    pub fn set_reduced(&mut self, reduced: bool) {
        self.reduced = reduced;
        if reduced {
            self.ripples.clear();
            self.wobble = None;
            if let Some((azimuth, elevation)) = self.settle_to.take() {
                (self.azimuth, self.elevation) = (azimuth, elevation);
            }
        }
    }

    pub fn resize(&mut self, width: f64, height: f64, dpr: f64) {
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        self.canvas.set_width((width * dpr).floor() as u32);
        self.canvas.set_height((height * dpr).floor() as u32);
        self.aspect = width / height;
    }

    /// Swaps the body in; it arrives by a quarter turn.
    pub fn set_body(&mut self, body: &Body) {
        if let Some(old) = self.model.take() {
            old.delete(&self.gl);
        }
        self.ripples.clear();
        self.wobble = None;
        self.displaced = false;
        self.rotor_angle = 0.0;
        self.model = Model::new(&self.gl, body, self.radius);
        self.azimuth_vel = 0.0;
        if self.reduced {
            (self.azimuth, self.settle_to) = (HOME_AZIMUTH, None);
        } else {
            self.azimuth = HOME_AZIMUTH - 0.85;
            self.settle_to = Some((HOME_AZIMUTH, self.elevation));
        }
        self.last_azimuth = self.azimuth;
    }

    pub fn grab(&mut self) {
        self.dragging = true;
        self.settle_to = None;
        (self.azimuth_vel, self.elevation_vel) = (0.0, 0.0);
    }

    pub fn drag(&mut self, dx: f64, dy: f64) {
        self.azimuth += dx * AZIMUTH_PER_PX;
        self.elevation = rubber_band(self.elevation + dy * ELEVATION_PER_PX, ELEVATION_MIN, ELEVATION_MAX);
    }

    pub fn release(&mut self, vx: f64, vy: f64) {
        self.dragging = false;
        (self.azimuth_vel, self.elevation_vel) = (vx * AZIMUTH_PER_PX, vy * ELEVATION_PER_PX);
        let coast = if self.reduced { 0.0 } else { vx * AZIMUTH_PER_PX / 1000.0 * COAST };
        self.settle_to = Some((self.azimuth + coast, self.elevation.clamp(ELEVATION_MIN, ELEVATION_MAX)));
    }

    fn go(&mut self, target: (f64, f64)) {
        if self.reduced {
            (self.azimuth, self.elevation) = target;
            self.settle_to = None;
        } else {
            self.settle_to = Some(target);
        }
    }

    fn stop(&mut self) {
        self.dragging = false;
        (self.azimuth_vel, self.elevation_vel) = (0.0, 0.0);
    }

    pub fn home(&mut self) {
        self.stop();
        // The short way round.
        let laps = ((self.azimuth - HOME_AZIMUTH) / TAU).round();
        self.go((HOME_AZIMUTH + laps * TAU, HOME_ELEVATION));
    }

    pub fn nudge(&mut self, by: f64) {
        self.stop();
        let (azimuth, elevation) = self.settle_to.unwrap_or((self.azimuth, self.elevation));
        self.go((azimuth + by, elevation.clamp(ELEVATION_MIN, ELEVATION_MAX)));
    }

    fn eye(&self) -> Eye {
        let half_v = (FOV * PI / 360.0).tan();
        let half_h = half_v * self.aspect;
        let aim = self.height * AIM_HEIGHT;
        let reach = (self.height - aim).max(aim);
        let distance = (self.radius / (half_h * FIT)).max(reach / (half_v * FIT));
        let at = [0.0, aim + distance * self.elevation.sin(), distance * self.elevation.cos()];
        let forward = unit(sub([0.0, aim, 0.0], at));
        let right = unit(cross(forward, [0.0, 1.0, 0.0]));
        Eye { at, right, up: cross(right, forward), forward }
    }

    /// Strikes the body at a point of the canvas, -1 to 1 each way.
    pub fn poke(&mut self, x: f64, y: f64) {
        if self.reduced {
            return;
        }
        let eye = self.eye();
        let Some(model) = &self.model else { return };
        let half = (FOV * PI / 360.0).tan();
        let ray = unit(add(eye.forward, add(scale(eye.right, x * half * self.aspect), scale(eye.up, y * half))));
        // Into the body's own frame: the rock undone, then the turntable.
        let [yaw, _, roll, _] = self.wobble.unwrap_or_default();
        let back = |v: V3| {
            let (s, c) = (-yaw).sin_cos();
            let v = [c * v[0] + s * v[2], v[1], -s * v[0] + c * v[2]];
            let (s, c) = (-roll).sin_cos();
            let v = [c * v[0] - s * v[1], s * v[0] + c * v[1], v[2]];
            let (s, c) = (-self.azimuth).sin_cos();
            [c * v[0] + s * v[2], v[1], -s * v[0] + c * v[2]]
        };
        let (from, ray) = (back(eye.at), back(ray));
        let mut nearest: Option<f64> = None;
        for triangle in model.hull.indices.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|k| model.positions[usize::from(triangle[k])]);
            let (e1, e2) = (sub(b, a), sub(c, a));
            let p = cross(ray, e2);
            let det = dot(e1, p);
            // Only faces toward the camera are struck.
            if det <= 1e-12 {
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
        let hit = unit(sub(add(from, scale(ray, distance)), model.hull.centre));
        let now = window().performance().map_or(0.0, |p| p.now()) / 1000.0;
        self.ripples.push((hit, now));
        // The impulse that would rock it one radian, scaled down.
        let off = WOBBLE.damped() * WOBBLE_RAD;
        let [yaw, v_yaw, roll, v_roll] = self.wobble.unwrap_or_default();
        self.wobble = Some([yaw, v_yaw - off * hit[0], roll, v_roll + off * hit[1]]);
    }

    /// Advances and draws one frame; true while anything still moves.
    pub fn frame(&mut self, now: f64) -> bool {
        if self.model.is_none() || self.gl.is_context_lost() {
            return false;
        }
        let dt = if self.last_frame > 0.0 { ((now - self.last_frame) / 1000.0).min(0.064) } else { 1.0 / 60.0 };
        self.last_frame = now;
        let mut moving = self.dragging;
        moving |= self.step_settle(dt);
        moving |= self.step_wobble(dt);
        // The disc turns as the body turns, and stops when it does.
        self.rotor_angle += (self.azimuth - self.last_azimuth) * 7.0;
        self.last_azimuth = self.azimuth;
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
        let Some(model) = &mut self.model else { return false };
        if self.ripples.is_empty() && !self.displaced {
            return false;
        }
        let mut waves = vec![0.0_f32; model.positions.len()];
        for (v, position) in model.positions.iter_mut().enumerate() {
            let sum: f64 = self
                .ripples
                .iter()
                .map(|&(ray, t0)| ripple(now - t0, dot(model.hull.rays[v], ray).clamp(-1.0, 1.0).acos()))
                .sum();
            *position = add(model.hull.rest[v], scale(model.hull.normals[v], sum * model.hull.radii[v]));
            waves[v] = (sum / RIPPLE_AMPLITUDE) as f32;
        }
        for (buffer, data) in [(&model.position, flat(&model.positions)), (&model.wave, waves)] {
            self.gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer.buffer));
            let array = js_sys::Float32Array::from(data.as_slice());
            self.gl.buffer_sub_data_with_i32_and_array_buffer_view(Gl::ARRAY_BUFFER, 0, &array);
        }
        self.displaced = !self.ripples.is_empty();
        self.displaced
    }

    fn matrix(&self, at: Option<&WebGlUniformLocation>, m: &M4) {
        let m = m.map(|v| v as f32);
        self.gl.uniform_matrix4fv_with_f32_array(at, false, &m);
    }

    fn draw(&self) {
        let Some(model) = &self.model else { return };
        let gl = &self.gl;
        gl.viewport(0, 0, self.canvas.width() as i32, self.canvas.height() as i32);
        gl.clear_color(0.0, 0.0, 0.0, 0.0);
        gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);
        gl.enable(Gl::BLEND);
        gl.blend_func_separate(Gl::SRC_ALPHA, Gl::ONE_MINUS_SRC_ALPHA, Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA);
        gl.depth_mask(false);

        let eye = self.eye();
        let (view, projection) = (eye.view(), perspective(self.aspect));
        let [yaw, _, roll, _] = self.wobble.unwrap_or_default();
        let wobbler = times(&view, &times(&turn_y(yaw), &turn_z(roll)));
        let turntable = times(&wobbler, &turn_y(self.azimuth));
        let paint = self.paint;

        let lines = |alpha: f32, matrix: &M4| {
            gl.use_program(Some(&self.cage.program));
            self.matrix(self.cage.projection.as_ref(), &projection);
            self.matrix(self.cage.model_view.as_ref(), matrix);
            if let [colour, crest, strength] = &self.cage.own[..] {
                gl.uniform3fv_with_f32_array(colour.as_ref(), &paint.ink);
                gl.uniform3fv_with_f32_array(crest.as_ref(), &paint.accent);
                gl.uniform1f(strength.as_ref(), alpha);
            }
        };
        let still_lines = |buffer: &Buffer| {
            attribute(gl, POSITION, buffer, 3);
            gl.disable_vertex_attrib_array(NORMAL);
            gl.disable_vertex_attrib_array(WAVE);
            gl.vertex_attrib1f(WAVE, 0.0);
            gl.draw_arrays(Gl::LINES, 0, buffer.count / 3);
        };

        lines(paint.parallel, &wobbler);
        still_lines(&model.ring);

        // The far side of the glass, then the near side over it.
        gl.use_program(Some(&self.glass.program));
        self.matrix(self.glass.projection.as_ref(), &projection);
        self.matrix(self.glass.model_view.as_ref(), &turntable);
        attribute(gl, POSITION, &model.position, 3);
        attribute(gl, NORMAL, &model.normal, 3);
        attribute(gl, WAVE, &model.wave, 1);
        gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&model.triangles.buffer));
        gl.enable(Gl::CULL_FACE);
        if let [ink, accent, mix, strength] = &self.glass.own[..] {
            gl.uniform3fv_with_f32_array(ink.as_ref(), &paint.ink);
            gl.uniform3fv_with_f32_array(accent.as_ref(), &paint.accent);
            gl.uniform1f(mix.as_ref(), model.accent);
            for (cull, share) in [(Gl::FRONT, 0.55), (Gl::BACK, 1.0)] {
                gl.cull_face(cull);
                gl.uniform1f(strength.as_ref(), share);
                gl.draw_elements_with_i32(Gl::TRIANGLES, model.triangles.count, Gl::UNSIGNED_SHORT, 0);
            }
        }
        gl.disable(Gl::CULL_FACE);
        gl.disable_vertex_attrib_array(NORMAL);

        for (buffer, alpha) in model.cage.iter().zip([paint.minor, paint.parallel, paint.major]) {
            lines(alpha, &turntable);
            attribute(gl, POSITION, &model.position, 3);
            attribute(gl, WAVE, &model.wave, 1);
            gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&buffer.buffer));
            gl.draw_elements_with_i32(Gl::LINES, buffer.count, Gl::UNSIGNED_SHORT, 0);
        }
        lines(paint.major, &turntable);
        still_lines(&model.wheels);
        if let Some((buffer, hub)) = &model.rotor {
            lines(paint.parallel, &times(&turntable, &times(&shift(*hub), &turn_y(self.rotor_angle))));
            still_lines(buffer);
        }
    }
}
