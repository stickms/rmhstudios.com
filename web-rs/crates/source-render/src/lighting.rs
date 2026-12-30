//! Lighting for everything that is not lightmapped (render/lighting.ts): the per-leaf ambient cubes vrad bakes, and
//! the sun.
//!
//! - Ambient cube: the SDK's Mod_LeafAmbientColorAtPos, an inverse-squared-distance weighted average of the leaf's
//!   samples; a solid leaf without samples borrows its neighbour's. The six colours are linear light, ordered
//!   +X −X +Y −Y +Z −Z in Source axes.
//! - Sun: the emit_skylight world light, else light_environment read as vrad reads it.

#![allow(clippy::neg_cmp_op_on_partial_ord)] // a NaN goes the way the TypeScript takes it

use crate::lightmap::decode_rgbe;
use source_formats::bsp::{BspFile, find_leaf};
use source_formats::keyvalues::BspEntity;
use source_formats::math::{Vec3, js};

/// 6 linear RGB colours (+X −X +Y −Y +Z −Z, Source axes).
pub type AmbientCube = [f32; 18];

/// The SDK's ColorRGBExp32ToVector has a factor of 255 built in that the lightmap path does not.
pub const AMBIENT_CUBE_SCALE: f64 = 255.0;

#[derive(Clone, Copy, Debug)]
pub struct AmbientOptions {
    pub hdr: bool,
    pub scale: f64,
    /// The leaf, when the caller knows it.
    pub leaf: Option<usize>,
}

impl Default for AmbientOptions {
    fn default() -> Self {
        AmbientOptions { hdr: false, scale: 1.0, leaf: None }
    }
}

/// Samples the ambient light at a Source point. `None` when no sample could be found.
pub fn sample_ambient_cube(bsp: &BspFile, pos: Vec3, opts: AmbientOptions) -> Option<AmbientCube> {
    let mut out: AmbientCube = [0.0; 18];
    let (a, b) = (bsp.leaf_ambient_ldr.as_ref(), bsp.leaf_ambient_hdr.as_ref());
    let amb = if opts.hdr { b.or(a) } else { a.or(b) };
    let l = &bsp.leafs;
    let leaf = opts.leaf.unwrap_or_else(|| find_leaf(bsp, pos, 0));
    let mut leaf = Some(leaf).filter(|&n| n < l.count)?;
    let mut rgb = [0.0f32; 3];
    let Some(amb) = amb else {
        // v0 leafs carry one cube inline.
        let inline = l.ambient_lighting.as_ref()?;
        if inline.len() < leaf * 24 + 24 {
            return None;
        }
        for k in 0..6 {
            decode_rgbe(inline, leaf * 24 + k * 4, &mut out[k * 3..k * 3 + 3]);
        }
        for v in &mut out {
            *v = (f64::from(*v) * (opts.scale * AMBIENT_CUBE_SCALE)) as f32;
        }
        return Some(out);
    };
    let index =
        |leaf: usize| Some((usize::from(*amb.index.get(leaf * 2)?), usize::from(*amb.index.get(leaf * 2 + 1)?)));
    let (mut count, mut first) = index(leaf)?;
    if count == 0 && first != 0 && first < l.count {
        // A solid leaf borrows light from a neighbour (firstAmbientSample = that leaf).
        leaf = first;
        (count, first) = index(leaf)?;
    }
    if count == 0 || l.mins.len() < leaf * 3 + 3 || l.maxs.len() < leaf * 3 + 3 {
        return None;
    }
    let mn = [0, 1, 2].map(|a| f64::from(l.mins[leaf * 3 + a]));
    let step = [0, 1, 2].map(|a| (f64::from(l.maxs[leaf * 3 + a]) - mn[a]) / 255.0);
    let p = [pos.x, pos.y, pos.z];
    let mut total = 0.0;
    for i in 0..count {
        let s = first + i;
        if s >= amb.sample_count || amb.positions.len() < s * 3 + 3 || amb.cubes.len() < s * 24 + 24 {
            break;
        }
        let d = [0, 1, 2].map(|a| mn[a] + f64::from(amb.positions[s * 3 + a]) * step[a] - p[a]);
        let factor = 1.0 / (d[0] * d[0] + d[1] * d[1] + d[2] * d[2] + 1.0);
        total += factor;
        for k in 0..6 {
            decode_rgbe(&amb.cubes, s * 24 + k * 4, &mut rgb);
            for c in 0..3 {
                out[k * 3 + c] = (f64::from(out[k * 3 + c]) + f64::from(rgb[c]) * factor) as f32;
            }
        }
    }
    if !(total > 0.0) {
        return None;
    }
    let inv = (opts.scale * AMBIENT_CUBE_SCALE) / total;
    for v in &mut out {
        *v = (f64::from(*v) * inv) as f32;
    }
    Some(out)
}

