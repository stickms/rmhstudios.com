//! The tray of sewing notions to drag and throw (`components/venture-fx/webgl/momentum.ts`): six bodies in a shallow
//! box, drawn with WebGL. Where React lights them with three.js and a room to reflect, a small shader stands in. Not
//! under Still; without WebGL the list stays. The frames stop off screen, in a hidden tab and at rest.

use std::cell::RefCell;
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

use brand::{document, on, one, set_attr, window};
use wasm_bindgen::prelude::*;
use web_sys::{
    AddEventListenerOptions, Element, HtmlCanvasElement, PointerEvent, ResizeObserver, TouchEvent, WebGlBuffer,
    WebGlProgram, WebGlRenderingContext as Gl, WebGlUniformLocation,
};

use super::{child, create, now, set_style};
use crate::momentum_math::{self as math, Body, Pointer, V, World};

/// World height visible at z = 0.
const FIELD_H: f64 = 6.0;
const FOV: f64 = 35.0;
const DEPTH: f64 = 1.6;
const GRAVITY: f64 = 0.6;

/// Each notion: its radius as a fraction of the half field, colour, metalness, roughness and clearcoat.
const NOTIONS: [(f64, u32, f32, f32, f32); 6] = [
    (0.2, 0xd98c98, 0.2, 0.4, 0.4),
    (0.2, 0xd3e4d9, 0.1, 0.35, 0.4),
    (0.2, 0xa5624a, 1.0, 0.25, 0.4),
    (0.2, 0xfffaf3, 0.2, 0.2, 1.0),
    (0.18, 0xa5624a, 1.0, 0.2, 0.4),
    (0.2, 0x94414f, 0.3, 0.3, 0.4),
];

const VERTEX: &str = "
// The fragment shader reads u_cam too: its precision has to be the same.
precision highp float;
attribute vec3 a_pos; attribute vec3 a_normal;
uniform mat4 u_proj; uniform vec4 u_q; uniform vec3 u_at; uniform float u_r; uniform float u_cam;
varying vec3 v_n; varying vec3 v_p;
vec3 turn(vec4 q, vec3 v) { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }
void main() {
  v_p = u_at + turn(u_q, a_pos * u_r);
  v_n = turn(u_q, a_normal);
  gl_Position = u_proj * vec4(v_p - vec3(0.0, 0.0, u_cam), 1.0);
}";

