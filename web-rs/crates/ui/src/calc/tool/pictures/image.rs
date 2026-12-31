//! The picture formats the browser's canvas cannot write, and the size a converted picture gets (`image-encode.ts`).

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

/// An exact width and/or height when given, else the longest side held to `max_side`.
pub fn target_size(source: Size, max_side: f64, width: f64, height: f64) -> Size {
    let (w, h) = (source.width, source.height);
    if width > 0.0 && height > 0.0 {
        return Size { width: width.round(), height: height.round() };
    }
    if width > 0.0 {
        return Size { width: width.round(), height: (h * width / w).round().max(1.0) };
    }
    if height > 0.0 {
        return Size { width: (w * height / h).round().max(1.0), height: height.round() };
    }
    let longest = w.max(h);
    if max_side <= 0.0 || longest <= max_side {
        return source;
    }
    let k = max_side / longest;
    Size { width: (w * k).round().max(1.0), height: (h * k).round().max(1.0) }
}

/// `size`, scaled down in proportion so its area fits `limit` pixels (the browser's largest canvas).
pub fn fit_canvas(size: Size, limit: f64) -> Size {
    let area = size.width * size.height;
    if area <= limit {
        return size;
    }
    let k = (limit / area).sqrt();
    Size { width: (size.width * k).floor().max(1.0), height: (size.height * k).floor().max(1.0) }
}

/// `#rrggbb` as three bytes; white when the text is not a colour.
pub fn hex_to_rgb(hex: &str) -> [u8; 3] {
    let at = |i: usize| hex.get(i..i + 2).and_then(|p| u8::from_str_radix(p, 16).ok());
    match (hex.len() == 7 && hex.starts_with('#'), at(1), at(3), at(5)) {
        (true, Some(r), Some(g), Some(b)) => [r, g, b],
        _ => [255, 255, 255],
    }
}

/// A 24-bit BMP of RGBA pixels, transparent pixels laid over `background`.
pub fn encode_bmp(rgba: &[u8], width: usize, height: usize, background: [u8; 3]) -> Vec<u8> {
    let row = (width * 3).div_ceil(4) * 4;
    let data = row * height;
    let mut out = vec![0; 54 + data];
    let put32 = |out: &mut [u8], at: usize, v: u32| out[at..at + 4].copy_from_slice(&v.to_le_bytes());
    out[0] = b'B';
    out[1] = b'M';
    put32(&mut out, 2, (54 + data) as u32);
    put32(&mut out, 10, 54);
    put32(&mut out, 14, 40);
    put32(&mut out, 18, width as u32);
    put32(&mut out, 22, height as u32);
    out[26] = 1;
    out[28] = 24;
    put32(&mut out, 34, data as u32);
    put32(&mut out, 38, 2835);
    put32(&mut out, 42, 2835);
    let [br, bg, bb] = background.map(f64::from);
    for y in 0..height {
        let src = (height - 1 - y) * width * 4;
        for x in 0..width {
            let i = src + x * 4;
            let a = f64::from(rgba[i + 3]) / 255.0;
            let mix = |c: u8, back: f64| (f64::from(c) * a + back * (1.0 - a)).round() as u8;
            let dst = 54 + y * row + x * 3;
            out[dst] = mix(rgba[i + 2], bb);
            out[dst + 1] = mix(rgba[i + 1], bg);
            out[dst + 2] = mix(rgba[i], br);
        }
    }
    out
}

/// An ICO holding one PNG per size. A 256-pixel entry is written as 0 in the directory.
pub fn encode_ico(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0, 0, 1, 0];
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len();
    for (size, png) in images {
        let side = if *size >= 256 { 0 } else { *size as u8 };
        out.extend_from_slice(&[side, side, 0, 0, 1, 0, 32, 0]);
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        offset += png.len();
    }
    for (_, png) in images {
        out.extend_from_slice(png);
    }
    out
}

/// A GIF's length in seconds, from its frame delays (`gif.ts`). Browsers play a delay under 2 hundredths as 10.
pub fn gif_duration(b: &[u8]) -> Option<f64> {
    if b.len() < 13 || &b[..3] != b"GIF" {
        return None;
    }
    let at = |i: usize| b.get(i).copied().unwrap_or(0);
    let table = |flags: u8| if flags & 0x80 != 0 { 3 * (1usize << ((flags & 7) + 1)) } else { 0 };
    let mut i = 13 + table(b[10]);
    let (mut centis, mut frames, mut pending) = (0u64, 0u32, 0u16);
    let skip = |i: &mut usize| {
        while *i < b.len() {
            let size = usize::from(b[*i]);
            *i += 1;
            if size == 0 {
                return;
            }
            *i += size;
        }
    };
    while i < b.len() {
        match b[i] {
            0x3b => break,
            0x21 => {
                if at(i + 1) == 0xf9 && at(i + 2) == 4 {
                    pending = u16::from(at(i + 4)) | (u16::from(at(i + 5)) << 8);
                    i += 8;
                    continue;
                }
                i += 2;
                skip(&mut i);
            }
            0x2c => {
                let local = at(i + 9);
                i += 10 + table(local) + 1;
                skip(&mut i);
                frames += 1;
                centis += u64::from(if pending < 2 { 10 } else { pending });
                pending = 0;
            }
            _ => return (frames > 0).then_some(centis as f64 / 100.0),
        }
    }
    (frames > 1).then_some(centis as f64 / 100.0)
}
