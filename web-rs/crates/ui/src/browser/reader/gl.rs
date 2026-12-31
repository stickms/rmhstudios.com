//! The open book's WebGL: flat pages, the leaf as a sheet that cannot stretch, and its shadow. The sums are those of
//! `components/library/BookCanvas.tsx`, shader for shader, without three.js.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, WebGlProgram, WebGlRenderingContext as Gl, WebGlShader, WebGlTexture, WebGlUniformLocation,
};

use super::js;
use crate::calc::reader::look::{MAX_PICTURES, PictureBox, parse_hex};

/// A page drawn and ready: a canvas the GPU takes as it is.
pub struct PageImage {
    pub id: u32,
    pub canvas: HtmlCanvasElement,
    /// Where its pictures are, which keep their colours under a theme.
    pub pictures: Vec<PictureBox>,
}

thread_local!(static IMAGES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });

impl PageImage {
    pub fn new(canvas: HtmlCanvasElement, pictures: Vec<PictureBox>) -> Rc<Self> {
        let id = IMAGES.with(|n| {
            n.set(n.get() + 1);
            n.get()
        });
        Rc::new(Self { id, canvas, pictures })
    }
}

const COLUMNS: u16 = 64;
const ROWS: u16 = 4;
/// Textures not drawn for this many frames are let go.
const KEEP_FRAMES: u32 = 120;

const SHAPE: &str = r"
uniform mediump float uProgress, uBend, uTilt, uW, uSide;
vec3 leafPoint(float s, float y, out float theta) {
  float mean = uProgress * 3.14159265;
  float k = clamp(1.0 + uTilt * y * 2.2, 0.0, 2.2);
  float halfBend = uBend * k * sin(mean);
  float ah = mean - halfBend;
  float b = 2.0 * halfBend;
  theta = ah + b * s / uW;
  float X;
  float Z;
  if (abs(b) < 0.001) { X = s * cos(ah); Z = s * sin(ah); }
  else { X = (uW / b) * (sin(theta) - sin(ah)); Z = (uW / b) * (cos(ah) - cos(theta)); }
  return vec3(uSide * X, y, Z);
}
";

/// `uMode`: 0 a page at rest, 1 the leaf, 2 its shadow.
const VERTEX: &str = r"
attribute vec2 aAt;
uniform mediump int uMode;
uniform mediump float uCx, uZ, uGroup, uSpan;
uniform mediump vec3 uView;
varying mediump vec2 vUv;
varying mediump vec2 vP;
varying mediump float vSpine, vLit, vLift;
void main() {
  vec3 p;
  vUv = vec2(aAt.x, aAt.y + 0.5);
  vSpine = 1.0; vLit = 0.92; vLift = 0.0; vP = vec2(0.0);
  if (uMode == 0) {
    p = vec3((aAt.x - 0.5) * uW + uCx, aAt.y, 0.0);
    vSpine = uSide > 0.0 ? aAt.x : 1.0 - aAt.x;
  } else if (uMode == 1) {
    float s = uSide > 0.0 ? aAt.x * uW : (1.0 - aAt.x) * uW;
    float theta;
    p = leafPoint(s, aAt.y, theta);
    p.z += uZ;
    vSpine = s / uW;
    vLit = dot(vec2(-uSide * sin(theta), cos(theta)), normalize(vec2(-0.4, 0.92)));
    vLift = sin(uProgress * 3.14159265);
  } else {
    vP = vec2((aAt.x - 0.5) * uSpan + uCx, aAt.y);
    p = vec3(vP, uZ - 0.0008);
  }
  float w = (uView.z - p.z) / uView.z;
  gl_Position = vec4((p.x + uGroup) / uView.x, p.y / uView.y, -p.z * 0.25 * w, w);
}
";

