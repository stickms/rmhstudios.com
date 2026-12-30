//! The studio model look (render/entities/model-material.ts): what a GLB material and its extras ask of the shader,
//! the state an instance brings (lighting, tint, fade, cloak, paint, sheen), and the shader itself.

use super::math::V3;
use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Phong {
    pub exponent: Option<f64>,
    pub boost: Option<f64>,
    pub fresnel_ranges: Option<Vec<f64>>,
    pub base_alpha_mask: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Rimlight {
    pub exponent: Option<f64>,
    pub boost: Option<f64>,
}

/// A GLB material's extras.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModelMaterialExtras {
    pub material: Option<String>,
    pub shader: Option<String>,
    pub translucent: bool,
    pub alphatest: bool,
    pub cutoff: Option<f64>,
    pub additive: bool,
    pub nocull: bool,
    pub selfillum: bool,
    pub selfillum_tint: Option<Vec<f64>>,
    pub phong: Option<Phong>,
    pub rimlight: Option<Rimlight>,
    pub lightwarp: Option<String>,
    pub eye: bool,
    pub unlit: bool,
    pub tint: bool,
    pub tint_default: Option<Vec<f64>>,
    pub tint_replace: Option<f64>,
    pub tint_whole: bool,
    pub festive: bool,
}

/// What the GLB's material itself says, beside its extras.
#[derive(Clone, Debug, Default)]
pub struct GltfMaterial {
    pub name: String,
    pub has_map: bool,
    /// Linear; `None` when the file gives none.
    pub color: Option<V3>,
    pub alpha_cutoff: f64,
    pub double_sided: bool,
    pub extras: ModelMaterialExtras,
}

/// A material as the shader is set up for it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MaterialDesc {
    pub name: String,
    pub alpha_test: bool,
    pub translucent: bool,
    pub additive: bool,
    pub double_sided: bool,
    pub self_illum: bool,
    pub unlit: bool,
    pub paint: bool,
    pub has_map: bool,
    pub color: [f32; 3],
    pub cutoff: f32,
    /// Exponent, boost, base-alpha mask, enabled.
    pub phong: [f32; 4],
    pub fresnel: [f32; 3],
    /// Exponent, boost, enabled.
    pub rim: [f32; 3],
    pub self_illum_tint: [f32; 3],
    pub paint_default: [f32; 3],
    pub paint_replace: f32,
    pub paint_masked: f32,
}

/// The sRGB curve, to linear.
pub fn srgb_to_linear(c: f64) -> f64 {
    if c < 0.04045 { c * 0.0773993808 } else { (c * 0.9478672986 + 0.0521327014).powf(2.4) }
}

fn srgb(c: [f64; 3]) -> V3 {
    c.map(srgb_to_linear)
}

pub fn team_fallback_color(blue: bool) -> V3 {
    srgb(if blue { [0.36, 0.5, 0.62] } else { [0.72, 0.23, 0.2] })
}

/// Whether `name` holds `word` with a `_` before it (`_red`, `_blue`, `_blu` at a word's end).
fn named_team(name: &str) -> Option<bool> {
    let sep = |c: Option<char>| c.is_none_or(|c| matches!(c, '_' | '/' | '.'));
    let token = |word: &str| {
        name.match_indices(word).any(|(i, _)| {
            sep(name[..i].chars().next_back()) && sep(name[i + word.len()..].chars().next())
        })
    };
    let blu_end = name.match_indices("_blu").any(|(i, _)| {
        name[i + 4..].chars().next().is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_')
    });
    if token("blue") || token("blu") || name.contains("_blue") || blu_end {
        Some(true)
    } else if token("red") || name.contains("_red") {
        Some(false)
    } else {
        None
    }
}

/// The colour of a material whose texture is not there.
pub fn fallback_color(src: &GltfMaterial) -> V3 {
    let ud = &src.extras;
    let name = ud.material.as_deref().unwrap_or(&src.name).to_lowercase();
    if let Some(blue) = named_team(&name) {
        return team_fallback_color(blue);
    }
    if ud.eye || matches!(ud.shader.as_deref(), Some("eyerefract" | "eyes")) {
        return [0.85; 3];
    }
    src.color.unwrap_or([0.6; 3])
}

fn three(v: Option<&Vec<f64>>, d: [f64; 3]) -> [f32; 3] {
    std::array::from_fn(|i| v.and_then(|v| v.get(i)).copied().unwrap_or(d[i]) as f32)
}

