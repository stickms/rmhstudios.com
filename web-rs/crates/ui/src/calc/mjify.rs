//! The arithmetic of /mjify (`features/mjify/engine/constants.ts`, `image.ts` and `draw.ts`): crop, resample, the
//! overlap preview, names, stored assignments and drawing mode's brush. No browser here.

pub const SIDE_MIN: usize = 64;
pub const SIDE_MAX: usize = 256;
pub const SIDE_DEFAULT: usize = 128;
pub const PROXIMITY_MAX: u32 = 50;
pub const PROXIMITY_DEFAULT: u32 = 13;
pub const SWAPS_PER_PIXEL: u32 = 32;
pub const MAX_SOURCE_SIDE: f64 = 512.0;
pub const PREVIEW_SIDE: usize = 128;
pub const OVERLAP_SIDE: usize = 64;
const NAME_MAX_CHARS: usize = 20;
pub const NAME_INPUT_MAX: usize = 32;
pub const SIM_SPACE: f64 = 1024.0;
pub const DST_FORCE: f64 = 0.13;
pub const STAGE_MAX_BACKING: f64 = 1280.0;
pub const DRAW_SIDE: usize = 128;
const DRAW_CELLS: usize = DRAW_SIDE * DRAW_SIDE;
pub const DRAW_COLORS: [u32; 5] = [0x000000, 0x86d9e3, 0x383232, 0xd49976, 0x793025];
pub const IDB_STORE: &str = "presets";
pub const HAS_MJIFIED_KEY: &str = "rmh-mjify-once";
pub const IDLE_PREF_KEY: &str = "rmh-idle-mjify";

