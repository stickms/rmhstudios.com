//! Lightmaps (render/lightmap.ts): ColorRGBExp32 decoding, Source's LDR lightmap encoding and the atlas every world
//! face samples.
//!
//! The look follows Source's LDR path: a luxel's linear value L (0..4) is stored as round(255 · L^(1/2.2) / 2)
//! (`lineartolightmap`, overbright 2), and the shader recovers L as (texel · 2)^2.2.

#![allow(clippy::neg_cmp_op_on_partial_ord)] // a NaN goes the way the TypeScript takes it

use crate::manifest::Game;
use source_formats::bsp::{BspFace, BspFile};
use std::sync::LazyLock;

/// SDK OVERBRIGHT.
pub const OVERBRIGHT: f64 = 2.0;
/// The mat_monitorgamma default.
pub const LIGHTMAP_GAMMA: f64 = 2.2;

/// The SDK's lineartolightmap\[4096\]: index = round(L · 1024), L in 0..4.
static LINEAR_TO_LIGHTMAP: LazyLock<[u8; 4096]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let f = libm::pow(i as f64 / 1024.0, 1.0 / LIGHTMAP_GAMMA);
        (f * 255.0 * (1.0 / OVERBRIGHT)).round().clamp(0.0, 255.0) as u8
    })
});

/// The SDK's LinearToLightmap: linear luxel value → 8-bit lightmap texel.
pub fn linear_to_lightmap(f: f64) -> u8 {
    let i = source_formats::math::js::round(f * 1024.0);
    let i = if !(i >= 0.0) { 0.0 } else { i.min(4095.0) };
    LINEAR_TO_LIGHTMAP[i as usize]
}

/// What the shader recovers from a texel (linear light).
pub fn lightmap_texel_to_linear(texel: u8) -> f64 {
    libm::pow(f64::from(texel) / 255.0 * OVERBRIGHT, LIGHTMAP_GAMMA)
}

/// 2^e / 255 for the signed exponent byte (index e + 128).
static EXP_SCALE: LazyLock<[f32; 256]> =
    LazyLock::new(|| std::array::from_fn(|i| (libm::pow(2.0, i as f64 - 128.0) / 255.0) as f32));

/// The ColorRGBExp32 at byte offset `o` → linear RGB. The caller has checked that four bytes are there.
pub fn decode_rgbe(src: &[u8], o: usize, out: &mut [f32]) {
    let s = f64::from(EXP_SCALE[(i32::from(src[o + 3] as i8) + 128) as usize]);
    for k in 0..3 {
        out[k] = (f64::from(src[o + k]) * s) as f32;
    }
}

/// The HDR → LDR brightness factor of a package that ships only the HDR lump, per game, measured as the median luxel
/// ratio over the published maps that have both (CS:GO's is not calibrated).
pub fn hdr_to_ldr_scale(game: Game) -> f64 {
    match game {
        Game::Tf2 | Game::Csgo => 1.0,
        Game::Hl2 => 1.7,
        Game::Portal => 1.55,
    }
}

/// The median LDR/HDR luxel ratio of a BSP that has both lighting lumps, or `None`. Luxels clipped by the LDR range or
/// near black are left out.
pub fn measure_hdr_scale(bsp: &BspFile, stride: usize) -> Option<f64> {
    let ldr = &bsp.lighting;
    let hdr = &bsp.lighting_hdr;
    let hdr_faces = if bsp.faces_hdr.len() == bsp.faces.len() { &bsp.faces_hdr } else { &bsp.faces };
    if ldr.is_empty() || hdr.is_empty() {
        return None;
    }
    let mut ratios: Vec<f64> = Vec::new();
    let mut a = [0.0f32; 3];
    let mut b = [0.0f32; 3];
    for i in (0..bsp.faces.len()).step_by(stride.max(1)) {
        let fl = &bsp.faces[i];
        let fh = &hdr_faces[i];
        let (Ok(lo), Ok(ho)) = (usize::try_from(fl.light_ofs), usize::try_from(fh.light_ofs)) else { continue };
        for k in (0..luxels_of(fl)).step_by(3) {
            if lo + k * 4 + 4 > ldr.len() || ho + k * 4 + 4 > hdr.len() {
                break;
            }
            decode_rgbe(ldr, lo + k * 4, &mut a);
            decode_rgbe(hdr, ho + k * 4, &mut b);
            let la = f64::from(a[0]) + f64::from(a[1]) + f64::from(a[2]);
            let lb = f64::from(b[0]) + f64::from(b[1]) + f64::from(b[2]);
            if la > 0.05 && la < 2.5 && lb > 1e-4 {
                ratios.push(la / lb);
            }
        }
    }
    if ratios.len() < 16 {
        return None;
    }
    ratios.sort_by(f64::total_cmp);
    Some(ratios[ratios.len() >> 1])
}