pub fn material_desc(src: &GltfMaterial) -> MaterialDesc {
    let ud = &src.extras;
    let translucent = ud.translucent || ud.additive;
    let phong = ud.phong.as_ref();
    let rim = ud.rimlight.as_ref();
    let paint_default = match ud.tint_default.as_deref() {
        Some(&[r, g, b]) => srgb([r, g, b]),
        _ => [1.0; 3],
    };
    let color = if src.has_map { [1.0; 3] } else { fallback_color(src) };
    let cutoff = if src.alpha_cutoff != 0.0 { src.alpha_cutoff } else { 0.5 };
    MaterialDesc {
        name: src.name.clone(),
        alpha_test: ud.alphatest || (!translucent && src.alpha_cutoff > 0.0),
        translucent,
        additive: ud.additive,
        double_sided: ud.nocull || src.double_sided,
        self_illum: ud.selfillum,
        unlit: ud.unlit || ud.shader.as_deref() == Some("unlitgeneric"),
        paint: ud.tint,
        has_map: src.has_map,
        color: color.map(|c| c as f32),
        cutoff: ud.cutoff.unwrap_or(cutoff) as f32,
        phong: [
            phong.and_then(|p| p.exponent).unwrap_or(5.0) as f32,
            phong.and_then(|p| p.boost).unwrap_or(1.0) as f32,
            f32::from(u8::from(phong.is_some_and(|p| p.base_alpha_mask))),
            f32::from(u8::from(phong.is_some())),
        ],
        fresnel: three(phong.and_then(|p| p.fresnel_ranges.as_ref()), [0.0, 0.5, 1.0]),
        rim: [
            rim.and_then(|r| r.exponent).unwrap_or(4.0) as f32,
            rim.and_then(|r| r.boost).unwrap_or(1.0) as f32,
            f32::from(u8::from(rim.is_some())),
        ],
        self_illum_tint: three(ud.selfillum_tint.as_ref(), [1.0; 3]),
        paint_default: paint_default.map(|c| c as f32),
        paint_replace: ud.tint_replace.unwrap_or(0.0) as f32,
        paint_masked: if ud.tint_whole { 0.0 } else { 1.0 },
    }
}

/// What one instance brings to every material it wears: the shader's per-instance uniforms.
#[derive(Clone, Debug, PartialEq)]
pub struct InstanceLook {
    /// +X −X +Y −Y +Z −Z in Source axes.
    pub ambient_cube: [[f32; 3]; 6],
    pub sun_dir: [f32; 3],
    pub sun_color: [f32; 3],
    pub local_dir: [[f32; 3]; 2],
    pub local_color: [[f32; 3]; 2],
    pub tint: [f32; 3],
    pub glow: [f32; 3],
    pub alpha: f32,
    pub cloak: f32,
    pub cloak_color: [f32; 3],
    /// Item paint; `None` keeps the material's own.
    pub paint: Option<[f32; 3]>,
    /// Killstreak sheen colour and strength.
    pub sheen: [f32; 4],
    pub sheen_time: f32,
}

impl Default for InstanceLook {
    fn default() -> Self {
        InstanceLook {
            ambient_cube: [[0.3; 3]; 6],
            sun_dir: [0.0, 1.0, 0.0],
            sun_color: [0.0; 3],
            local_dir: [[0.0, 1.0, 0.0]; 2],
            local_color: [[0.0; 3]; 2],
            tint: [1.0; 3],
            glow: [0.0; 3],
            alpha: 1.0,
            cloak: 0.0,
            cloak_color: [0.6, 0.65, 0.7],
            paint: None,
            sheen: [0.0; 4],
            sheen_time: 0.0,
        }
    }
}

impl InstanceLook {
    pub fn set_lighting(&mut self, cube: &[f32; 18], sun_dir: V3, sun_color: V3, sun_scale: f64) {
        for k in 0..6 {
            self.ambient_cube[k] = [cube[k * 3], cube[k * 3 + 1], cube[k * 3 + 2]];
        }
        self.sun_dir = sun_dir.map(|v| v as f32);
        self.sun_color = sun_color.map(|v| (v * sun_scale) as f32);
    }
}

/// The studio model shader for `gl`, which writes `#version`, the material's `#define`s (ALPHATEST, TRANSLUCENT,
/// SELFILLUM, UNLIT, PAINT) and its own declarations in front. Not yet compiled by any browser.
pub const VERTEX_SHADER: &str = include_str!("model.vert");
pub const FRAGMENT_SHADER: &str = include_str!("model.frag");