const FRAGMENT: &str = "
precision highp float;
uniform vec3 u_colour; uniform vec3 u_look; uniform float u_cam;
varying vec3 v_n; varying vec3 v_p;
const float PI = 3.14159265;
vec3 room(vec3 d, float rough) {
  float soft = 0.06 + rough * rough;
  vec3 c = mix(vec3(0.16, 0.14, 0.15), vec3(0.75), smoothstep(-0.6, 0.9, d.y));
  c += vec3(2.6) * smoothstep(0.86 - soft, 0.97 + soft * 0.2, dot(d, normalize(vec3(-0.5, 0.8, 0.35))));
  c += vec3(1.6) * smoothstep(0.90 - soft, 0.98 + soft * 0.2, dot(d, normalize(vec3(0.9, 0.2, 0.4))));
  c += vec3(1.0) * smoothstep(0.88 - soft, 0.98 + soft * 0.2, dot(d, normalize(vec3(0.1, 0.1, 1.0))));
  return mix(c, vec3(0.55), rough * 0.5);
}
vec3 lobe(vec3 n, vec3 v, vec3 l, vec3 f0, float rough) {
  vec3 h = normalize(l + v);
  float a = max(rough * rough, 0.02), a2 = a * a;
  float nh = max(dot(n, h), 0.0), nl = max(dot(n, l), 0.0), nv = max(dot(n, v), 0.001);
  float d = nh * nh * (a2 - 1.0) + 1.0;
  float vis = 0.5 / max(nl * sqrt(nv * nv * (1.0 - a2) + a2) + nv * sqrt(nl * nl * (1.0 - a2) + a2), 0.0001);
  vec3 f = f0 + (1.0 - f0) * pow(1.0 - max(dot(v, h), 0.0), 5.0);
  return f * (a2 / (PI * d * d)) * vis * nl;
}
void main() {
  float metal = u_look.x, rough = u_look.y, coat = u_look.z;
  vec3 n = normalize(v_n), v = normalize(vec3(0.0, 0.0, u_cam) - v_p);
  if (dot(n, v) < 0.0) n = -n;
  vec3 albedo = pow(u_colour, vec3(2.2));
  vec3 diffuse = albedo * (1.0 - metal), f0 = mix(vec3(0.04), albedo, metal);
  vec3 sky = vec3(1.0, 0.925, 0.807), ground = vec3(0.023, 0.016, 0.028);
  vec3 key = normalize(vec3(-3.0, 5.0, 6.0)), rim = normalize(vec3(4.0, -2.0, -3.0));
  vec3 c = diffuse * mix(ground, sky, n.y * 0.5 + 0.5) * 0.9 / PI;
  c += diffuse * (max(dot(n, key), 0.0) * 2.2 + max(dot(n, rim), 0.0) * 1.1 * sky) / PI;
  c += lobe(n, v, key, f0, rough) * 2.2 + lobe(n, v, rim, f0, rough) * 1.1 * sky;
  c += diffuse * room(n, 1.0) * 0.6;
  float nv = max(dot(n, v), 0.0);
  c += room(reflect(-v, n), rough) * (f0 + (max(vec3(1.0 - rough), f0) - f0) * pow(1.0 - nv, 5.0));
  float fc = 0.04 + 0.96 * pow(1.0 - nv, 5.0);
  c = c * (1.0 - coat * fc) + coat * (room(reflect(-v, n), 0.2) * fc + lobe(n, v, key, vec3(0.04), 0.2) * 2.2);
  c /= 0.6;
  c = (c * (c + 0.0245786) - 0.000090537) / (c * (0.983729 * c + 0.4329510) + 0.238081);
  gl_FragColor = vec4(pow(clamp(c, 0.0, 1.0), vec3(1.0 / 2.2)), 1.0);
}";

/// Triangles as `[x, y, z, nx, ny, nz]` for each corner.
type Mesh = Vec<f32>;

fn corner(mesh: &mut Mesh, p: V, n: V) {
    mesh.extend(p.iter().chain(&n).map(|c| *c as f32));
}

/// The quads of a grid of `rows` by `columns`, from the point and normal at each crossing.
fn grid(mesh: &mut Mesh, rows: usize, columns: usize, at: impl Fn(usize, usize) -> (V, V)) {
    for i in 0..rows {
        for j in 0..columns {
            for (a, b) in [(i, j), (i + 1, j), (i, j + 1), (i + 1, j), (i + 1, j + 1), (i, j + 1)] {
                let (p, n) = at(a, b);
                corner(mesh, p, n);
            }
        }
    }
}

/// A surface turned about the y axis from a profile of `(radius, y, normal out, normal up)`; each strip is its own.
fn turned(strips: &[&[[f64; 4]]], around: usize) -> Mesh {
    let mut mesh = Mesh::new();
    for profile in strips {
        grid(&mut mesh, profile.len() - 1, around, |i, j| {
            let [r, y, out, up] = profile[i];
            let (s, c) = (j as f64 / around as f64 * TAU).sin_cos();
            ([r * s, y, r * c], [out * s, up, out * c])
        });
    }
    mesh
}