/// A face's luxel block, width and height. A broken file's negative or huge size gives nothing.
fn block_size(face: &BspFace) -> (usize, usize) {
    let side = |v: i32| if (0..1024).contains(&v) { v as usize + 1 } else { 0 };
    (side(face.lightmap_texture_size_in_luxels[0]), side(face.lightmap_texture_size_in_luxels[1]))
}

fn luxels_of(face: &BspFace) -> usize {
    let (w, h) = block_size(face);
    w * h
}

// --- packing -------------------------------------------------------------------------

#[derive(Debug)]
pub struct PackResult {
    pub width: usize,
    pub height: usize,
    /// Inner (unpadded) x, y per input rectangle; -1 when the rectangle is empty.
    pub xy: Vec<i32>,
}

/// Shelf-packs rectangles (w, h pairs, each padded by `pad` on every side) into the smallest power-of-two atlas up to
/// `max_size`², tallest first. `None` when they do not fit.
pub fn pack_rects(sizes: &[usize], max_size: usize, pad: usize) -> Option<PackResult> {
    let n = sizes.len() / 2;
    let mut order = Vec::new();
    let mut area = 0usize;
    for i in 0..n {
        let (w, h) = (sizes[i * 2], sizes[i * 2 + 1]);
        if w == 0 || h == 0 {
            continue;
        }
        order.push(i);
        area += (w + pad * 2) * (h + pad * 2);
    }
    order.sort_by(|&a, &b| sizes[b * 2 + 1].cmp(&sizes[a * 2 + 1]).then(sizes[b * 2].cmp(&sizes[a * 2])));
    let mut best: Option<PackResult> = None;
    let mut width = 64;
    while width <= max_size {
        if width * max_size >= area {
            let mut xy = vec![-1i32; n * 2];
            let (mut x, mut y, mut shelf) = (0, 0, 0);
            let mut ok = true;
            for &i in &order {
                let w = sizes[i * 2] + pad * 2;
                let h = sizes[i * 2 + 1] + pad * 2;
                if w > width {
                    ok = false;
                    break;
                }
                if x + w > width {
                    y += shelf;
                    x = 0;
                    shelf = 0;
                }
                xy[i * 2] = (x + pad) as i32;
                xy[i * 2 + 1] = (y + pad) as i32;
                x += w;
                shelf = shelf.max(h);
            }
            let used = y + shelf;
            if ok && used <= max_size {
                let height = used.max(1).next_power_of_two();
                let better = best.as_ref().is_none_or(|b| {
                    width * height < b.width * b.height
                        || (width * height == b.width * b.height && width.max(height) < b.width.max(b.height))
                });
                if better {
                    best = Some(PackResult { width, height, xy });
                }
            }
        }
        width *= 2;
    }
    best
}

// --- the atlas -----------------------------------------------------------------------

/// SURF_* flags read here.
pub const SURF_SKY2D: i32 = 0x2;
pub const SURF_SKY: i32 = 0x4;
pub const SURF_NOLIGHT: i32 = 0x400;
pub const SURF_BUMPLIGHT: i32 = 0x800;
pub const SURF_NODRAW: i32 = 0x80;

