//! The game's texture files (VTF): one frame, at its full size, as RGBA. A format that no HUD uses is None, and the
//! picture then counts as missing.

use super::{Pixels, byte};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Rgba8888,
    Abgr8888,
    Rgb888,
    Bgr888,
    Rgb565,
    I8,
    Ia88,
    A8,
    Argb8888,
    Bgra8888,
    Dxt1,
    Dxt3,
    Dxt5,
    Bgrx8888,
    Bgr565,
    Bgrx5551,
    Bgra4444,
    Bgra5551,
    /// Two channels of a normal map, shown as red and green.
    Uv88,
}

impl Format {
    fn of(id: i32) -> Option<Self> {
        Some(match id {
            0 => Self::Rgba8888,
            1 => Self::Abgr8888,
            2 => Self::Rgb888,
            3 => Self::Bgr888,
            4 => Self::Rgb565,
            5 => Self::I8,
            6 => Self::Ia88,
            8 => Self::A8,
            11 => Self::Argb8888,
            12 => Self::Bgra8888,
            // The second is said to have one bit of alpha, and is laid out the same.
            13 | 20 => Self::Dxt1,
            14 => Self::Dxt3,
            15 => Self::Dxt5,
            16 => Self::Bgrx8888,
            17 => Self::Bgr565,
            18 => Self::Bgrx5551,
            19 => Self::Bgra4444,
            21 => Self::Bgra5551,
            22 => Self::Uv88,
            _ => return None,
        })
    }

    /// Of a block of 4 by 4, or else of a pixel.
    fn unit(self) -> (bool, usize) {
        match self {
            Self::Dxt1 => (true, 8),
            Self::Dxt3 | Self::Dxt5 => (true, 16),
            Self::Rgba8888 | Self::Abgr8888 | Self::Argb8888 | Self::Bgra8888 | Self::Bgrx8888 => (false, 4),
            Self::Rgb888 | Self::Bgr888 => (false, 3),
            Self::I8 | Self::A8 => (false, 1),
            _ => (false, 2),
        }
    }

    /// Bytes of a picture that wide and high.
    fn size(self, w: u32, h: u32) -> u64 {
        let (blocks, unit) = self.unit();
        let (w, h) = if blocks { (w.div_ceil(4), h.div_ceil(4)) } else { (w, h) };
        u64::from(w) * u64::from(h) * unit as u64
    }
}

/// Channels of five, six and five bits, the highest first, not yet cut to whole numbers.
fn rgb565(v: u16) -> [f64; 3] {
    let five = |bits: u16| f64::from(bits & 31) * 8.25;
    let green = f64::from((v >> 5) & 63) * 4.0625;
    [five(v >> 11), green, five(v)]
}

type Rgba8 = [u8; 4];