/// Spool (cylinder), thimble (cone), tape ring (torus), pearl (sphere), stud (octahedron), needle case (capsule).
fn mesh(kind: usize) -> Mesh {
    match kind {
        0 => turned(
            &[
                &[[0.0, 0.65, 0.0, 1.0], [0.7, 0.65, 0.0, 1.0]],
                &[[0.7, 0.65, 1.0, 0.0], [0.7, -0.65, 1.0, 0.0]],
                &[[0.7, -0.65, 0.0, -1.0], [0.0, -0.65, 0.0, -1.0]],
            ],
            40,
        ),
        1 => {
            let slant = 0.8f64.hypot(1.5);
            let (out, up) = (1.5 / slant, 0.8 / slant);
            turned(
                &[&[[0.0, 0.75, out, up], [0.8, -0.75, out, up]], &[[0.8, -0.75, 0.0, -1.0], [0.0, -0.75, 0.0, -1.0]]],
                40,
            )
        }
        2 => {
            let mut mesh = Mesh::new();
            grid(&mut mesh, 24, 64, |i, j| {
                let (ts, tc) = (i as f64 / 24.0 * TAU).sin_cos();
                let (rs, rc) = (j as f64 / 64.0 * TAU).sin_cos();
                let r = 0.68 + 0.3 * tc;
                ([r * rc, r * rs, 0.3 * ts], [tc * rc, tc * rs, ts])
            });
            mesh
        }
        3 => {
            let profile: Vec<[f64; 4]> = (0..=32)
                .map(|i| {
                    let (s, c) = (i as f64 / 32.0 * PI).sin_cos();
                    [s, c, s, c]
                })
                .collect();
            turned(&[&profile], 48)
        }
        4 => {
            let mut mesh = Mesh::new();
            let third = 1.0 / 3f64.sqrt();
            for x in [-1.0, 1.0] {
                for y in [-1.0, 1.0] {
                    for z in [-1.0, 1.0] {
                        let n = [x * third, y * third, z * third];
                        for p in [[x, 0.0, 0.0], [0.0, y, 0.0], [0.0, 0.0, z]] {
                            corner(&mut mesh, p, n);
                        }
                    }
                }
            }
            mesh
        }
        _ => {
            let cap = |i: usize, from: f64, y: f64| {
                let (s, c) = (from + i as f64 / 8.0 * PI / 2.0).sin_cos();
                [0.5 * s, y + 0.5 * c, s, c]
            };
            let mut profile: Vec<[f64; 4]> = (0..=8).map(|i| cap(i, 0.0, 0.45)).collect();
            profile.extend((0..=8).map(|i| cap(i, PI / 2.0, -0.45)));
            turned(&[&profile], 24)
        }
    }
}

struct Press {
    id: i32,
    at: f64,
    client: (f64, f64),
    /// The body struck and the point of it.
    hit: Option<(usize, V)>,
}

struct Field {
    host: Element,
    canvas: HtmlCanvasElement,
    gl: Gl,
    meshes: Vec<(WebGlBuffer, i32)>,
    uniforms: [Option<WebGlUniformLocation>; 7],
    bodies: Vec<Body>,
    world: World,
    aspect: f64,
    cam: f64,
    /// Homes as fractions of each axis's free travel, so a resize keeps the composition.
    fractions: Vec<V>,
    drag: Option<(usize, V)>,
    offset: (f64, f64),
    pointer: Pointer,
    pointer_seen: f64,
    press: Option<Press>,
    samples: Vec<(f64, V)>,
    quiet: f64,
    last: f64,
    drawn: u32,
    running: bool,
    resting: bool,
    visible: bool,
}

fn seconds() -> f64 {
    now() / 1000.0
}

impl Field {
    fn layout(&mut self) {
        let first = self.fractions.is_empty();
        let half = self.world.bounds[0].min(self.world.bounds[1]);
        for (b, notion) in self.bodies.iter_mut().zip(NOTIONS) {
            let r = (notion.0 * half).max(0.08);
            b.m = (r * r * r) / (half * half * half) + 0.05;
            b.r = r;
        }
        let bounds = self.world.bounds;
        if first {
            let radii: Vec<f64> = self.bodies.iter().map(|b| b.r).collect();
            let spots = math::scatter(&radii, bounds, math::mulberry32(7));
            self.fractions = spots
                .iter()
                .zip(&radii)
                .map(|(s, r)| std::array::from_fn(|i| s[i] / (bounds[i] - r).max(1e-6)))
                .collect();
        }
        for (i, (b, f)) in self.bodies.iter_mut().zip(&self.fractions).enumerate() {
            let home: V = std::array::from_fn(|k| f[k] * (bounds[k] - b.r).max(0.0));
            if first {
                b.p = home;
                b.w[0] = (i % 3) as f64 - 1.0;
                b.w[1] = ((i + 1) % 3) as f64 - 1.0;
            } else {
                for (k, half) in bounds.iter().enumerate().take(2) {
                    b.p[k] = b.p[k].min(half - b.r).max(-half + b.r);
                }
            }
            b.home = home;
        }
    }

