//! World surface materials (render/materials.ts): small shaders standing in for Source's brush shaders
//! (LightmappedGeneric, WorldVertexTransition, UnlitGeneric, Water), in linear light: colour = albedo × L, with
//! L = (lightmap texel · 2)^2.2.
//!
//! WorldVertexTransition blends $basetexture → $basetexture2 by the displacement's vertex alpha, sharpened by
//! $blendmodulatetexture. A material without its texture draws the manifest's reflectivity colour, so untextured
//! packages still read right under their lightmaps. Fog is linear in view depth, one set of values for all materials.

use crate::manifest::{MapMaterial, WaterFog};
use source_formats::math::Vec3;

/// Gamma-encoded 0..1 (manifest `color`) → linear.
pub fn gamma_to_linear(c: f64) -> f64 {
    libm::pow(c.max(0.0), 2.2)
}

/// What a manifest entry asks of the world shader.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    pub defines: Vec<&'static str>,
    /// Linear.
    pub color: [f64; 3],
    pub alpha: f64,
    pub cutoff: f64,
    pub scroll: [f64; 2],
    pub transparent: bool,
    pub additive: bool,
    pub double_sided: bool,
    pub decal: bool,
    /// Texture ids of the manifest: base, base2, blend modulate.
    pub textures: [Option<String>; 3],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DebugView {
    #[default]
    None,
    /// The lightmap only.
    Lightmap,
    /// The displacements' blend alpha.
    Blend,
}

pub fn surface(def: &MapMaterial, overlay: bool, debug: DebugView) -> Surface {
    let shader = def.shader.as_str();
    let water = def.water.is_some() || shader == "water";
    let unlit = def.unlit || matches!(shader, "unlitgeneric" | "unlittwotexture" | "sprite");
    // $basetexture2 blends by vertex alpha (0 on brush faces, so they show $basetexture).
    let wvt = def.base2.is_some() && !unlit;
    let decal = def.decal || overlay;
    let two_tex = shader == "unlittwotexture" && def.base2.is_some();
    let alphatest = def.alphatest.is_some() && !def.translucent && !def.additive;
    let defines = [
        (wvt, "WVT"),
        (wvt && def.blend_modulate.is_some(), "BLENDMOD"),
        (unlit, "UNLIT"),
        (def.selfillum && !unlit, "SELFILLUM"),
        (alphatest, "ALPHATEST"),
        (water, "WATER"),
        (def.additive, "ADDITIVE"),
        (two_tex, "TWOTEX"),
        (debug == DebugView::Lightmap, "DEBUG_LIGHTMAP"),
        (debug == DebugView::Blend, "DEBUG_BLEND"),
    ]
    .into_iter()
    .filter_map(|(on, name)| on.then_some(name))
    .collect();
    let col = def.color.unwrap_or([0.5; 3]);
    let mut color = col.map(gamma_to_linear);
    let mut alpha = def.alpha.unwrap_or(1.0);
    if water {
        color = def.water.as_ref().map_or(col, |w| w.fog_color).map(gamma_to_linear);
        alpha = 0.85;
    }
    let tex = |on: bool, id: &Option<String>| if on && !water { id.clone() } else { None };
    Surface {
        defines,
        color,
        alpha,
        cutoff: def.alphatest.unwrap_or(0.5),
        scroll: def.scroll.unwrap_or([0.0; 2]),
        transparent: def.translucent || def.additive || water || alpha < 1.0 || (decal && def.alphatest.is_none()),
        additive: def.additive,
        double_sided: def.nocull || water,
        decal,
        textures: [tex(true, &def.base), tex(wvt || two_tex, &def.base2), tex(wvt, &def.blend_modulate)],
    }
}

/// The material drawn for a texdata name the manifest does not know (colour only).
pub fn fallback_material(name: &str, reflectivity: Vec3) -> MapMaterial {
    let g = |c: f64| libm::pow(c.clamp(0.0, 1.0), 1.0 / 2.2);
    let mut m = MapMaterial {
        shader: "missing".into(),
        color: Some([g(reflectivity.x), g(reflectivity.y), g(reflectivity.z)]),
        ..MapMaterial::default()
    };
    if name.starts_with("tools/") {
        if name == "tools/toolsblack" || name == "tools/toolsblack_noportal" {
            m.unlit = true;
            m.color = Some([0.0; 3]);
        } else {
            m.nodraw = true;
        }
    }
    if name.contains("water") && !name.contains("waterfall") {
        m.shader = "water".into();
        m.water = Some(WaterFog { fog_color: m.color.unwrap_or([0.0; 3]), fog_start: 0.0, fog_end: 200.0 });
    }
    if name.starts_with("skybox/") {
        m.sky = true;
    }
    m
}

