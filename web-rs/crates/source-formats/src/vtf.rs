//! VTF textures 7.0 to 7.5 (formats/vtf.ts): the header, resources, and decoding one mip, frame, face and slice
//! to RGBA8. The high-res data is stored smallest mip first; within a mip: frames, faces, depth slices.

use crate::binary::{Result, err, f32_at, i32_at, subarray, u8_at, u16_at, u32_at};
use crate::math::js;

pub const IMAGE_FORMAT_RGBA8888: i32 = 0;
pub const IMAGE_FORMAT_ABGR8888: i32 = 1;
pub const IMAGE_FORMAT_RGB888: i32 = 2;
pub const IMAGE_FORMAT_BGR888: i32 = 3;
pub const IMAGE_FORMAT_RGB565: i32 = 4;
pub const IMAGE_FORMAT_I8: i32 = 5;
pub const IMAGE_FORMAT_IA88: i32 = 6;
pub const IMAGE_FORMAT_P8: i32 = 7;
pub const IMAGE_FORMAT_A8: i32 = 8;
pub const IMAGE_FORMAT_RGB888_BLUESCREEN: i32 = 9;
pub const IMAGE_FORMAT_BGR888_BLUESCREEN: i32 = 10;
pub const IMAGE_FORMAT_ARGB8888: i32 = 11;
pub const IMAGE_FORMAT_BGRA8888: i32 = 12;
pub const IMAGE_FORMAT_DXT1: i32 = 13;
pub const IMAGE_FORMAT_DXT3: i32 = 14;
pub const IMAGE_FORMAT_DXT5: i32 = 15;
pub const IMAGE_FORMAT_BGRX8888: i32 = 16;
pub const IMAGE_FORMAT_BGR565: i32 = 17;
pub const IMAGE_FORMAT_BGRX5551: i32 = 18;
pub const IMAGE_FORMAT_BGRA4444: i32 = 19;
pub const IMAGE_FORMAT_DXT1_ONEBITALPHA: i32 = 20;
pub const IMAGE_FORMAT_BGRA5551: i32 = 21;
pub const IMAGE_FORMAT_UV88: i32 = 22;
pub const IMAGE_FORMAT_UVWQ8888: i32 = 23;
pub const IMAGE_FORMAT_RGBA16161616F: i32 = 24;
pub const IMAGE_FORMAT_RGBA16161616: i32 = 25;
pub const IMAGE_FORMAT_UVLX8888: i32 = 26;
pub const IMAGE_FORMAT_R32F: i32 = 27;
pub const IMAGE_FORMAT_RGB323232F: i32 = 28;
pub const IMAGE_FORMAT_RGBA32323232F: i32 = 29;

pub const TEXTUREFLAGS_POINTSAMPLE: u32 = 0x1;
pub const TEXTUREFLAGS_TRILINEAR: u32 = 0x2;
pub const TEXTUREFLAGS_CLAMPS: u32 = 0x4;
pub const TEXTUREFLAGS_CLAMPT: u32 = 0x8;
pub const TEXTUREFLAGS_ANISOTROPIC: u32 = 0x10;
pub const TEXTUREFLAGS_HINT_DXT5: u32 = 0x20;
pub const TEXTUREFLAGS_SRGB: u32 = 0x40;
pub const TEXTUREFLAGS_NORMAL: u32 = 0x80;
pub const TEXTUREFLAGS_NOMIP: u32 = 0x100;
pub const TEXTUREFLAGS_NOLOD: u32 = 0x200;
pub const TEXTUREFLAGS_ALL_MIPS: u32 = 0x400;
pub const TEXTUREFLAGS_PROCEDURAL: u32 = 0x800;
pub const TEXTUREFLAGS_ONEBITALPHA: u32 = 0x1000;
pub const TEXTUREFLAGS_EIGHTBITALPHA: u32 = 0x2000;
pub const TEXTUREFLAGS_ENVMAP: u32 = 0x4000;
pub const TEXTUREFLAGS_RENDERTARGET: u32 = 0x8000;
pub const TEXTUREFLAGS_CLAMPU: u32 = 0x200_0000;
pub const TEXTUREFLAGS_SSBUMP: u32 = 0x800_0000;
pub const TEXTUREFLAGS_BORDER: u32 = 0x2000_0000;