    fn resize(&mut self) {
        let (w, h) = (f64::from(self.host.client_width()), f64::from(self.host.client_height()));
        if w < 1.0 || h < 1.0 {
            return;
        }
        let ratio = if brand::matches("(max-width: 768px)") { 1.0 } else { window().device_pixel_ratio().min(1.5) };
        self.canvas.set_width((w * ratio) as u32);
        self.canvas.set_height((h * ratio) as u32);
        self.gl.viewport(0, 0, (w * ratio) as i32, (h * ratio) as i32);
        self.aspect = w / h;
        let wall = (self.cam - DEPTH) / self.cam;
        self.world.bounds = [(FIELD_H / 2.0) * self.aspect * wall, (FIELD_H / 2.0) * wall, DEPTH];
        self.layout();
    }

    /// The direction of the sight line through a point of the window.
    fn ray(&self, x: f64, y: f64) -> V {
        let r = self.host.get_bounding_client_rect();
        let tan = (FOV * PI / 360.0).tan();
        let d = [
            (((x - r.left()) / r.width()) * 2.0 - 1.0) * tan * self.aspect,
            -(((y - r.top()) / r.height()) * 2.0 - 1.0) * tan,
            -1.0,
        ];
        math::scaled(d, 1.0 / math::dot(d, d).sqrt())
    }

    /// Where a sight line meets the plane z = `z`.
    fn on_plane(&self, d: V, z: f64) -> (f64, f64) {
        let t = (z - self.cam) / d[2];
        (d[0] * t, d[1] * t)
    }

    /// The nearest body a sight line strikes, and where.
    fn pick(&self, x: f64, y: f64) -> Option<(usize, V)> {
        let d = self.ray(x, y);
        let o = [0.0, 0.0, self.cam];
        let strikes = self.bodies.iter().enumerate().filter_map(|(i, b)| {
            let to = math::sub(b.p, o);
            let along = math::dot(to, d);
            let off = math::dot(to, to) - along * along;
            (off <= b.r * b.r).then(|| (i, along - (b.r * b.r - off).sqrt()))
        });
        let (i, t) = strikes.min_by(|a, b| a.1.total_cmp(&b.1))?;
        Some((i, [d[0] * t, d[1] * t, self.cam + d[2] * t]))
    }

    fn down(&mut self, e: &PointerEvent) {
        if e.pointer_type() == "mouse" && e.button() != 0 {
            return;
        }
        let client = (f64::from(e.client_x()), f64::from(e.client_y()));
        let hit = self.pick(client.0, client.1);
        self.press = Some(Press { id: e.pointer_id(), at: seconds(), client, hit });
        let Some((i, _)) = hit else { return };
        let p = self.bodies[i].p;
        let at = self.on_plane(self.ray(client.0, client.1), p[2]);
        self.offset = (p[0] - at.0, p[1] - at.1);
        self.drag = Some((i, p));
        self.samples.clear();
        self.samples.push((seconds(), p));
        let _ = self.host.set_pointer_capture(e.pointer_id());
        let _ = self.host.class_list().add_1("vfx-is-dragging");
        math::wake(&mut self.bodies);
    }

    /// Whether the field has something new to show.
    fn moved(&mut self, e: &PointerEvent) -> bool {
        let (x, y) = (f64::from(e.client_x()), f64::from(e.client_y()));
        if let (Some((i, _)), Some(press)) = (self.drag, &self.press)
            && press.id == e.pointer_id()
        {
            let b = self.bodies[i];
            let p = self.on_plane(self.ray(x, y), b.p[2]);
            let within = |v: f64, k: usize| v.min(self.world.bounds[k] - b.r).max(-self.world.bounds[k] + b.r);
            let to = [within(p.0 + self.offset.0, 0), within(p.1 + self.offset.1, 1), b.p[2]];
            self.drag = Some((i, to));
            self.samples.push((seconds(), to));
            if self.samples.len() > 12 {
                self.samples.remove(0);
            }
            return true;
        }
        if e.pointer_type() != "mouse" || !brand::matches("(pointer: fine)") {
            return false;
        }
        let cursor = if self.pick(x, y).is_some() { "grab" } else { "" };
        set_style(&self.host, "cursor", cursor);
        let p = self.on_plane(self.ray(x, y), 0.0);
        let t = seconds();
        let since = t - self.pointer_seen;
        let dt = since.max(1.0 / 240.0);
        self.pointer.v =
            if since < 0.2 { [(p.0 - self.pointer.p[0]) / dt, (p.1 - self.pointer.p[1]) / dt, 0.0] } else { [0.0; 3] };
        self.pointer.p = [p.0, p.1, 0.0];
        self.pointer.active = true;
        self.pointer_seen = t;
        math::wake(&mut self.bodies);
        true
    }