const FRAGMENT: &str = r"
uniform mediump int uMode;
uniform sampler2D uMap;
uniform mediump float uHasMap, uMirror, uInk, uOpacity, uHasL, uHasR;
uniform mediump vec3 uPaper, uText, uBlank;
uniform mediump vec4 uPicture[PICTURES];
varying mediump vec2 vUv;
varying mediump vec2 vP;
varying mediump float vSpine, vLit, vLift;
void main() {
  if (uMode == 2) {
    float lift = smoothstep(0.0, 0.8, sin(uProgress * 3.14159265));
    float shade = 0.0;
    for (int i = 0; i < 24; i++) {
      float s = (float(i) + 0.5) / 24.0 * uW;
      float th;
      vec3 q = leafPoint(s, vP.y, th);
      float near = 1.0 - smoothstep(0.0, 0.07 + 0.3 * q.z, abs(q.x - vP.x));
      shade = max(shade, near * exp(-q.z * 3.4));
    }
    float onPaper = vP.x < 0.0 ? uHasL : uHasR;
    gl_FragColor = vec4(0.0, 0.0, 0.0, shade * lift * onPaper * 0.3);
    return;
  }
  vec2 uv = vec2(mix(vUv.x, 1.0 - vUv.x, uMirror), vUv.y);
  vec3 c = uHasMap > 0.5 ? texture2D(uMap, uv).rgb : uBlank;
  if (uInk > 0.5) {
    vec3 own = c;
    float light = dot(own, vec3(0.2126, 0.7152, 0.0722));
    vec3 inked = clamp(mix(uText, uPaper, light) + (own - light) * 0.85, 0.0, 1.0);
    if (uHasMap > 0.5) {
      vec2 at = vec2(uv.x, 1.0 - uv.y);
      float picture = 0.0;
      for (int i = 0; i < PICTURES; i++) {
        vec4 b = uPicture[i];
        if (at.x >= b.x && at.y >= b.y && at.x <= b.z && at.y <= b.w) picture = 1.0;
      }
      vec3 kept = dot(uPaper, vec3(0.2126, 0.7152, 0.0722)) > 0.66 ? own * uPaper : own;
      inked = mix(inked, kept, picture);
    }
    c = inked;
  }
  float gutter = mix(1.0, mix(0.88, 1.0, smoothstep(0.0, 0.07, vSpine)), vLift);
  float lit = mix(1.0, mix(0.72, 1.0, clamp(abs(vLit) / 0.92, 0.0, 1.0)), vLift);
  gl_FragColor = vec4(c * gutter * lit * uOpacity, uOpacity);
}
";

/// The paper's colours for a theme: page and text. None shows the pages as printed.
pub type Ink = Option<(String, String)>;

#[derive(Clone)]
pub struct Sheet {
    pub image: Option<Rc<PageImage>>,
    /// The colour of a page not drawn yet.
    pub blank: String,
}

pub struct Flat {
    pub sheet: Sheet,
    pub cx: f32,
    /// +1 the right page, -1 the left.
    pub side: f32,
}

pub struct Leaf {
    pub front: Sheet,
    pub back: Sheet,
    pub side: f32,
    pub progress: f32,
    pub bend: f32,
    pub tilt: f32,
    pub z: f32,
    pub back_opacity: f32,
}

pub struct Scene {
    pub aspect: f32,
    pub single: bool,
    pub group: f32,
    /// Half the width and height of what the camera sees at the page, and its distance.
    pub view: [f32; 3],
    pub flats: Vec<Flat>,
    /// Oldest first.
    pub leaves: Vec<Leaf>,
    pub has_left: bool,
    pub has_right: bool,
}

struct Uniforms(HashMap<&'static str, WebGlUniformLocation>);

pub struct Renderer {
    gl: Gl,
    uniforms: Uniforms,
    textures: RefCell<HashMap<u32, (WebGlTexture, u32)>>,
    frames: std::cell::Cell<u32>,
    indices: i32,
    ratio_max: i32,
}

const NAMES: [&str; 18] = [
    "uMode",
    "uCx",
    "uZ",
    "uGroup",
    "uSpan",
    "uView",
    "uProgress",
    "uBend",
    "uTilt",
    "uW",
    "uSide",
    "uHasMap",
    "uMirror",
    "uInk",
    "uOpacity",
    "uHasL",
    "uHasR",
    "uPaper",
];

fn shader(gl: &Gl, kind: u32, source: &str) -> Option<WebGlShader> {
    let shader = gl.create_shader(kind)?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);
    Some(shader)
}

fn program(gl: &Gl) -> Option<WebGlProgram> {
    let program = gl.create_program()?;
    let pictures = MAX_PICTURES.to_string();
    let head = "precision mediump float;\n";
    let vertex = ["precision highp float;\n", SHAPE, VERTEX].concat();
    let fragment = [head, SHAPE, &FRAGMENT.replace("PICTURES", &pictures)].concat();
    gl.attach_shader(&program, &shader(gl, Gl::VERTEX_SHADER, &vertex)?);
    gl.attach_shader(&program, &shader(gl, Gl::FRAGMENT_SHADER, &fragment)?);
    gl.link_program(&program);
    gl.get_program_parameter(&program, Gl::LINK_STATUS).as_bool().unwrap_or(false).then_some(program)
}