/// An RGB image, 3 bytes a pixel, row by row.
#[derive(Clone)]
pub struct Rgb {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

/// `x`, `y`: -1 (left, top) to 1. `scale`: 1 (fit) to 5.
#[derive(Clone, Copy)]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

pub const NO_CROP: Crop = Crop { x: 0.0, y: 0.0, scale: 1.0 };

fn f32r(v: f64) -> f64 {
    f64::from(v as f32)
}

/// obamify's `CropScale::apply`, every step in f32 as the reference has it: x0, y0, side.
pub fn crop_rect(width: usize, height: usize, crop: Crop) -> (usize, usize, usize) {
    let (w, h) = (width as f64, height as f64);
    let scale = f32r(crop.scale);
    let s = if scale.is_nan() || scale < 1.0 { 1.0 } else { scale };
    let base = f32r(w.min(h));
    let side = f32r(base / s).floor().max(1.0).min(w).min(h);
    let max_x = f32r(w - side).max(0.0);
    let max_y = f32r(h - side).max(0.0);
    let offset = |v: f64| {
        let v = if v.is_nan() { -1.0 } else { f32r(v) };
        f32r(f32r(v.clamp(-1.0, 1.0) + 1.0) * 0.5)
    };
    (f32r(offset(crop.x) * max_x).floor() as usize, f32r(offset(crop.y) * max_y).floor() as usize, side as usize)
}

fn lanczos3(x: f64) -> f64 {
    if x == 0.0 {
        return 1.0;
    }
    if x <= -3.0 || x >= 3.0 {
        return 0.0;
    }
    let px = std::f64::consts::PI * x;
    (3.0 * px.sin() * (px / 3.0).sin()) / (px * px)
}

/// The taps of one axis: how many, and for each output sample their source indices and weights.
fn axis_weights(size: usize, side: usize) -> (usize, Vec<usize>, Vec<f32>) {
    let ratio = size as f64 / side as f64;
    let kernel = ratio.max(1.0);
    let support = 3.0 * kernel;
    let taps = (support * 2.0).ceil() as usize + 1;
    let mut index = vec![0; side * taps];
    let mut weight = vec![0f32; side * taps];
    for i in 0..side {
        let center = (i as f64 + 0.5) * ratio;
        let first = (center - support).floor() as isize;
        let base = i * taps;
        let mut sum = 0.0;
        for t in 0..taps {
            let j = first + t as isize;
            let w = lanczos3((j as f64 + 0.5 - center) / kernel);
            index[base + t] = j.clamp(0, size as isize - 1) as usize;
            weight[base + t] = w as f32;
            sum += w;
        }
        if sum != 0.0 {
            for w in &mut weight[base..base + taps] {
                *w = (f64::from(*w) / sum) as f32;
            }
        }
    }
    (taps, index, weight)
}

/// The square `crop` selects, resampled to `side` by `side` (Lanczos-3, edges clamped), or copied when it is that size.
pub fn apply_crop(image: &Rgb, crop: Crop, side: usize) -> Vec<u8> {
    let (x0, y0, size) = crop_rect(image.width, image.height, crop);
    let stride = side * 3;
    let mut out = vec![0u8; side * stride];
    if size == side {
        for y in 0..side {
            let from = ((y0 + y) * image.width + x0) * 3;
            out[y * stride..(y + 1) * stride].copy_from_slice(&image.data[from..from + stride]);
        }
        return out;
    }
    let (taps, index, weight) = axis_weights(size, side);
    let mut mid = vec![0f32; size * stride];
    for y in 0..size {
        let row = (y0 + y) * image.width + x0;
        for x in 0..side {
            let mut sum = [0f64; 3];
            for t in 0..taps {
                let k = f64::from(weight[x * taps + t]);
                let p = (row + index[x * taps + t]) * 3;
                for (c, sum) in sum.iter_mut().enumerate() {
                    *sum += f64::from(image.data[p + c]) * k;
                }
            }
            for c in 0..3 {
                mid[y * stride + x * 3 + c] = sum[c] as f32;
            }
        }
    }
    for y in 0..side {
        for x in 0..stride {
            let mut acc = 0.0;
            for t in 0..taps {
                acc += f64::from(mid[index[y * taps + t] * stride + x]) * f64::from(weight[y * taps + t]);
            }
            out[y * stride + x] = acc.clamp(0.0, 255.0).round() as u8;
        }
    }
    out
}

const BLUR: usize = 5;

/// A separable gaussian (sigma 1.5), edges clamped.
fn blur(src: &[u8], side: usize) -> Vec<u8> {
    let mut kernel = [0f32; BLUR * 2 + 1];
    let mut sum = 0.0;
    for (at, k) in kernel.iter_mut().enumerate() {
        let i = at as f64 - BLUR as f64;
        let v = (-(i * i) / (2.0 * 1.5 * 1.5)).exp();
        *k = v as f32;
        sum += v;
    }
    for k in &mut kernel {
        *k = (f64::from(*k) / sum) as f32;
    }
    let stride = side * 3;
    let near = |at: usize, k: usize| (at + k).saturating_sub(BLUR).min(side - 1);
    let mut tmp = vec![0f32; side * stride];
    for y in 0..side {
        for x in 0..side {
            for c in 0..3 {
                let acc: f64 = (0..kernel.len())
                    .map(|k| f64::from(src[y * stride + near(x, k) * 3 + c]) * f64::from(kernel[k]))
                    .sum();
                tmp[y * stride + x * 3 + c] = acc as f32;
            }
        }
    }
    let mut out = vec![0u8; side * stride];
    for y in 0..side {
        for x in 0..stride {
            let acc: f64 =
                (0..kernel.len()).map(|k| f64::from(tmp[near(y, k) * stride + x]) * f64::from(kernel[k])).sum();
            out[y * stride + x] = acc.round() as u8;
        }
    }
    out
}

/// obamify's `blend_rgb_images`: the mean of the blurs plus half of both images' high-pass layers.
pub fn overlap_preview(a: &[u8], b: &[u8], side: usize) -> Vec<u8> {
    let (ga, gb) = (blur(a, side), blur(b, side));
    (0..a.len())
        .map(|i| {
            let low = 0.5 * (f64::from(ga[i]) + f64::from(gb[i]));
            let high = f64::from(a[i]) - f64::from(ga[i]) + (f64::from(b[i]) - f64::from(gb[i]));
            (low + 0.5 * high).clamp(0.0, 255.0).round() as u8
        })
        .collect()
}

pub fn rgba(rgb: &[u8]) -> Vec<u8> {
    rgb.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect()
}

/// A file's name without its extension, cut to 20 characters.
pub fn default_name(file: &str) -> String {
    let stem = match file.rfind('.') {
        Some(dot) if dot > 0 => &file[..dot],
        _ => file,
    };
    let stem = if stem.is_empty() { "untitled" } else { stem };
    stem.chars().take(NAME_MAX_CHARS).collect()
}

/// "x", "x v2", "x v3".
pub fn next_version(name: &str) -> String {
    if let Some(at) = name.rfind(" v") {
        let tail = &name[at + 2..];
        let digits = tail.strip_prefix('+').unwrap_or(tail);
        if !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
            && let Ok(version) = digits.parse::<u64>()
            && version < u64::from(u32::MAX)
        {
            return [&name[..at], " v", &(version + 1).to_string()].concat();
        }
    }
    [name, " v2"].concat()
}

pub fn gif_name(name: &str, reverse: bool) -> String {
    let safe: String =
        name.chars().map(|c| if c.is_ascii_alphanumeric() || " _.-".contains(c) { c } else { '_' }).collect();
    [if reverse { "unmjify_" } else { "mjify_" }, &safe, ".gif"].concat()
}

pub fn scale_proximity(proximity: u32, side: usize) -> u32 {
    (f64::from(proximity) / (side as f64 / 128.0)) as u32
}

/// Little-endian u16, as the database and the built-in presets hold assignments.
pub fn encode_assignments(a: &[u32]) -> Vec<u8> {
    a.iter().flat_map(|v| (*v as u16).to_le_bytes()).collect()
}

pub fn decode_assignments(bytes: &[u8]) -> Vec<u32> {
    bytes.as_chunks::<2>().0.iter().map(|b| u32::from(u16::from_le_bytes(*b))).collect()
}

pub fn is_permutation(a: &[u32]) -> bool {
    let mut seen = vec![false; a.len()];
    a.iter().all(|&v| seen.get_mut(v as usize).is_some_and(|s| !std::mem::replace(s, true)))
}

/// The source colors by cell as the settled picture shows them: by target cell, the color of the cell that lands there.
pub fn settled_colors(source: &[u8], assignments: &[u32]) -> Vec<u8> {
    let mut out = vec![0; assignments.len() * 4];
    for (cell, &from) in assignments.iter().enumerate() {
        let from = from as usize * 3;
        if let Some(color) = source.get(from..from + 3) {
            out[cell * 4..cell * 4 + 3].copy_from_slice(color);
        }
        out[cell * 4 + 3] = 255;
    }
    out
}

/// Every cell at its home position, x and y in sim units.
pub fn grid(side: usize) -> Vec<f32> {
    let step = SIM_SPACE / side as f64;
    (0..side * side)
        .flat_map(|i| [((i % side) as f64 + 0.5) * step, ((i / side) as f64 + 0.5) * step])
        .map(|v| v as f32)
        .collect()
}

/// A drawing: the painted colors and stroke ids by source cell.
pub struct Drawing {
    colors: Vec<f32>,
    pub stroke_ids: Vec<u32>,
    pub strokes: u32,
}

impl Default for Drawing {
    /// A blank canvas is white.
    fn default() -> Self {
        Self { colors: vec![1.0; DRAW_CELLS * 3], stroke_ids: vec![0; DRAW_CELLS], strokes: 0 }
    }
}

impl Drawing {
    /// obamify's `draw`: cells near the segment are blended toward `color` and take the stroke's id. Returns them.
    pub fn brush(
        &mut self,
        positions: &[f32],
        from: Option<(f64, f64)>,
        to: (f64, f64),
        color: u32,
        stroke: u32,
    ) -> Vec<u32> {
        let limit = if color == 0 { 15.0 } else { 25.0 } + 5.0;
        let (x0, y0) = from.unwrap_or(to);
        let (dx, dy) = (to.0 - x0, to.1 - y0);
        let channel = |shift: u32| f64::from((color >> shift) & 255) / 255.0;
        let paint = [channel(16), channel(8), channel(0)];
        let mut touched = Vec::new();
        for (i, p) in positions.as_chunks::<2>().0.iter().take(DRAW_CELLS).enumerate() {
            let (px, py) = (f64::from(p[0]), f64::from(p[1]));
            let length = dx * dx + dy * dy;
            let t = if length == 0.0 { 0.0 } else { (((px - x0) * dx + (py - y0) * dy) / length).clamp(0.0, 1.0) };
            let dist = (px - (x0 + t * dx)).hypot(py - (y0 + t * dy));
            if dist.is_nan() || dist >= limit {
                continue;
            }
            let a = ((limit - dist) / 5.0).clamp(0.0, 1.0) * 0.5;
            for (c, paint) in paint.iter().enumerate() {
                let old = f64::from(self.colors[i * 3 + c]);
                self.colors[i * 3 + c] = ((1.0 - a) * old + a * paint) as f32;
            }
            self.stroke_ids[i] = stroke;
            touched.push(i as u32);
        }
        touched
    }