    fn up(&mut self, e: &PointerEvent) -> bool {
        if self.press.as_ref().is_none_or(|p| p.id != e.pointer_id()) {
            return false;
        }
        let Some(press) = self.press.take() else { return false };
        let t = seconds();
        let (x, y) = (f64::from(e.client_x()), f64::from(e.client_y()));
        let tap =
            e.type_() != "pointercancel" && (x - press.client.0).hypot(y - press.client.1) < 6.0 && t - press.at < 0.3;
        if self.host.has_pointer_capture(e.pointer_id()) {
            let _ = self.host.release_pointer_capture(e.pointer_id());
        }
        let _ = self.host.class_list().remove_1("vfx-is-dragging");
        let d = self.ray(x, y);
        if let Some((i, at)) = press.hit {
            let b = &mut self.bodies[i];
            if tap {
                // A strike: along the sight line from the point struck, with a lift, so it spins away.
                let j = b.m * 6.0;
                b.impulse([d[0] * j, d[1] * j + b.m * 2.5, d[2] * j * 0.4], at);
            } else {
                let v = math::throw_velocity(&self.samples, t);
                b.v = v;
                b.w[2] += -v[0] * 0.6 / b.r.max(0.2);
                b.w[0] += v[1] * 0.6 / b.r.max(0.2);
            }
        } else if tap {
            // A tap on empty space pushes what is near away.
            let p = self.on_plane(d, 0.0);
            for b in &mut self.bodies {
                let (dx, dy) = (b.p[0] - p.0, b.p[1] - p.1);
                let far = dx.hypot(dy);
                if !(1e-6..=2.2).contains(&far) {
                    continue;
                }
                let k = (1.0 - far / 2.2) * b.m * 5.0;
                let at = b.p;
                b.impulse([(dx / far) * k, (dy / far) * k, 0.0], at);
            }
        }
        self.drag = None;
        math::wake(&mut self.bodies);
        true
    }

    /// One frame. False once everything has been at rest for a while.
    fn frame(&mut self, dt: f64) -> bool {
        if self.pointer.active && seconds() - self.pointer_seen > 0.12 {
            self.pointer.active = false;
        }
        let energy = math::step(&mut self.bodies, dt, &self.world, self.drag, &self.pointer);
        self.render();
        let still = energy < 2e-4 && self.drag.is_none() && !self.pointer.active;
        self.quiet = if still { self.quiet + dt } else { 0.0 };
        self.quiet < 0.6
    }

    fn render(&self) {
        let gl = &self.gl;
        gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);
        let [proj, q, at, r, cam, colour, look] = &self.uniforms;
        let f = 1.0 / (FOV * PI / 360.0).tan();
        let (near, far) = (0.1, 100.0);
        let mut m = [0f32; 16];
        m[0] = (f / self.aspect) as f32;
        m[5] = f as f32;
        m[10] = ((far + near) / (near - far)) as f32;
        m[11] = -1.0;
        m[14] = ((2.0 * far * near) / (near - far)) as f32;
        gl.uniform_matrix4fv_with_f32_array(proj.as_ref(), false, &m);
        gl.uniform1f(cam.as_ref(), self.cam as f32);
        for ((b, notion), (buffer, count)) in self.bodies.iter().zip(NOTIONS).zip(&self.meshes) {
            gl.bind_buffer(Gl::ARRAY_BUFFER, Some(buffer));
            gl.vertex_attrib_pointer_with_i32(0, 3, Gl::FLOAT, false, 24, 0);
            gl.vertex_attrib_pointer_with_i32(1, 3, Gl::FLOAT, false, 24, 12);
            let [x, y, z, w] = b.q.map(|c| c as f32);
            gl.uniform4f(q.as_ref(), x, y, z, w);
            gl.uniform3f(at.as_ref(), b.p[0] as f32, b.p[1] as f32, b.p[2] as f32);
            gl.uniform1f(r.as_ref(), b.r as f32);
            let channel = |shift: u32| ((notion.1 >> shift) & 0xff) as f32 / 255.0;
            gl.uniform3f(colour.as_ref(), channel(16), channel(8), channel(0));
            gl.uniform3f(look.as_ref(), notion.2, notion.3, notion.4);
            gl.draw_arrays(Gl::TRIANGLES, 0, *count);
        }
    }
}

