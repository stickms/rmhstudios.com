//! The renderer's own GLSL (3.00 es).

pub const HEAD: &str = "#version 300 es\nprecision highp float;\nprecision highp int;\n";

/// Every mesh: instanced, with the world's place, normal, uv and colour for the fragments.
pub const VERTEX: &str = r"
layout(location=0) in vec3 a_position;
layout(location=1) in vec3 a_normal;
layout(location=2) in vec2 a_uv;
layout(location=3) in vec3 a_color;
layout(location=4) in mat4 a_model;
layout(location=8) in vec4 a_tint;
uniform mat4 u_view_proj;
uniform vec4 u_uv;
uniform float u_point;
out vec3 v_world;
out vec3 v_normal;
out vec2 v_uv;
out vec4 v_color;
out vec3 v_local;
void main() {
  vec4 world = a_model * vec4(a_position, 1.0);
  v_world = world.xyz;
  v_local = a_position;
  mat3 m = mat3(a_model);
  // Right under an uneven scale too, as long as the axes stay square.
  v_normal = m * (a_normal / max(vec3(dot(m[0], m[0]), dot(m[1], m[1]), dot(m[2], m[2])), vec3(1e-8)));
  v_uv = a_uv * u_uv.xy + u_uv.zw;
  v_color = vec4(a_color, 1.0) * a_tint;
  gl_Position = u_view_proj * world;
  // `PointsMaterial` with sizeAttenuation: u_point is size times half the picture's height.
  gl_PointSize = u_point > 0.0 ? u_point / max(gl_Position.w, 1e-4) : 1.0;
}
";

/// What every fragment program begins with, a game's own too.
pub const COMMON: &str = r"
in vec3 v_world;
in vec3 v_normal;
in vec2 v_uv;
in vec4 v_color;
in vec3 v_local;
uniform vec3 u_camera;
out vec4 o_color;
";

pub const SURFACE: &str = r"
uniform vec3 u_color;
uniform float u_opacity;
uniform vec3 u_emissive;
uniform float u_glow;
uniform float u_rough;
uniform float u_metal;
uniform bool u_lit;
uniform bool u_has_map;
uniform bool u_has_emissive_map;
uniform sampler2D u_map;
uniform sampler2D u_emissive_map;
uniform vec3 u_fog_color;
uniform vec2 u_fog;
uniform bool u_fogged;
uniform vec3 u_ambient;
uniform vec3 u_sky;
uniform vec3 u_ground;
uniform vec3 u_sun_dir[2];
uniform vec3 u_sun_color[2];
uniform vec4 u_point_at[4];
uniform vec4 u_point_color[4];
uniform vec4 u_spot_at;
uniform vec4 u_spot_dir;
uniform vec4 u_spot_color;
uniform float u_spot_inner;
uniform sampler2D u_env;
uniform float u_env_strength;
uniform float u_env_top;

const float PI = 3.141592653589793;

vec3 shade_light(vec3 L, vec3 color, vec3 N, vec3 V, vec3 diffuse, vec3 f0, float rough) {
  float nl = clamp(dot(N, L), 0.0, 1.0);
  if (nl <= 0.0) return vec3(0.0);
  vec3 H = normalize(L + V);
  float nv = clamp(dot(N, V), 0.0, 1.0);
  float nh = clamp(dot(N, H), 0.0, 1.0);
  float vh = clamp(dot(V, H), 0.0, 1.0);
  float a = rough * rough;
  float a2 = a * a;
  float gv = nl * sqrt(a2 + (1.0 - a2) * nv * nv);
  float gl = nv * sqrt(a2 + (1.0 - a2) * nl * nl);
  float vis = 0.5 / max(gv + gl, 1e-6);
  float d = nh * nh * (a2 - 1.0) + 1.0;
  float D = a2 / (PI * d * d);
  float fr = exp2((-5.55473 * vh - 6.98316) * vh);
  vec3 F = f0 * (1.0 - fr) + fr;
  return color * nl * (diffuse / PI + F * vis * D);
}

float falloff(float dist, float reach, float decay) {
  float f = 1.0 / max(pow(dist, decay), 0.01);
  if (reach > 0.0) {
    float k = clamp(1.0 - pow(dist / reach, 4.0), 0.0, 1.0);
    f *= k * k;
  }
  return f;
}

vec3 env_at(vec3 dir, float lod) {
  vec2 uv = vec2(atan(dir.z, dir.x) / (2.0 * PI) + 0.5, 0.5 - asin(clamp(dir.y, -1.0, 1.0)) / PI);
  return textureLod(u_env, uv, lod).rgb;
}