    pub fn rgb(&self) -> Vec<u8> {
        self.colors.iter().map(|&c| (f64::from(c) * 256.0).floor().clamp(0.0, 255.0) as u8).collect()
    }
}

/// The destination force of a painted cell.
pub fn stroke_force(stroke: u32) -> f64 {
    0.05 + (f64::from(stroke) * 0.004).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_the_typescript() {
        assert_eq!(default_name("photo.final.png"), "photo.final");
        assert_eq!(default_name(".png"), ".png");
        assert_eq!(default_name(""), "untitled");
        assert_eq!(next_version("x"), "x v2");
        assert_eq!(next_version("x v2"), "x v3");
        assert_eq!(next_version("x vbar"), "x vbar v2");
        assert_eq!(gif_name("a/b é", true), "unmjify_a_b _.gif");
        assert_eq!(scale_proximity(13, 256), 6);
    }

    #[test]
    fn crops_and_assignments() {
        assert_eq!(crop_rect(200, 100, NO_CROP), (50, 0, 100));
        assert_eq!(crop_rect(100, 100, Crop { x: 1.0, y: -1.0, scale: 2.0 }), (50, 0, 50));
        let image = Rgb { width: 4, height: 4, data: vec![7; 48] };
        assert_eq!(apply_crop(&image, NO_CROP, 2), vec![7; 12]);
        assert_eq!(decode_assignments(&encode_assignments(&[3, 0, 65535])), vec![3, 0, 65535]);
        assert!(is_permutation(&[1, 0]) && !is_permutation(&[1, 1]) && !is_permutation(&[2, 0]));
    }
}