const RSRC_LOW_RES_IMAGE: u32 = 0x01;
const RSRC_IMAGE: u32 = 0x30;
const RSRCF_HAS_NO_DATA_CHUNK: u8 = 0x02;

#[derive(Clone, Debug, Default)]
pub struct VtfHeader {
    pub version: [u32; 2],
    pub header_size: u32,
    pub width: u32,
    pub height: u32,
    pub flags: u32,
    pub num_frames: u32,
    pub start_frame: u32,
    pub reflectivity: [f32; 3],
    pub bump_scale: f32,
    pub image_format: i32,
    pub num_mip_levels: u32,
    pub low_res_image_format: i32,
    pub low_res_image_width: u32,
    pub low_res_image_height: u32,
    pub depth: u32,
    pub resources: Vec<VtfResource>,
    /// 1, or 6 for a cubemap (7 for old ones with a sphere map).
    pub faces: u32,
    pub image_data_offset: usize,
    /// `None` when a 7.3+ file has an image resource and no low-res one.
    pub low_res_data_offset: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct VtfResource {
    pub kind: u32,
    /// "CRC", "LOD", "TSO", or hex where it does not print.
    pub tag: String,
    pub flags: u8,
    /// Offset into the file, or the value itself when there is no data chunk.
    pub data: u32,
}

/// A decoded picture: RGBA8, rows from the top.
#[derive(Clone, Debug, Default)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The most pixels one image may have (16384 square, over any VTF the games hold).
const MAX_PIXELS: u64 = 1 << 28;

/// Bytes of one w by h image of one slice.
pub fn image_size(format: i32, w: u32, h: u32) -> u64 {
    let blocks = |v: u32| (v as u64).div_ceil(4).max(1);
    match format {
        IMAGE_FORMAT_DXT1 | IMAGE_FORMAT_DXT1_ONEBITALPHA => blocks(w) * blocks(h) * 8,
        IMAGE_FORMAT_DXT3 | IMAGE_FORMAT_DXT5 => blocks(w) * blocks(h) * 16,
        _ => (w as u64 * h as u64).saturating_mul(bytes_per_pixel(format) as u64),
    }
}

/// 0 for a block format or one not known.
pub fn bytes_per_pixel(format: i32) -> u32 {
    match format {
        IMAGE_FORMAT_RGBA8888
        | IMAGE_FORMAT_ABGR8888
        | IMAGE_FORMAT_ARGB8888
        | IMAGE_FORMAT_BGRA8888
        | IMAGE_FORMAT_BGRX8888
        | IMAGE_FORMAT_UVWQ8888
        | IMAGE_FORMAT_UVLX8888
        | IMAGE_FORMAT_R32F => 4,
        IMAGE_FORMAT_RGB888 | IMAGE_FORMAT_BGR888 | IMAGE_FORMAT_RGB888_BLUESCREEN | IMAGE_FORMAT_BGR888_BLUESCREEN => {
            3
        }
        IMAGE_FORMAT_RGB565
        | IMAGE_FORMAT_BGR565
        | IMAGE_FORMAT_BGRX5551
        | IMAGE_FORMAT_BGRA5551
        | IMAGE_FORMAT_BGRA4444
        | IMAGE_FORMAT_IA88
        | IMAGE_FORMAT_UV88 => 2,
        IMAGE_FORMAT_I8 | IMAGE_FORMAT_A8 | IMAGE_FORMAT_P8 => 1,
        IMAGE_FORMAT_RGBA16161616F | IMAGE_FORMAT_RGBA16161616 => 8,
        IMAGE_FORMAT_RGB323232F => 12,
        IMAGE_FORMAT_RGBA32323232F => 16,
        _ => 0,
    }
}

/// `Math.max(1, d >> mip)`; JavaScript shifts by the count's low five bits.
fn mip_dim(d: u32, mip: u32) -> u32 {
    (d >> (mip & 31)).max(1)
}

/// The header and, from 7.3, the resource directory.
pub fn parse_vtf_header(bytes: &[u8]) -> Result<VtfHeader> {
    if bytes.len() < 64 || !bytes.starts_with(b"VTF\0") {
        return err("vtf: bad signature");
    }
    let major = i32_at(bytes, 4)?;
    let minor = i32_at(bytes, 8)?;
    if major != 7 || !(0..=5).contains(&minor) {
        return err(format!("vtf: unsupported version {major}.{minor}"));
    }
    let header_size = u32::try_from(i32_at(bytes, 12)?).or_else(|_| err("vtf: header size"))?;
    let width = u16_at(bytes, 16)? as u32;
    let height = u16_at(bytes, 18)? as u32;
    let flags = u32_at(bytes, 20)?;
    let num_frames = (u16_at(bytes, 24)? as u32).max(1);
    let start_frame = u16_at(bytes, 26)? as u32;
    let reflectivity = [f32_at(bytes, 32)?, f32_at(bytes, 36)?, f32_at(bytes, 40)?];
    let bump_scale = f32_at(bytes, 48)?;
    let image_format = i32_at(bytes, 52)?;
    let num_mip_levels = u8_at(bytes, 56)? as u32;
    let low_res_image_format = i32_at(bytes, 57)?;
    let low_res_image_width = u8_at(bytes, 61)? as u32;
    let low_res_image_height = u8_at(bytes, 62)? as u32;
    let depth = if minor >= 2 { (u16_at(bytes, 63)? as u32).max(1) } else { 1 };

    // Envmaps have 6 faces, plus a sphere map before 7.5.
    let faces = if flags & TEXTUREFLAGS_ENVMAP == 0 {
        1
    } else if minor < 5 && start_frame != 0xffff {
        7
    } else {
        6
    };

    let mut resources = Vec::new();
    let mut image_data_offset = None;
    let mut low_res_data_offset = None;
    if minor >= 3 {
        let count = u32_at(bytes, 68)? as usize;
        for i in 0..count {
            let o = 80 + i * 8;
            let Some(entry) = bytes.get(o..o + 8) else { break };
            let tag_bytes = &entry[..3];
            let kind = u32::from_le_bytes([entry[0], entry[1], entry[2], 0]);
            let rflags = entry[3];
            let data = u32::from_le_bytes([entry[4], entry[5], entry[6], entry[7]]);
            let tag = if tag_bytes.iter().all(|c| (0x20..0x7f).contains(c)) {
                tag_bytes.iter().map(|&c| c as char).collect()
            } else {
                format!("0x{kind:x}")
            };
            resources.push(VtfResource { kind, tag, flags: rflags, data });
            if rflags & RSRCF_HAS_NO_DATA_CHUNK == 0 {
                if kind == RSRC_IMAGE {
                    image_data_offset = Some(data as usize);
                } else if kind == RSRC_LOW_RES_IMAGE {
                    low_res_data_offset = Some(data as usize);
                }
            }
        }
    }
    let image_data_offset = match image_data_offset {
        Some(o) => o,
        None => {
            // 7.0 to 7.2 (or no image resource): the thumbnail follows the header.
            low_res_data_offset = Some(header_size as usize);
            let low = if low_res_image_format >= 0 && low_res_image_width > 0 && low_res_image_height > 0 {
                image_size(low_res_image_format, low_res_image_width, low_res_image_height)
            } else {
                0
            };
            header_size as usize + low as usize
        }
    };

    Ok(VtfHeader {
        version: [major as u32, minor as u32],
        header_size,
        width,
        height,
        flags,
        num_frames,
        start_frame,
        reflectivity,
        bump_scale,
        image_format,
        num_mip_levels,
        low_res_image_format,
        low_res_image_width,
        low_res_image_height,
        depth,
        resources,
        faces,
        image_data_offset,
        low_res_data_offset,
    })
}

/// Byte offset of (mip, frame, face, slice) in the file.
pub fn vtf_image_offset(h: &VtfHeader, mip: u32, frame: u32, face: u32, slice: u32) -> u64 {
    let mut off = h.image_data_offset as u64;
    // Smaller mips come first.
    for m in (mip.saturating_add(1)..h.num_mip_levels).rev() {
        let size = image_size(h.image_format, mip_dim(h.width, m), mip_dim(h.height, m));
        let count = mip_dim(h.depth, m) as u64 * h.faces as u64 * h.num_frames as u64;
        off = off.saturating_add(size.saturating_mul(count));
    }
    let one = image_size(h.image_format, mip_dim(h.width, mip), mip_dim(h.height, mip));
    let index = (frame as u64 * h.faces as u64 + face as u64) * mip_dim(h.depth, mip) as u64 + slice as u64;
    off.saturating_add(one.saturating_mul(index))
}

#[derive(Clone, Copy, Debug, Default)]
pub struct VtfDecodeOptions {
    /// 0 is the largest. Held to what there is, as are the rest.
    pub mip: u32,
    pub frame: u32,
    pub face: u32,
    pub slice: u32,
}

/// Decodes one image of a VTF to RGBA8.
pub fn decode_vtf(bytes: &[u8], options: VtfDecodeOptions) -> Result<(Image, VtfHeader)> {
    let header = parse_vtf_header(bytes)?;
    let mip = options.mip.min(header.num_mip_levels.saturating_sub(1));
    let frame = options.frame.min(header.num_frames - 1);
    let face = options.face.min(header.faces - 1);
    let slice = options.slice.min(header.depth - 1);
    let width = mip_dim(header.width, mip);
    let height = mip_dim(header.height, mip);
    let off = vtf_image_offset(&header, mip, frame, face, slice);
    let size = image_size(header.image_format, width, height);
    if off.saturating_add(size) > bytes.len() as u64 {
        return err("vtf: image data out of range");
    }
    let data = &bytes[off as usize..(off + size) as usize];
    let rgba = decode_image(data, header.image_format, width, height)?;
    Ok((Image { width, height, rgba }, header))
}

/// The low-resolution thumbnail, or `None`.
pub fn decode_vtf_low_res(bytes: &[u8]) -> Result<Option<Image>> {
    let h = parse_vtf_header(bytes)?;
    let (width, height) = (h.low_res_image_width, h.low_res_image_height);
    let Some(off) = h.low_res_data_offset else { return Ok(None) };
    if h.low_res_image_format < 0 || width == 0 || height == 0 {
        return Ok(None);
    }
    let size = image_size(h.low_res_image_format, width, height) as usize;
    let src = subarray(bytes, off, off.saturating_add(size));
    let rgba = decode_image(src, h.low_res_image_format, width, height)?;
    Ok(Some(Image { width, height, rgba }))
}

fn half_to_float(h: u16) -> f64 {
    let s = if h & 0x8000 != 0 { -1.0 } else { 1.0 };
    let e = ((h >> 10) & 0x1f) as i32;
    let f = (h & 0x3ff) as f64;
    match e {
        0 => s * f * (1.0 / 16_777_216.0),
        31 => {
            if f != 0.0 {
                f64::NAN
            } else {
                s * f64::INFINITY
            }
        }
        _ => s * (1.0 + f / 1024.0) * libm::scalbn(1.0, e - 15),
    }
}

/// Linear HDR to 8-bit sRGB, clamped.
fn tonemap(v: f64) -> u8 {
    if v.is_nan() || v <= 0.0 {
        return 0;
    }
    if v >= 1.0 {
        return 255;
    }
    let s = if v <= 0.0031308 { v * 12.92 } else { 1.055 * libm::pow(v, 1.0 / 2.4) - 0.055 };
    js::round(s * 255.0) as u8
}

fn five(v: u16) -> u8 {
    ((v << 3) | (v >> 2)) as u8
}
fn six(v: u16) -> u8 {
    ((v << 2) | (v >> 4)) as u8
}

fn rgb565(c: u16) -> [u8; 3] {
    [five((c >> 11) & 0x1f), six((c >> 5) & 0x3f), five(c & 0x1f)]
}

/// The colour half of a block: 16 RGBA pixels.
fn dxt_colors(block: &[u8; 16], so: usize, dxt1: bool) -> [[u8; 4]; 16] {
    let c0 = u16::from_le_bytes([block[so], block[so + 1]]);
    let c1 = u16::from_le_bytes([block[so + 2], block[so + 3]]);
    let mut pal = [[0u8; 4]; 4];
    for (i, c) in [c0, c1].into_iter().enumerate() {
        let [r, g, b] = rgb565(c);
        pal[i] = [r, g, b, 255];
    }
    if !dxt1 || c0 > c1 {
        for k in 0..3 {
            let (a, b) = (pal[0][k] as u32, pal[1][k] as u32);
            pal[2][k] = ((2 * a + b + 1) / 3) as u8;
            pal[3][k] = ((a + 2 * b + 1) / 3) as u8;
        }
        pal[2][3] = 255;
        pal[3][3] = 255;
    } else {
        for k in 0..3 {
            pal[2][k] = ((pal[0][k] as u32 + pal[1][k] as u32) >> 1) as u8;
        }
        pal[2][3] = 255; // and pal[3] stays transparent black: 1-bit alpha
    }
    let bits = u32::from_le_bytes([block[so + 4], block[so + 5], block[so + 6], block[so + 7]]);
    std::array::from_fn(|i| pal[((bits >> (2 * i)) & 3) as usize])
}

/// `out` is w by h by 4. Data that ends early reads as zeros.
fn decode_dxt(src: &[u8], w: usize, h: usize, kind: u8, out: &mut [u8]) {
    let bw = w.div_ceil(4).max(1);
    let bh = h.div_ceil(4).max(1);
    let block_size = if kind == 1 { 8 } else { 16 };
    for by in 0..bh {
        for bx in 0..bw {
            let so = (by * bw + bx) * block_size;
            let mut block = [0u8; 16];
            let data = subarray(src, so, so + block_size);
            block[..data.len()].copy_from_slice(data);
            let mut pixels = dxt_colors(&block, if kind == 1 { 0 } else { 8 }, kind == 1);
            if kind == 3 {
                for (i, p) in pixels.iter_mut().enumerate() {
                    p[3] = ((block[i >> 1] >> ((i & 1) * 4)) & 0xf) * 17;
                }
            } else if kind == 5 {
                let (a0, a1) = (block[0] as u32, block[1] as u32);
                let mut pal = [a0, a1, 0, 0, 0, 0, 0, 0];
                if a0 > a1 {
                    for k in 1..=6 {
                        pal[k as usize + 1] = ((7 - k) * a0 + k * a1 + 3) / 7;
                    }
                } else {
                    for k in 1..=4 {
                        pal[k as usize + 1] = ((5 - k) * a0 + k * a1 + 2) / 5;
                    }
                    pal[7] = 255;
                }
                // 48 bits of 3-bit indices.
                let bits = u64::from_le_bytes(std::array::from_fn(|i| if i < 6 { block[i + 2] } else { 0 }));
                for (i, p) in pixels.iter_mut().enumerate() {
                    p[3] = pal[((bits >> (3 * i)) & 7) as usize] as u8;
                }
            }
            for (i, p) in pixels.iter().enumerate() {
                let (x, y) = (bx * 4 + i % 4, by * 4 + i / 4);
                if x < w && y < h {
                    out[(y * w + x) * 4..][..4].copy_from_slice(p);
                }
            }
        }
    }
}

/// Decodes one image's raw bytes to RGBA8.
pub fn decode_image(src: &[u8], format: i32, w: u32, h: u32) -> Result<Vec<u8>> {
    let n = w as u64 * h as u64;
    if n > MAX_PIXELS {
        return err("vtf: image too large");
    }
    let n = n as usize;
    let dxt = match format {
        IMAGE_FORMAT_DXT1 | IMAGE_FORMAT_DXT1_ONEBITALPHA => Some(1),
        IMAGE_FORMAT_DXT3 => Some(3),
        IMAGE_FORMAT_DXT5 => Some(5),
        _ => None,
    };
    let bpp = bytes_per_pixel(format) as usize;
    if dxt.is_none() {
        if src.len() < n.saturating_mul(bpp) {
            return err("vtf: truncated image data");
        }
        if matches!(format, IMAGE_FORMAT_P8 | IMAGE_FORMAT_R32F | IMAGE_FORMAT_RGB323232F | IMAGE_FORMAT_RGBA32323232F)
            || bpp == 0
        {
            // As the TypeScript: an empty image of such a format is no error.
            if n > 0 {
                return err(format!("vtf: unsupported image format {format}"));
            }
        }
    }
    let mut out = Vec::new();
    if out.try_reserve_exact(n * 4).is_err() {
        return err("vtf: out of memory");
    }
    out.resize(n * 4, 0u8);
    if let Some(kind) = dxt {
        decode_dxt(src, w as usize, h as usize, kind, &mut out);
        return Ok(out);
    }
    if n == 0 {
        return Ok(out);
    }
    for (s, o) in src.chunks_exact(bpp).zip(out.as_chunks_mut::<4>().0) {
        let word = || u16::from_le_bytes([s[0], s[1]]);
        let px: [u8; 4] = match format {
            IMAGE_FORMAT_RGBA8888 | IMAGE_FORMAT_UVWQ8888 | IMAGE_FORMAT_UVLX8888 => [s[0], s[1], s[2], s[3]],
            IMAGE_FORMAT_ABGR8888 => [s[3], s[2], s[1], s[0]],
            // Memory order A, R, G, B.
            IMAGE_FORMAT_ARGB8888 => [s[1], s[2], s[3], s[0]],
            IMAGE_FORMAT_BGRA8888 => [s[2], s[1], s[0], s[3]],
            IMAGE_FORMAT_BGRX8888 => [s[2], s[1], s[0], 255],
            IMAGE_FORMAT_RGB888 => [s[0], s[1], s[2], 255],
            IMAGE_FORMAT_RGB888_BLUESCREEN => {
                if s[..3] == [0, 0, 255] {
                    [0; 4]
                } else {
                    [s[0], s[1], s[2], 255]
                }
            }
            IMAGE_FORMAT_BGR888 => [s[2], s[1], s[0], 255],
            IMAGE_FORMAT_BGR888_BLUESCREEN => {
                if s[..3] == [255, 0, 0] {
                    [0; 4]
                } else {
                    [s[2], s[1], s[0], 255]
                }
            }
            // R in the low bits (Valve's names run from the top bit down).
            IMAGE_FORMAT_RGB565 => {
                let [b, g, r] = rgb565(word());
                [r, g, b, 255]
            }
            IMAGE_FORMAT_BGR565 => {
                let [r, g, b] = rgb565(word());
                [r, g, b, 255]
            }
            IMAGE_FORMAT_BGRA5551 | IMAGE_FORMAT_BGRX5551 => {
                let c = word();
                let a = if format == IMAGE_FORMAT_BGRX5551 || c & 0x8000 != 0 { 255 } else { 0 };
                [five((c >> 10) & 0x1f), five((c >> 5) & 0x1f), five(c & 0x1f), a]
            }
            IMAGE_FORMAT_BGRA4444 => {
                let c = word();
                let nib = |shift: u16| ((c >> shift) & 0xf) as u8 * 17;
                [nib(8), nib(4), nib(0), nib(12)]
            }
            IMAGE_FORMAT_I8 => [s[0], s[0], s[0], 255],
            IMAGE_FORMAT_IA88 => [s[0], s[0], s[0], s[1]],
            IMAGE_FORMAT_A8 => [0, 0, 0, s[0]],
            IMAGE_FORMAT_UV88 => {
                // Signed du/dv to a normal-map colour, z rebuilt.
                let u = (s[0] as i8) as f64 / 127.0;
                let v = (s[1] as i8) as f64 / 127.0;
                let z = js::max(0.0, 1.0 - u * u - v * v).sqrt();
                // A Uint8Array takes a number modulo 256.
                let byte = |c: f64| js::to_int32(js::round((c * 0.5 + 0.5) * 255.0)) as u8;
                [byte(u), byte(v), byte(z), 255]
            }
            IMAGE_FORMAT_RGBA16161616F => {
                let f = |i: usize| half_to_float(u16::from_le_bytes([s[i], s[i + 1]]));
                let a = js::round(js::min(1.0, js::max(0.0, f(6))) * 255.0);
                [tonemap(f(0)), tonemap(f(2)), tonemap(f(4)), js::to_int32(a) as u8]
            }
            IMAGE_FORMAT_RGBA16161616 => [s[1], s[3], s[5], s[7]],
            _ => return err(format!("vtf: unsupported image format {format}")),
        };
        *o = px;
    }
    Ok(out)
}