#[derive(Debug, Default)]
pub struct LightmapAtlas {
    pub width: usize,
    pub height: usize,
    /// RGBA8, lineartolightmap-encoded.
    pub data: Vec<u8>,
    /// Per face: inner x, y of its luxel block, or -1 (no lightmap: use `white`).
    pub face_xy: Vec<i32>,
    /// Texel coordinates (not normalised) of a block centre whose light is 1.0.
    pub white: [f64; 2],
    /// Luxels written.
    pub luxels: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct LightmapAtlasOptions {
    /// Use the HDR lump (and the HDR face lump's offsets when present).
    pub hdr: bool,
    /// Multiplier on every luxel (HDR calibration).
    pub scale: f64,
    pub max_size: usize,
}

impl Default for LightmapAtlasOptions {
    fn default() -> Self {
        LightmapAtlasOptions { hdr: false, scale: 1.0, max_size: 4096 }
    }
}

/// The byte offset of a face's style-0 luxel block (the SDK's bump layout: the flat block comes first).
pub fn face_style0_offset(face: &BspFace, bumped: bool) -> Option<usize> {
    let ofs = usize::try_from(face.light_ofs).ok()?;
    let k = face.styles.iter().position(|&s| s == 0)?;
    Some(ofs + k * if bumped { 4 } else { 1 } * luxels_of(face) * 4)
}

/// Builds the lightmap atlas of a BSP (style 0; bumped faces use their flat lightmap).
pub fn build_lightmap_atlas(bsp: &BspFile, opts: LightmapAtlasOptions) -> LightmapAtlas {
    let lighting = if opts.hdr { &bsp.lighting_hdr } else { &bsp.lighting };
    let faces = if opts.hdr && bsp.faces_hdr.len() == bsp.faces.len() { &bsp.faces_hdr } else { &bsp.faces };
    let n_faces = bsp.faces.len();
    let mut sizes = vec![0usize; (n_faces + 1) * 2];
    let mut offsets = vec![None; n_faces];
    for i in 0..n_faces {
        let f = &faces[i];
        let Some(ti) = usize::try_from(f.tex_info).ok().and_then(|t| bsp.tex_info.get(t)) else { continue };
        if ti.flags & (SURF_SKY | SURF_SKY2D | SURF_NODRAW) != 0 {
            continue;
        }
        let Some(ofs) = face_style0_offset(f, ti.flags & SURF_BUMPLIGHT != 0) else { continue };
        let (w, h) = block_size(f);
        if ofs + w * h * 4 > lighting.len() {
            continue;
        }
        offsets[i] = Some(ofs);
        sizes[i * 2] = w;
        sizes[i * 2 + 1] = h;
    }
    // The white block (light 1.0) for lit materials on faces without a lightmap.
    sizes[n_faces * 2] = 2;
    sizes[n_faces * 2 + 1] = 2;
    let pack = pack_rects(&sizes, opts.max_size, 1);
    let width = pack.as_ref().map_or(4, |p| p.width);
    let height = pack.as_ref().map_or(4, |p| p.height);
    let mut data = vec![0u8; width * height * 4];
    let mut face_xy = vec![-1i32; n_faces * 2];
    let mut rgb = [0.0f32; 3];
    let mut luxels = 0;
    let put = |data: &mut [u8], x: usize, y: usize, c: [u8; 3]| {
        let o = (y * width + x) * 4;
        data[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
    };
    if let Some(pack) = &pack {
        for i in 0..n_faces {
            let Some(ofs) = offsets[i] else { continue };
            let (x0, y0) = (pack.xy[i * 2], pack.xy[i * 2 + 1]);
            if x0 < 0 {
                continue;
            }
            face_xy[i * 2] = x0;
            face_xy[i * 2 + 1] = y0;
            let (x0, y0) = (x0 as usize, y0 as usize);
            let (w, h) = (sizes[i * 2], sizes[i * 2 + 1]);
            for t in 0..h {
                for s in 0..w {
                    decode_rgbe(lighting, ofs + (t * w + s) * 4, &mut rgb);
                    let c = rgb.map(|v| linear_to_lightmap(f64::from(v) * opts.scale));
                    put(&mut data, x0 + s, y0 + t, c);
                }
            }
            luxels += w * h;
            pad_block(&mut data, width, x0, y0, w, h);
        }
    }
    let (wx, wy) = pack.as_ref().map_or((1, 1), |p| (p.xy[n_faces * 2] as usize, p.xy[n_faces * 2 + 1] as usize));
    let one = linear_to_lightmap(1.0);
    for t in 0..4 {
        for s in 0..4 {
            put(&mut data, wx + s - 1, wy + t - 1, [one; 3]);
        }
    }
    LightmapAtlas { width, height, data, face_xy, white: [(wx + 1) as f64, (wy + 1) as f64], luxels }
}

/// Copies a block's edge texels into its 1-texel border (bilinear bleed guard).
fn pad_block(data: &mut [u8], width: usize, x0: usize, y0: usize, w: usize, h: usize) {
    let mut copy = |sx: usize, sy: usize, dx: usize, dy: usize| {
        let s = (sy * width + sx) * 4;
        data.copy_within(s..s + 4, (dy * width + dx) * 4);
    };
    for s in 0..w {
        copy(x0 + s, y0, x0 + s, y0 - 1);
        copy(x0 + s, y0 + h - 1, x0 + s, y0 + h);
    }
    for t in 0..h + 2 {
        let y = y0 + t - 1;
        copy(x0, y, x0 - 1, y);
        copy(x0 + w - 1, y, x0 + w, y);
    }
}