fn program(gl: &Gl) -> Option<WebGlProgram> {
    let program = gl.create_program()?;
    for (kind, source) in [(Gl::VERTEX_SHADER, VERTEX), (Gl::FRAGMENT_SHADER, FRAGMENT)] {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(&shader, source);
        gl.compile_shader(&shader);
        gl.attach_shader(&program, &shader);
    }
    gl.bind_attrib_location(&program, 0, "a_pos");
    gl.bind_attrib_location(&program, 1, "a_normal");
    gl.link_program(&program);
    gl.get_program_parameter(&program, Gl::LINK_STATUS).as_bool()?.then_some(program)
}

/// The field on a canvas of its own. None when WebGL cannot be had.
fn build(host: &Element) -> Option<Field> {
    let canvas: HtmlCanvasElement = create("canvas", "vfx-canvas vfx-mom-canvas")?.dyn_into().ok()?;
    set_attr(&canvas, "aria-hidden", Some("true"));
    let gl: Gl = canvas.get_context("webgl").ok()??.dyn_into().ok()?;
    let program = program(&gl)?;
    gl.use_program(Some(&program));
    gl.enable(Gl::DEPTH_TEST);
    gl.clear_color(0.0, 0.0, 0.0, 0.0);
    gl.enable_vertex_attrib_array(0);
    gl.enable_vertex_attrib_array(1);
    let meshes = (0..NOTIONS.len())
        .map(|i| {
            let data = mesh(i);
            let buffer = gl.create_buffer()?;
            gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer));
            gl.buffer_data_with_array_buffer_view(
                Gl::ARRAY_BUFFER,
                &js_sys::Float32Array::from(data.as_slice()),
                Gl::STATIC_DRAW,
            );
            Some((buffer, (data.len() / 6) as i32))
        })
        .collect::<Option<Vec<_>>>()?;
    let uniforms = ["u_proj", "u_q", "u_at", "u_r", "u_cam", "u_colour", "u_look"]
        .map(|name| gl.get_uniform_location(&program, name));
    Some(Field {
        host: host.clone(),
        canvas,
        gl,
        meshes,
        uniforms,
        bodies: NOTIONS.iter().map(|_| Body::new(0.5)).collect(),
        world: World {
            gravity: [0.0, -GRAVITY * 19.6, 0.0],
            tether: 0.0,
            drag: 1.1,
            spin_drag: 0.9,
            restitution: 0.62,
            friction: 0.25,
            bounds: [5.0, 3.0, DEPTH],
        },
        aspect: 1.0,
        cam: FIELD_H / 2.0 / (FOV * PI / 360.0).tan(),
        fractions: Vec::new(),
        drag: None,
        offset: (0.0, 0.0),
        pointer: Pointer { r: 0.35, ..Pointer::default() },
        pointer_seen: -10.0,
        press: None,
        samples: Vec::new(),
        quiet: 0.0,
        last: 0.0,
        drawn: 0,
        running: false,
        resting: false,
        visible: true,
    })
}

type Shared = Rc<RefCell<Field>>;

fn run(field: &Shared) {
    {
        let mut f = field.borrow_mut();
        if f.running || f.resting || !f.visible || document().hidden() {
            return;
        }
        f.running = true;
        f.last = seconds();
    }
    tick(field.clone());
}