/// The shader's sum on the CPU: the cube's light along a Source-space unit normal.
pub fn eval_ambient_cube(cube: &AmbientCube, n: [f64; 3]) -> [f64; 3] {
    let ix = if n[0] < 0.0 { 1 } else { 0 };
    let iy = if n[1] < 0.0 { 3 } else { 2 };
    let iz = if n[2] < 0.0 { 5 } else { 4 };
    let sq = n.map(|v| v * v);
    [0, 1, 2].map(|c| {
        sq[0] * f64::from(cube[ix * 3 + c]) + sq[1] * f64::from(cube[iy * 3 + c]) + sq[2] * f64::from(cube[iz * 3 + c])
    })
}

// --- the sun -----------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SunLight {
    /// Unit direction toward the sun, Source axes.
    pub dir: [f64; 3],
    /// Linear colour in lightmap units (1 = a luxel of 1.0 when facing it).
    pub color: [f64; 3],
    /// light_environment `_ambient`.
    pub ambient: [f64; 3],
}

/// The numbers of a key value; `None` when one of them is not a number.
pub(crate) fn numbers(s: &str) -> Option<Vec<f64>> {
    s.split_whitespace().map(|p| p.parse::<f64>().ok().filter(|v| v.is_finite())).collect()
}

/// vrad's LightForString: "r g b \[scale\]" (0–255 gamma) → linear, then / 255 as world lights store it.
pub fn parse_light_string(s: &str) -> Option<[f64; 3]> {
    let p = numbers(s)?;
    let r = *p.first()?;
    let g = p.get(1).copied().unwrap_or(r);
    let b = p.get(2).copied().unwrap_or(r);
    if r < 0.0 || g < 0.0 || b < 0.0 {
        return None;
    }
    let mut out = [r, g, b].map(|c| libm::pow(c / 255.0, 2.2) * 255.0);
    if let Some(&k) = p.get(3) {
        out = out.map(|c| c * (k / 255.0));
    }
    Some(out.map(|c| c / 255.0))
}

/// The SDK's SetupLightNormalFromProps: the direction light travels (Source axes).
pub fn light_normal_from_props(angles: [f64; 3], angle: f64, pitch: f64) -> [f64; 3] {
    let pi = std::f64::consts::PI;
    let mut out = [0.0; 3];
    if angle == -1.0 {
        out[2] = 1.0;
    } else if angle == -2.0 {
        out[2] = -1.0;
    } else {
        let a = if angle != 0.0 { angle } else { angles[1] };
        out[0] = js::cos((a / 180.0) * pi);
        out[1] = js::sin((a / 180.0) * pi);
    }
    let p = if pitch != 0.0 { pitch } else { angles[0] };
    out[2] = js::sin((p / 180.0) * pi);
    out[0] *= js::cos((p / 180.0) * pi);
    out[1] *= js::cos((p / 180.0) * pi);
    out
}

fn num(s: Option<&str>) -> f64 {
    s.and_then(|s| s.trim().parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0)
}

/// The map's light_environment.
pub fn parse_light_environment(entities: &[BspEntity]) -> Option<SunLight> {
    let e = entities.iter().find(|e| e.classname() == "light_environment")?;
    let color = e.get("_light").and_then(parse_light_string).unwrap_or([0.0; 3]);
    let ambient = e.get("_ambient").and_then(parse_light_string).unwrap_or(color.map(|c| c * 0.5));
    let ang: Vec<f64> = e.get("angles").unwrap_or("0 0 0").split_whitespace().map(|p| num(Some(p))).collect();
    let at = |i: usize| ang.get(i).copied().unwrap_or(0.0);
    let n = light_normal_from_props([at(0), at(1), at(2)], num(e.get("angle")), num(e.get("pitch")));
    let l = js::hypot(&n);
    let l = if l == 0.0 { 1.0 } else { l };
    Some(SunLight { dir: n.map(|v| -v / l), color, ambient })
}

/// The sun from the world lights lump (emit_skylight 3, emit_skyambient 5), else light_environment.
pub fn find_sun(bsp: &BspFile, hdr: bool, scale: f64) -> Option<SunLight> {
    let use_hdr = hdr && !bsp.world_lights_hdr.is_empty();
    let lights = if use_hdr { &bsp.world_lights_hdr } else { &bsp.world_lights };
    let scale = if use_hdr { scale } else { 1.0 };
    let env = parse_light_environment(&bsp.entities);
    let Some(sky) = lights.iter().find(|l| l.kind == 3) else { return env };
    let n = [sky.normal.x, sky.normal.y, sky.normal.z];
    let len = js::hypot(&n);
    let len = if len == 0.0 { 1.0 } else { len };
    let rgb = |v: Vec3| [v.x * scale, v.y * scale, v.z * scale];
    Some(SunLight {
        dir: n.map(|v| -v / len),
        color: rgb(sky.intensity),
        ambient: lights
            .iter()
            .find(|l| l.kind == 5)
            .map(|a| rgb(a.intensity))
            .or(env.map(|e| e.ambient))
            .unwrap_or([0.0; 3]),
    })
}