// The names stay clear of the renderer's own (`uColor`, `uMap`, `uFogColor`, `uSunColor`, ...), which it sets or
// declares itself.
pub const WORLD_VERT: &str = r"
in vec2 aLmUv;
uniform float uTime;
uniform vec2 uScroll;
out vec2 vUv;
out vec2 vLm;
out float vBlend;
out float vDepth;
void main() {
  vUv = aUv + uScroll * uTime;
  vLm = aLmUv;
  vBlend = aColor.a;
  vec4 mv = uView * model() * vec4(aPosition, 1.0);
  vDepth = -mv.z;
  gl_Position = uProj * mv;
}
";

pub const WORLD_FRAG: &str = r"
uniform sampler2D uLightmap;
uniform sampler2D uBase;
uniform sampler2D uBase2;
uniform sampler2D uBlendMod;
uniform vec4 uHas; // base, base2, blendmod, -
uniform vec3 uFlat;
uniform vec3 uFlat2;
uniform float uAlpha;
uniform float uAlphaCut;
uniform vec4 uMapFog; // rgb, max density
uniform vec2 uMapFogRange; // start, end (metres); start >= end is no fog
in vec2 vUv;
in vec2 vLm;
in float vBlend;
in float vDepth;
void main() {
  vec4 albedo = uHas.x > 0.5 ? texture(uBase, vUv) : vec4(uFlat, 1.0);
#ifdef WVT
  vec4 albedo2 = uHas.y > 0.5 ? texture(uBase2, vUv) : vec4(uFlat2, 1.0);
  float blend = vBlend;
#ifdef BLENDMOD
  if (uHas.z > 0.5) {
    vec2 m = texture(uBlendMod, vUv).rg;
    blend = smoothstep(clamp(m.g - m.r, 0.0, 1.0), clamp(m.g + m.r, 0.0, 1.0), blend);
  }
#endif
  albedo = mix(albedo, albedo2, blend);
#endif
#ifdef TWOTEX
  if (uHas.y > 0.5) albedo.rgb *= texture(uBase2, vUv).rgb;
#endif
#ifdef UNLIT
  vec3 c = albedo.rgb;
#else
  vec3 L = pow(texture(uLightmap, vLm).rgb * 2.0, vec3(2.2));
  vec3 c = albedo.rgb * L;
#ifdef SELFILLUM
  c = mix(c, albedo.rgb, albedo.a);
  albedo.a = 1.0;
#endif
#endif
  float a = albedo.a * uAlpha;
#ifdef ALPHATEST
  if (a < uAlphaCut) discard;
  a = 1.0;
#endif
#ifdef WATER
  c = uFlat;
  a = uAlpha;
#endif
  if (uMapFogRange.y > uMapFogRange.x) {
    float f = clamp((vDepth - uMapFogRange.x) / (uMapFogRange.y - uMapFogRange.x), 0.0, uMapFog.a);
#ifdef ADDITIVE
    c *= 1.0 - f;
#else
    c = mix(c, uMapFog.rgb, f);
#endif
  }
#ifdef DEBUG_LIGHTMAP
  c = pow(texture(uLightmap, vLm).rgb * 2.0, vec3(2.2)) * 0.5;
  a = 1.0;
#endif
#ifdef DEBUG_BLEND
  c = vec3(vBlend, 0.2, 1.0 - vBlend);
  a = 1.0;
#endif
  outColor = vec4(toneAndEncode(c), a);
}
";

/// The ambient cube along a GL-space normal: the colours are in Source order (+X −X +Y −Y +Z −Z), and GL (x, y, z) is
/// Source (y, z, x).
pub const AMBIENT_CUBE_GLSL: &str = r"
vec3 tf2AmbientCube(vec3 n, vec3 c0, vec3 c1, vec3 c2, vec3 c3, vec3 c4, vec3 c5) {
  vec3 s = vec3(n.z, n.x, n.y); // Source axes
  vec3 sq = s * s;
  return sq.x * (s.x < 0.0 ? c1 : c0) + sq.y * (s.y < 0.0 ? c3 : c2) + sq.z * (s.z < 0.0 ? c5 : c4);
}
";