/// The four colours of a block, and the two bits of each of its pixels.
fn colors(block: &[u8; 8], opaque: bool) -> ([Rgba8; 4], u32) {
    let [a, b, c, d, bits @ ..] = *block;
    let (c0, c1) = (u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
    let (from, to) = (rgb565(c0), rgb565(c1));
    let mix = |p: f64, q: f64, of: f64| {
        let [r, g, b] = [0, 1, 2].map(|i| byte((p * from[i] + q * to[i]) / of));
        [r, g, b, 255]
    };
    let (third, fourth) =
        if c0 > c1 || opaque { (mix(2.0, 1.0, 3.0), mix(1.0, 2.0, 3.0)) } else { (mix(1.0, 1.0, 2.0), [0; 4]) };
    ([mix(1.0, 0.0, 1.0), mix(0.0, 1.0, 1.0), third, fourth], u32::from_le_bytes(bits))
}

/// The alpha of each pixel of a block.
fn alphas(block: [u8; 8], format: Format) -> [u8; 16] {
    let mut out = [0; 16];
    if format == Format::Dxt3 {
        for (i, to) in out.iter_mut().enumerate() {
            *to = ((block[i / 2] >> (4 * (i % 2))) & 15) * 17;
        }
        return out;
    }
    let (a0, a1) = (f64::from(block[0]), f64::from(block[1]));
    let steps = if a0 > a1 { 7 } else { 5 };
    let mut table = [block[0], block[1], 0, 0, 0, 0, 0, 255];
    for i in 1..steps {
        let (p, q) = ((steps - i) as f64, i as f64);
        table[i + 1] = byte((p * a0 + q * a1) / steps as f64);
    }
    let bits = u64::from_le_bytes(block) >> 16;
    for (i, to) in out.iter_mut().enumerate() {
        *to = table[(bits >> (3 * i)) as usize & 7];
    }
    out
}

fn blocks(from: &[u8], w: usize, h: usize, format: Format) -> Vec<u8> {
    let mut out = vec![0; w * h * 4];
    let unit = format.unit().1;
    for (at, block) in from.chunks_exact(unit).enumerate() {
        let (left, top) = (at % w.div_ceil(4) * 4, at / w.div_ceil(4) * 4);
        let (Some((head, _)), Some((_, tail))) = (block.split_first_chunk::<8>(), block.split_last_chunk::<8>()) else {
            continue;
        };
        let (table, bits) = colors(tail, format != Format::Dxt1);
        let alpha = (format != Format::Dxt1).then(|| alphas(*head, format));
        for y in 0..4.min(h.saturating_sub(top)) {
            for x in 0..4.min(w.saturating_sub(left)) {
                let i = y * 4 + x;
                let mut color = table[(bits >> (2 * i)) as usize & 3];
                if let Some(alpha) = alpha {
                    color[3] = alpha[i];
                }
                let to = ((top + y) * w + left + x) * 4;
                out[to..to + 4].copy_from_slice(&color);
            }
        }
    }
    out
}

fn pixel(p: &[u8], format: Format) -> Rgba8 {
    let at = |i: usize| p.get(i).copied().unwrap_or(0);
    let v = u16::from_le_bytes([at(0), at(1)]);
    let five = |bits: u16| {
        let n = (bits & 31) as u8;
        n << 3 | n >> 2
    };
    let four = |bits: u16| (bits & 15) as u8 * 17;
    match format {
        Format::Rgba8888 => [at(0), at(1), at(2), at(3)],
        Format::Abgr8888 => [at(3), at(2), at(1), at(0)],
        Format::Argb8888 => [at(1), at(2), at(3), at(0)],
        Format::Bgra8888 => [at(2), at(1), at(0), at(3)],
        Format::Bgrx8888 | Format::Bgr888 => [at(2), at(1), at(0), 255],
        Format::Rgb888 => [at(0), at(1), at(2), 255],
        Format::Rgb565 => {
            let [r, g, b] = rgb565(v).map(byte);
            [r, g, b, 255]
        }
        Format::Bgr565 => {
            let [b, g, r] = rgb565(v).map(byte);
            [r, g, b, 255]
        }
        Format::I8 => [at(0), at(0), at(0), 255],
        Format::Ia88 => [at(0), at(0), at(0), at(1)],
        Format::A8 => [255, 255, 255, at(0)],
        Format::Bgrx5551 => [five(v >> 10), five(v >> 5), five(v), 255],
        Format::Bgra5551 => [five(v >> 10), five(v >> 5), five(v), if v >> 15 == 0 { 0 } else { 255 }],
        Format::Bgra4444 => [four(v >> 8), four(v >> 4), four(v), four(v >> 12)],
        Format::Uv88 => [at(0), at(1), 128, 255],
        Format::Dxt1 | Format::Dxt3 | Format::Dxt5 => [0; 4],
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Vtf {
    pub pixels: Pixels,
    /// How many the file has, and which of them this is.
    pub frames: u32,
    pub frame: u32,
}

/// A frame past the last is the last.
pub fn decode(file: &[u8], frame: u32) -> Option<Vtf> {
    if file.len() < 64 || !file.starts_with(b"VTF\0") {
        return None;
    }
    let u16_at = |at: usize| Some(u16::from_le_bytes(*file.get(at..)?.first_chunk()?));
    let u32_at = |at: usize| Some(u32::from_le_bytes(*file.get(at..)?.first_chunk()?));
    let (width, height) = (u32::from(u16_at(16)?), u32::from(u16_at(18)?));
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return None;
    }
    let format = Format::of(u32_at(52)? as i32)?;
    let frames = u32::from(u16_at(24)?).max(1);
    let frame = frame.min(frames - 1);

    // From 7.3 on the file lists where its parts are. Older ones have the picture after the header and a thumbnail.
    let listed = || {
        let count = u32_at(68).filter(|_| u32_at(8).is_some_and(|minor| minor >= 3) && file.len() >= 80)?.min(32);
        let mut all = file[80..].as_chunks::<8>().0.iter().take(count as usize);
        all.find(|part| part.starts_with(&[0x30, 0, 0])).and_then(|part| Some(u32::from_le_bytes(*part.last_chunk()?)))
    };
    let start = match listed() {
        Some(start) => u64::from(start),
        None => {
            let thumbnail = Format::of(u32_at(57)? as i32).map_or(0, |low| {
                let (w, h) = (u32::from(file[61]), u32::from(file[62]));
                if w > 0 && h > 0 { low.size(w, h) } else { 0 }
            });
            u64::from(u32_at(12)?) + thumbnail
        }
    };
    // The smaller copies come first, the smallest before all, and each has every frame.
    let smaller = (1..u32::from(file[56])).map(|m| {
        let half = |side: u32| side.wrapping_shr(m).max(1);
        format.size(half(width), half(height)) * u64::from(frames)
    });
    let need = format.size(width, height);
    let start = start + smaller.sum::<u64>() + need * u64::from(frame);
    let from = file.get(usize::try_from(start).ok()?..)?.get(..usize::try_from(need).ok()?)?;

    let (w, h) = (width as usize, height as usize);
    let data = match format.unit() {
        (true, _) => blocks(from, w, h, format),
        (false, unit) => {
            let mut out = Vec::with_capacity(w * h * 4);
            for p in from.chunks_exact(unit) {
                out.extend(pixel(p, format));
            }
            out
        }
    };
    Some(Vtf { pixels: Pixels { width, height, data }, frames, frame })
}