impl Renderer {
    /// None where the browser gives no WebGL.
    pub fn new(canvas: &HtmlCanvasElement) -> Option<Self> {
        let options = js::object(&[
            ("alpha", true.into()),
            ("antialias", true.into()),
            ("premultipliedAlpha", true.into()),
            ("powerPreference", "high-performance".into()),
        ]);
        let gl: Gl = canvas.get_context_with_context_options("webgl", &options).ok()??.unchecked_into();
        let program = program(&gl)?;
        gl.use_program(Some(&program));

        let mut points = Vec::new();
        for row in 0..=ROWS {
            for column in 0..=COLUMNS {
                points.push(f32::from(column) / f32::from(COLUMNS));
                points.push(f32::from(row) / f32::from(ROWS) - 0.5);
            }
        }
        let mut indices: Vec<u16> = Vec::new();
        let at = |column: u16, row: u16| row * (COLUMNS + 1) + column;
        for row in 0..ROWS {
            for column in 0..COLUMNS {
                let (a, b) = (at(column, row), at(column + 1, row));
                let (c, d) = (at(column + 1, row + 1), at(column, row + 1));
                indices.extend([a, b, c, a, c, d]);
            }
        }
        let buffer = |target: u32, data: &JsValue| {
            let buffer = gl.create_buffer();
            gl.bind_buffer(target, buffer.as_ref());
            gl.buffer_data_with_array_buffer_view(target, data.unchecked_ref(), Gl::STATIC_DRAW);
        };
        buffer(Gl::ARRAY_BUFFER, &js_sys::Float32Array::from(points.as_slice()).into());
        buffer(Gl::ELEMENT_ARRAY_BUFFER, &js_sys::Uint16Array::from(indices.as_slice()).into());
        let position = gl.get_attrib_location(&program, "aAt").max(0) as u32;
        gl.enable_vertex_attrib_array(position);
        gl.vertex_attrib_pointer_with_i32(position, 2, Gl::FLOAT, false, 0, 0);

        let mut uniforms = HashMap::new();
        for name in NAMES.into_iter().chain(["uText", "uBlank", "uPicture"]) {
            if let Some(at) = gl.get_uniform_location(&program, name) {
                uniforms.insert(name, at);
            }
        }
        gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, 1);
        let ratio_max = gl.get_parameter(Gl::MAX_TEXTURE_SIZE).ok().and_then(|v| v.as_f64()).unwrap_or(4096.0) as i32;
        Some(Self {
            gl,
            uniforms: Uniforms(uniforms),
            textures: RefCell::default(),
            frames: Default::default(),
            indices: indices.len() as i32,
            ratio_max,
        })
    }

    /// The widest page raster the GPU takes.
    pub fn widest(&self) -> u32 {
        self.ratio_max.max(1024) as u32
    }

    fn one(&self, name: &str, value: f32) {
        self.gl.uniform1f(self.uniforms.0.get(name), value);
    }

    fn colour(&self, name: &str, hex: &str) {
        let [r, g, b] = parse_hex(hex).map(|c| (c / 255.0) as f32);
        self.gl.uniform3f(self.uniforms.0.get(name), r, g, b);
    }

    fn mode(&self, mode: i32) {
        self.gl.uniform1i(self.uniforms.0.get("uMode"), mode);
    }

    fn map(&self, sheet: &Sheet) {
        let gl = &self.gl;
        let mut pictures = [0.0f32; MAX_PICTURES * 4];
        for (i, slot) in pictures.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            // An empty box holds no point.
            let boxed = sheet.image.as_ref().and_then(|image| image.pictures.get(i));
            *slot = boxed.map_or([1.0, 1.0, 0.0, 0.0], |b| b.map(|v| v as f32));
        }
        gl.uniform4fv_with_f32_array(self.uniforms.0.get("uPicture"), &pictures);
        self.colour("uBlank", &sheet.blank);
        let Some(image) = &sheet.image else { return self.one("uHasMap", 0.0) };
        self.one("uHasMap", 1.0);
        let mut textures = self.textures.borrow_mut();
        let now = self.frames.get();
        if let Some((texture, used)) = textures.get_mut(&image.id) {
            *used = now;
            gl.bind_texture(Gl::TEXTURE_2D, Some(texture));
            return;
        }
        let Some(texture) = gl.create_texture() else { return };
        gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
        let _ = gl.tex_image_2d_with_u32_and_u32_and_canvas(
            Gl::TEXTURE_2D,
            0,
            Gl::RGBA as i32,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            &image.canvas,
        );
        for (name, value) in [
            (Gl::TEXTURE_MIN_FILTER, Gl::LINEAR),
            (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR),
            (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
            (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameteri(Gl::TEXTURE_2D, name, value as i32);
        }
        textures.insert(image.id, (texture, now));
    }

    fn draw_sheet(&self) {
        self.gl.draw_elements_with_i32(Gl::TRIANGLES, self.indices, Gl::UNSIGNED_SHORT, 0);
    }

    pub fn draw(&self, scene: &Scene, ink: &Ink) {
        let gl = &self.gl;
        self.frames.set(self.frames.get() + 1);
        gl.viewport(0, 0, gl.drawing_buffer_width(), gl.drawing_buffer_height());
        gl.clear_color(0.0, 0.0, 0.0, 0.0);
        gl.depth_mask(true);
        gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);
        gl.enable(Gl::DEPTH_TEST);
        gl.disable(Gl::BLEND);
        gl.disable(Gl::CULL_FACE);
        gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA);
        match ink {
            Some((page, text)) => {
                self.one("uInk", 1.0);
                self.colour("uPaper", page);
                self.colour("uText", text);
            }
            None => self.one("uInk", 0.0),
        }
        let [x, y, z] = scene.view;
        gl.uniform3f(self.uniforms.0.get("uView"), x, y, z);
        self.one("uGroup", scene.group);
        self.one("uW", scene.aspect);
        self.one("uOpacity", 1.0);

        self.mode(0);
        self.one("uMirror", 0.0);
        for flat in &scene.flats {
            self.one("uCx", flat.cx);
            self.one("uSide", flat.side);
            self.map(&flat.sheet);
            self.draw_sheet();
        }

        let shape = |leaf: &Leaf| {
            self.one("uSide", leaf.side);
            self.one("uProgress", leaf.progress);
            self.one("uBend", leaf.bend);
            self.one("uTilt", leaf.tilt);
            self.one("uZ", leaf.z);
        };
        self.mode(1);
        gl.enable(Gl::CULL_FACE);
        for leaf in &scene.leaves {
            shape(leaf);
            gl.cull_face(Gl::BACK);
            self.one("uMirror", 0.0);
            self.one("uOpacity", 1.0);
            self.map(&leaf.front);
            self.draw_sheet();
            if !scene.single {
                gl.cull_face(Gl::FRONT);
                self.one("uMirror", 1.0);
                self.map(&leaf.back);
                self.draw_sheet();
            }
        }

        gl.enable(Gl::BLEND);
        gl.depth_mask(false);
        gl.disable(Gl::CULL_FACE);
        self.mode(2);
        for leaf in &scene.leaves {
            shape(leaf);
            let span = if scene.single { scene.aspect } else { 2.0 * scene.aspect };
            self.one("uSpan", span);
            self.one("uCx", if scene.single { leaf.side * scene.aspect / 2.0 } else { 0.0 });
            self.one("uHasL", if scene.has_left { 1.0 } else { 0.0 });
            self.one("uHasR", if scene.has_right { 1.0 } else { 0.0 });
            self.draw_sheet();
        }

        // A single page's leaf has blank paper behind it, which fades out as it goes.
        if scene.single {
            self.mode(1);
            gl.enable(Gl::CULL_FACE);
            gl.cull_face(Gl::FRONT);
            gl.depth_mask(true);
            for leaf in &scene.leaves {
                shape(leaf);
                self.one("uMirror", 1.0);
                self.one("uOpacity", leaf.back_opacity);
                self.map(&leaf.back);
                self.draw_sheet();
            }
        }
        self.sweep();
    }

    fn sweep(&self) {
        let now = self.frames.get();
        self.textures.borrow_mut().retain(|_, (texture, used)| {
            let keep = now - *used < KEEP_FRAMES;
            if !keep {
                self.gl.delete_texture(Some(texture));
            }
            keep
        });
    }
}
