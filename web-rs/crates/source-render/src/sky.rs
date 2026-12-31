//! The 2D skybox (render/sky.ts): six quads around the camera, drawn first with depth off, textured with
//! materials/skybox/<skyname>{rt,lf,bk,ft,up,dn}. Face orientation follows the engine's sky code. Side pictures half
//! as tall as wide cover only the upper half (TF2's skies); the lower half repeats their bottom row.

use crate::coords::src_dir_to_gl;
use source_formats::math::Vec3;

pub const SKY_FACES: [&str; 6] = ["rt", "lf", "bk", "ft", "up", "dn"];

/// Centre, u axis and image-up axis per face of [`SKY_FACES`], Source axes.
pub const SKY_FACE_AXES: [[[f64; 3]; 3]; 6] = [
    [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]],
    [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
    [[0.0, -1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
    [[0.0, 0.0, 1.0], [0.0, -1.0, 0.0], [-1.0, 0.0, 0.0]],
    [[0.0, 0.0, -1.0], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]],
];

/// Seen from inside, these wind counter-clockwise for each face's axes.
pub const SKY_INDICES: [u32; 6] = [0, 2, 1, 0, 3, 2];

/// The linear colour of a face without a picture.
pub const SKY_COLOR: [f64; 3] = [0.36, 0.45, 0.58];

/// The corners and texture coordinates of a face's quad, ten units out.
pub fn sky_quad(face: usize) -> ([[f64; 3]; 4], [[f32; 2]; 4]) {
    let [c, u, v] = SKY_FACE_AXES[face];
    let corners = [[-1.0, 1.0, 0.0, 0.0], [1.0, 1.0, 1.0, 0.0], [1.0, -1.0, 1.0, 1.0], [-1.0, -1.0, 0.0, 1.0]];
    let pos = corners.map(|[sx, sy, _, _]| {
        let d = [0, 1, 2].map(|a| c[a] + u[a] * sx + v[a] * sy);
        src_dir_to_gl(Vec3::new(d[0], d[1], d[2])).map(|x| x * 10.0)
    });
    (pos, corners.map(|[_, _, uu, vv]| [uu as f32, vv as f32]))
}

/// Whether a face's picture is a half-height side.
pub fn half_height(face: usize, w: u32, h: u32) -> bool {
    face < 4 && u64::from(h) * 2 == u64::from(w)
}

pub const SKY_VERT: &str = r"
out vec2 vUv;
void main() {
  vUv = aUv;
  vec4 p = uProj * uView * model() * vec4(aPosition, 1.0);
  gl_Position = p.xyww; // at the far plane
}
";

pub const SKY_FRAG: &str = r"
uniform sampler2D uSkin;
uniform float uHasMap;
uniform vec3 uFlat;
uniform vec2 uHalfTexel;
uniform float uHalfHeight;
in vec2 vUv;
void main() {
  vec2 uv = vUv;
  if (uHalfHeight > 0.5) uv.y = uv.y * 2.0;
  uv = clamp(uv, uHalfTexel, 1.0 - uHalfTexel);
  vec3 c = uHasMap > 0.5 ? texture(uSkin, uv).rgb : uFlat;
  outColor = vec4(toneAndEncode(c), 1.0);
}
";