fn tick(field: Shared) {
    brand::frame(move |_| {
        let go = {
            let mut f = field.borrow_mut();
            let t = seconds();
            let dt = (t - f.last).min(0.05);
            f.last = t;
            let more = f.frame(dt);
            if f.drawn < 2 {
                f.drawn += 1;
                if f.drawn == 2 {
                    set_attr(&f.canvas, "data-live", Some("true"));
                }
            }
            f.resting = !more && f.drawn >= 2;
            f.running = !f.resting && f.visible && !document().hidden();
            f.running
        };
        if go {
            tick(field);
        }
    });
}

fn wake(field: &Shared) {
    field.borrow_mut().resting = false;
    run(field);
}

fn listen(field: &Shared, host: &Element) {
    let touch = Closure::<dyn FnMut(TouchEvent)>::new({
        let field = field.clone();
        move |e: TouchEvent| {
            let touches = e.touches();
            if touches.length() == 1
                && let Some(t) = touches.get(0)
                && field.borrow().pick(f64::from(t.client_x()), f64::from(t.client_y())).is_some()
            {
                e.prevent_default();
            }
        }
    });
    let options = AddEventListenerOptions::new();
    options.set_passive(false);
    let _ = host.add_event_listener_with_callback_and_add_event_listener_options(
        "touchstart",
        touch.as_ref().unchecked_ref(),
        &options,
    );
    touch.forget();
    for name in ["pointerdown", "pointermove", "pointerup", "pointercancel"] {
        let field = field.clone();
        on(host, name, move |e| {
            let Some(e) = e.dyn_ref::<PointerEvent>() else { return };
            let news = match name {
                "pointerdown" => {
                    field.borrow_mut().down(e);
                    field.borrow().drag.is_some()
                }
                "pointermove" => field.borrow_mut().moved(e),
                _ => field.borrow_mut().up(e),
            };
            if news {
                wake(&field);
            }
        });
    }
    on(host, "pointerleave", {
        let field = field.clone();
        move |_| {
            let mut f = field.borrow_mut();
            f.pointer.active = false;
            set_style(&f.host, "cursor", "");
        }
    });
}

fn begin(root: &Element, host: &Element) -> Option<Shared> {
    let field = build(host)?;
    let canvas = field.canvas.clone();
    let fallback = child(host, ".vfx-mom-fallback");
    host.append_child(&canvas).ok()?;
    let field = Rc::new(RefCell::new(field));
    listen(&field, host);
    on(&canvas, "webglcontextlost", {
        let (field, root, host, canvas, fallback) =
            (field.clone(), root.clone(), host.clone(), canvas.clone(), fallback.clone());
        move |e| {
            e.prevent_default();
            field.borrow_mut().visible = false;
            canvas.remove();
            let _ = root.class_list().remove_1("vfx-is-live");
            if let Some(fallback) = &fallback {
                let _ = host.append_child(fallback);
            }
        }
    });
    let resized = Closure::<dyn FnMut()>::new({
        let field = field.clone();
        move || {
            field.borrow_mut().resize();
            wake(&field);
        }
    });
    if let Ok(observer) = ResizeObserver::new(resized.as_ref().unchecked_ref()) {
        observer.observe(host);
    }
    resized.forget();
    on(&document(), "visibilitychange", {
        let field = field.clone();
        move |_| run(&field)
    });
    field.borrow_mut().resize();
    let _ = root.class_list().add_1("vfx-is-live");
    if let Some(fallback) = fallback {
        fallback.remove();
    }
    Some(field)
}

pub fn start() {
    let Some(root) = one(".vfx-mom") else { return };
    let Some(host) = child(&root, ".vfx-mom-stage") else { return };
    if brand::still() {
        return;
    }
    // Nothing is made until the tray is near the window, and then only once.
    let mut field: Option<Shared> = None;
    let mut tried = false;
    brand::observe(std::slice::from_ref(&root), "250px 0px", {
        let root = root.clone();
        move |_, seen| {
            if seen && !tried {
                tried = true;
                field = begin(&root, &host);
            }
            if let Some(field) = &field {
                field.borrow_mut().visible = seen;
                run(field);
            }
        }
    });
}
