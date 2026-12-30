//! The depth-cone Voronoi renderer (`features/mjify/engine/render/voronoi-gl.ts`, its untextured mode): every cell is
//! an instanced cone whose depth is the distance from its seed, so one pass leaves each pixel with the nearest one.

use wasm_bindgen::{JsCast, JsValue};
use web_sys::{HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlProgram, WebGlUniformLocation};

use crate::browser::dom;

const SEGMENTS: usize = 12;

const VERTEX: &str = "#version 300 es
precision highp float;
precision highp int;
layout(location = 0) in vec3 aCorner;
layout(location = 1) in vec2 aSeed;
layout(location = 2) in vec4 aColor;
uniform float uSpace;
uniform int uSide;
flat out vec4 vColor;
void main() {
  vec2 p = aSeed + aCorner.xy * (4.0 * uSpace / float(uSide));
  gl_Position = vec4(p.x / uSpace * 2.0 - 1.0, 1.0 - p.y / uSpace * 2.0, aCorner.z * 2.0 - 1.0, 1.0);
  vColor = aColor;
}
";

const FRAGMENT: &str = "#version 300 es
precision highp float;
flat in vec4 vColor;
out vec4 outColor;
void main() {
  outColor = vec4(vColor.rgb, 1.0);
}
";

pub struct Renderer {
    gl: Gl,
    canvas: HtmlCanvasElement,
    seeds: WebGlBuffer,
    colors: WebGlBuffer,
    space: Option<WebGlUniformLocation>,
    side: Option<WebGlUniformLocation>,
    cells: std::cell::Cell<usize>,
}

/// A WebGL2 context, if this browser gives one.
pub fn context(canvas: &HtmlCanvasElement) -> Option<Gl> {
    let options = js_sys::Object::new();
    for (name, on) in [("alpha", false), ("antialias", false), ("depth", true), ("stencil", false)] {
        let _ = js_sys::Reflect::set(&options, &name.into(), &on.into());
    }
    canvas.get_context_with_context_options("webgl2", &options).ok()??.dyn_into().ok()
}

fn program(gl: &Gl) -> Option<WebGlProgram> {
    let program = gl.create_program()?;
    for (kind, source) in [(Gl::VERTEX_SHADER, VERTEX), (Gl::FRAGMENT_SHADER, FRAGMENT)] {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(&shader, source);
        gl.compile_shader(&shader);
        gl.attach_shader(&program, &shader);
        gl.delete_shader(Some(&shader));
    }
    gl.link_program(&program);
    gl.get_program_parameter(&program, Gl::LINK_STATUS).is_truthy().then_some(program)
}

impl Renderer {
    pub fn new(canvas: HtmlCanvasElement) -> Option<Self> {
        let gl = context(&canvas)?;
        let program = program(&gl)?;
        gl.use_program(Some(&program));
        gl.bind_vertex_array(gl.create_vertex_array().as_ref());

        // The rim polygon contains the unit circle, so a rim pixel is never cut short of the radius.
        let rim = 1.0 / (std::f64::consts::PI / SEGMENTS as f64).cos();
        let mut vertices = vec![0f32; 3];
        let mut indices = Vec::with_capacity(SEGMENTS * 3);
        for i in 0..SEGMENTS {
            let a = i as f64 / SEGMENTS as f64 * std::f64::consts::TAU;
            vertices.extend([(a.cos() * rim) as f32, (a.sin() * rim) as f32, 1.0]);
            indices.extend([0, 1 + i as u8, 1 + ((i + 1) % SEGMENTS) as u8]);
        }

        let cone = gl.create_buffer()?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&cone));
        let vertices = js_sys::Float32Array::from(&vertices[..]);
        gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &vertices, Gl::STATIC_DRAW);
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_with_i32(0, 3, Gl::FLOAT, false, 0, 0);

        let elements = gl.create_buffer()?;
        gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&elements));
        gl.buffer_data_with_u8_array(Gl::ELEMENT_ARRAY_BUFFER, &indices, Gl::STATIC_DRAW);

        let colors = gl.create_buffer()?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&colors));
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_with_i32(2, 4, Gl::UNSIGNED_BYTE, true, 0, 0);
        gl.vertex_attrib_divisor(2, 1);

        let seeds = gl.create_buffer()?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&seeds));
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_with_i32(1, 2, Gl::FLOAT, false, 0, 0);
        gl.vertex_attrib_divisor(1, 1);

        gl.enable(Gl::DEPTH_TEST);
        gl.depth_func(Gl::LESS);
        gl.clear_depth(1.0);
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        let space = gl.get_uniform_location(&program, "uSpace");
        let side = gl.get_uniform_location(&program, "uSide");
        Some(Self { gl, canvas, seeds, colors, space, side, cells: std::cell::Cell::new(0) })
    }

    /// Defines the cells: grid side, sim space and RGBA colors by source cell.
    pub fn set_cells(&self, side: usize, space: f64, colors: &[u8]) {
        let gl = &self.gl;
        self.cells.set(side * side);
        gl.uniform1f(self.space.as_ref(), space as f32);
        gl.uniform1i(self.side.as_ref(), side as i32);
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.colors));
        gl.buffer_data_with_u8_array(Gl::ARRAY_BUFFER, colors, Gl::DYNAMIC_DRAW);
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.seeds));
        gl.buffer_data_with_i32(Gl::ARRAY_BUFFER, (side * side * 8) as i32, Gl::DYNAMIC_DRAW);
    }

    /// New colors for the same cells.
    pub fn set_colors(&self, colors: &[u8]) {
        self.gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.colors));
        self.gl.buffer_sub_data_with_i32_and_u8_array(Gl::ARRAY_BUFFER, 0, colors);
        self.gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&self.seeds));
    }

    /// The backing store's side in device pixels.
    pub fn resize(&self, side: u32) {
        let side = side.max(1);
        if self.canvas.width() != side {
            self.canvas.set_width(side);
        }
        if self.canvas.height() != side {
            self.canvas.set_height(side);
        }
        self.gl.viewport(0, 0, side as i32, side as i32);
    }

    /// Draws one frame: x and y of every source cell in sim units.
    pub fn draw(&self, positions: &js_sys::Float32Array) {
        let gl = &self.gl;
        if self.cells.get() == 0 || positions.length() as usize != self.cells.get() * 2 {
            return;
        }
        gl.buffer_sub_data_with_i32_and_array_buffer_view(Gl::ARRAY_BUFFER, 0, positions);
        gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);
        gl.draw_elements_instanced_with_i32(
            Gl::TRIANGLES,
            (SEGMENTS * 3) as i32,
            Gl::UNSIGNED_BYTE,
            0,
            self.cells.get() as i32,
        );
    }
}

/// Whether this browser draws WebGL2 at all, asked of a canvas that is let go at once.
pub fn available() -> bool {
    let Some(probe) = dom::build(r#"<canvas width="1" height="1"></canvas>"#) else { return false };
    let Some(gl) = context(probe.unchecked_ref()) else { return false };
    if let Ok(Some(lose)) = gl.get_extension("WEBGL_lose_context") {
        let call = js_sys::Reflect::get(&lose, &JsValue::from_str("loseContext")).ok();
        if let Some(call) = call.and_then(|f| f.dyn_into::<js_sys::Function>().ok()) {
            let _ = call.call0(&lose);
        }
    }
    true
}