void main() {
  vec4 base = vec4(u_color * v_color.rgb, u_opacity * v_color.a);
  if (u_has_map) base *= texture(u_map, v_uv);
  vec3 glow = u_emissive + v_color.rgb * u_glow;
  if (u_has_emissive_map) glow *= texture(u_emissive_map, v_uv).rgb;
  vec3 out_color = base.rgb;
  if (u_lit) {
    vec3 V = normalize(u_camera - v_world);
    vec3 N = normalize(v_normal);
    if (!gl_FrontFacing) N = -N;
    vec3 diffuse = base.rgb * (1.0 - u_metal);
    vec3 f0 = mix(vec3(0.04), base.rgb, u_metal);
    float rough = clamp(u_rough, 0.0525, 1.0);
    vec3 irradiance = u_ambient + mix(u_ground, u_sky, 0.5 * N.y + 0.5);
    out_color = irradiance * diffuse / PI;
    for (int i = 0; i < 2; i++) out_color += shade_light(u_sun_dir[i], u_sun_color[i], N, V, diffuse, f0, rough);
    for (int i = 0; i < 4; i++) {
      vec3 to = u_point_at[i].xyz - v_world;
      float dist = length(to);
      vec3 c = u_point_color[i].rgb * falloff(dist, u_point_at[i].w, u_point_color[i].w);
      out_color += shade_light(to / max(dist, 1e-4), c, N, V, diffuse, f0, rough);
    }
    {
      vec3 to = u_spot_at.xyz - v_world;
      float dist = length(to);
      vec3 L = to / max(dist, 1e-4);
      float cone = smoothstep(u_spot_dir.w, u_spot_inner, dot(L, u_spot_dir.xyz));
      vec3 c = u_spot_color.rgb * cone * falloff(dist, u_spot_at.w, u_spot_color.w);
      out_color += shade_light(L, c, N, V, diffuse, f0, rough);
    }
    if (u_env_strength > 0.0) {
      vec3 R = reflect(-V, N);
      R = normalize(mix(R, N, rough * rough));
      float nv = clamp(dot(N, V), 0.0, 1.0);
      // Karis's fit of the split sum.
      vec4 r = rough * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
      float a004 = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
      vec2 ab = vec2(-1.04, 1.04) * a004 + r.zw;
      vec3 mirrored = env_at(R, rough * u_env_top) * (f0 * ab.x + ab.y);
      out_color += (mirrored + env_at(N, u_env_top - 1.0) * diffuse) * u_env_strength;
    }
    out_color += glow;
  }
  if (u_fogged) out_color = mix(out_color, u_fog_color, smoothstep(u_fog.x, u_fog.y, distance(u_camera, v_world)));
  o_color = vec4(out_color, base.a);
}
";

/// One triangle over the whole target.
pub const QUAD: &str = r"
out vec2 v_uv;
void main() {
  vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
  v_uv = p;
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
";

/// What is bright enough to glow.
pub const BRIGHT: &str = r"
in vec2 v_uv;
uniform sampler2D u_tex;
uniform float u_threshold;
out vec4 o_color;
void main() {
  vec4 t = texture(u_tex, v_uv);
  float luma = dot(t.rgb, vec3(0.299, 0.587, 0.114));
  o_color = mix(vec4(0.0), t, smoothstep(u_threshold, u_threshold + 0.01, luma));
}
";

/// One way of `UnrealBloomPass`'s Gaussian.
pub const BLUR: &str = r"
in vec2 v_uv;
uniform sampler2D u_tex;
uniform vec2 u_step;
uniform int u_radius;
out vec4 o_color;
float pdf(float x, float s) { return 0.39894 * exp(-0.5 * x * x / (s * s)) / s; }
void main() {
  float sigma = float(u_radius);
  float total = pdf(0.0, sigma);
  vec3 sum = texture(u_tex, v_uv).rgb * total;
  for (int i = 1; i < u_radius; i++) {
    float w = pdf(float(i), sigma);
    vec2 off = u_step * float(i);
    sum += (texture(u_tex, v_uv + off).rgb + texture(u_tex, v_uv - off).rgb) * w;
    total += 2.0 * w;
  }
  o_color = vec4(sum / total, 1.0);
}
";

/// The picture: tone, bloom, and the effects over both.
pub const FINISH: &str = r"
in vec2 v_uv;
uniform sampler2D u_tex;
uniform sampler2D u_bloom[5];
uniform float u_weight[5];
uniform float u_exposure;
uniform float u_shift;
uniform vec2 u_vignette;
uniform vec2 u_grain;
out vec4 o_color;

vec3 rrt_odt(vec3 v) {
  vec3 a = v * (v + 0.0245786) - 0.000090537;
  vec3 b = v * (0.983729 * v + 0.4329510) + 0.238081;
  return a / b;
}
vec3 tone(vec3 c) {
  const mat3 IN = mat3(0.59719, 0.07600, 0.02840, 0.35458, 0.90834, 0.13383, 0.04823, 0.01566, 0.83777);
  const mat3 OUT = mat3(1.60475, -0.10208, -0.00327, -0.53108, 1.10813, -0.07276, -0.07367, -0.00605, 1.07602);
  c *= u_exposure / 0.6;
  c = clamp(OUT * rrt_odt(IN * c), 0.0, 1.0);
  return mix(pow(c, vec3(0.41666)) * 1.055 - 0.055, c * 12.92, vec3(lessThanEqual(c, vec3(0.0031308))));
}
vec3 at(vec2 uv) {
  vec3 c = texture(u_tex, uv).rgb;
  if (u_exposure > 0.0) c = tone(c);
  c += texture(u_bloom[0], uv).rgb * u_weight[0];
  c += texture(u_bloom[1], uv).rgb * u_weight[1];
  c += texture(u_bloom[2], uv).rgb * u_weight[2];
  c += texture(u_bloom[3], uv).rgb * u_weight[3];
  c += texture(u_bloom[4], uv).rgb * u_weight[4];
  return c;
}
void main() {
  vec3 c = at(v_uv);
  if (u_shift > 0.0) {
    c.r = at(v_uv + vec2(u_shift, 0.0)).r;
    c.b = at(v_uv - vec2(u_shift, 0.0)).b;
  }
  if (u_vignette.y > 0.0) {
    vec2 p = (v_uv - 0.5) * u_vignette.x;
    c = mix(c, vec3(1.0 - u_vignette.y), dot(p, p));
  }
  if (u_grain.x > 0.0) {
    float n = fract(sin(mod(dot(v_uv + fract(u_grain.y), vec2(12.9898, 78.233)), 3.14159)) * 43758.5453);
    vec3 grained = c + c * clamp(0.1 + n, 0.0, 1.0);
    c = mix(c, grained, u_grain.x);
  }
  o_color = vec4(c, 1.0);
}
";
