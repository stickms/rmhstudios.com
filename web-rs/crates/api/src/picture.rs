//! `lib/image-optimize.ts`: a picture read, turned upright, made to fit and written anew, so that nothing a camera
//! wrote about it survives. `image` reads and resizes, libwebp writes WebP.
//!
//! What differs from sharp: AVIF is not written (WebP is, and is said to be), a colour profile is dropped without being
//! applied, and the bytes are another encoder's.

use std::io::Cursor;

use bytes::Bytes;
use image::codecs::gif::GifDecoder;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPDecoder;
use image::imageops::FilterType;
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageReader, Limits};

/// sharp's `limitInputPixels`, for all the frames together.
const MOST_PIXELS: u64 = 268_402_689;
/// What a decoder may take.
const MOST_MEMORY: u64 = 1 << 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Webp,
    Jpeg,
    Png,
}

impl Format {
    pub fn content_type(self) -> &'static str {
        match self {
            Format::Webp => "image/webp",
            Format::Jpeg => "image/jpeg",
            Format::Png => "image/png",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Format::Webp => ".webp",
            Format::Jpeg => ".jpg",
            Format::Png => ".png",
        }
    }

    /// `parseFormat` and `negotiateFormat`: what `?f=` or `Accept` ask for. AVIF is answered with WebP.
    pub fn negotiate(accept: Option<&str>) -> Format {
        match accept {
            Some(accept) if !accept.is_empty() && !accept.contains("image/avif") && !accept.contains("image/webp") => {
                Format::Jpeg
            }
            _ => Format::Webp,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Want {
    /// The box it must fit in. It is never made larger.
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub quality: u8,
    pub format: Format,
    /// Keep every frame.
    pub animated: bool,
    /// Turn it as its EXIF says.
    pub upright: bool,
}

impl Default for Want {
    fn default() -> Self {
        Want { width: None, height: None, quality: 80, format: Format::Webp, animated: false, upright: false }
    }
}

#[derive(Debug)]
pub struct Picture {
    pub data: Bytes,
    pub content_type: &'static str,
    pub width: u32,
    /// Of one frame.
    pub height: u32,
}

/// Why a picture could not be read or written. A broken upload is the sender's fault.
#[derive(Debug)]
pub struct Unreadable(pub String);

fn unreadable(error: impl std::fmt::Display) -> Unreadable {
    Unreadable(error.to_string())
}

fn limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_alloc = Some(MOST_MEMORY);
    limits
}

fn reader(data: &[u8]) -> Result<ImageReader<Cursor<&[u8]>>, Unreadable> {
    let mut reader = ImageReader::new(Cursor::new(data)).with_guessed_format().map_err(unreadable)?;
    reader.limits(limits());
    Ok(reader)
}

/// `imageDimensions`: how large it is, without reading it all.
pub fn dimensions(data: &[u8]) -> Option<(u32, u32)> {
    let (width, height) = reader(data).ok()?.into_dimensions().ok()?;
    (width > 0 && height > 0).then_some((width, height))
}

fn fitted(image: DynamicImage, want: &Want) -> DynamicImage {
    let (width, height) = (image.width(), image.height());
    let scale =
        [want.width.map(|w| f64::from(w) / f64::from(width)), want.height.map(|h| f64::from(h) / f64::from(height))]
            .into_iter()
            .flatten()
            .fold(1.0, f64::min);
    if scale >= 1.0 {
        return image;
    }
    let to = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    image.resize_exact(to(width), to(height), FilterType::Lanczos3)
}

fn write(image: &DynamicImage, want: &Want) -> Result<Vec<u8>, Unreadable> {
    let mut out = Vec::new();
    match want.format {
        Format::Webp => {
            let (width, height) = (image.width(), image.height());
            let quality = f32::from(want.quality);
            let written = if image.color().has_alpha() {
                let pixels = image.to_rgba8();
                webp::Encoder::from_rgba(&pixels, width, height).encode_simple(false, quality).map(|m| m.to_vec())
            } else {
                let pixels = image.to_rgb8();
                webp::Encoder::from_rgb(&pixels, width, height).encode_simple(false, quality).map(|m| m.to_vec())
            };
            out = written.map_err(|why| Unreadable(format!("{why:?}")))?;
        }
        Format::Jpeg => {
            let encoder = JpegEncoder::new_with_quality(&mut out, want.quality);
            image.to_rgb8().write_with_encoder(encoder).map_err(unreadable)?;
        }
        Format::Png => image.write_with_encoder(PngEncoder::new(&mut out)).map_err(unreadable)?,
    }
    Ok(out)
}

/// Every frame, fitted, as an animated WebP. None for a picture of one frame.
fn animation(data: &[u8], want: &Want) -> Result<Option<Picture>, Unreadable> {
    let frames = match crate::sniff::image_type(data) {
        Some("image/gif") => {
            let mut decoder = GifDecoder::new(Cursor::new(data)).map_err(unreadable)?;
            decoder.set_limits(limits()).map_err(unreadable)?;
            decoder.into_frames()
        }
        Some("image/webp") => {
            let decoder = WebPDecoder::new(Cursor::new(data)).map_err(unreadable)?;
            if !decoder.has_animation() {
                return Ok(None);
            }
            decoder.into_frames()
        }
        _ => return Ok(None),
    };
    let mut kept = Vec::new();
    let mut pixels = 0u64;
    let mut at = 0i32;
    for frame in frames {
        let frame = frame.map_err(unreadable)?;
        let (num, den) = frame.delay().numer_denom_ms();
        let image = DynamicImage::ImageRgba8(frame.into_buffer());
        pixels += u64::from(image.width()) * u64::from(image.height());
        if pixels > MOST_PIXELS {
            return Err(Unreadable("too many pixels".to_owned()));
        }
        kept.push((fitted(image, want).into_rgba8(), at));
        at = at.saturating_add(i32::try_from(num / den.max(1)).unwrap_or(100));
    }
    if kept.len() < 2 {
        return Ok(None);
    }
    let (width, height) = kept[0].0.dimensions();
    let mut config = webp::WebPConfig::new().map_err(|()| Unreadable("no config".to_owned()))?;
    config.quality = f32::from(want.quality);
    let mut encoder = webp::AnimEncoder::new(width, height, &config);
    encoder.set_loop_count(0);
    for (image, start) in &kept {
        encoder.add_frame(webp::AnimFrame::from_rgba(image, width, height, *start));
    }
    let data = encoder.try_encode().map_err(|why| Unreadable(format!("{why:?}")))?.to_vec();
    Ok(Some(Picture { data: data.into(), content_type: "image/webp", width, height }))
}

fn work(data: &[u8], want: Want) -> Result<Picture, Unreadable> {
    let (width, height) = dimensions(data).ok_or_else(|| Unreadable("no picture".to_owned()))?;
    if u64::from(width) * u64::from(height) > MOST_PIXELS {
        return Err(Unreadable("too many pixels".to_owned()));
    }
    if want.animated
        && want.format == Format::Webp
        && let Some(moving) = animation(data, &want)?
    {
        return Ok(moving);
    }
    let mut decoder = reader(data)?.into_decoder().map_err(unreadable)?;
    let turn = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).map_err(unreadable)?;
    if want.upright
        && let Some(turn) = turn
    {
        image.apply_orientation(turn);
    }
    let image = fitted(image, &want);
    let data = write(&image, &want)?;
    Ok(Picture {
        data: data.into(),
        content_type: want.format.content_type(),
        width: image.width(),
        height: image.height(),
    })
}

/// `optimizeImage`, off the threads that answer requests, and no more at once than there are cores.
pub async fn optimize(data: Bytes, want: Want) -> Result<Picture, Unreadable> {
    static TURNS: std::sync::LazyLock<tokio::sync::Semaphore> = std::sync::LazyLock::new(|| {
        tokio::sync::Semaphore::new(std::thread::available_parallelism().map_or(2, usize::from))
    });
    let _turn = TURNS.acquire().await.map_err(unreadable)?;
    // A panic in a decoder is a broken picture.
    tokio::task::spawn_blocking(move || work(&data, want)).await.map_err(unreadable)?
}

/// The pictures of the first frame, turned upright.
fn upright(data: &[u8]) -> Result<DynamicImage, Unreadable> {
    let (width, height) = dimensions(data).ok_or_else(|| Unreadable("no picture".to_owned()))?;
    if u64::from(width) * u64::from(height) > MOST_PIXELS {
        return Err(Unreadable("too many pixels".to_owned()));
    }
    let mut decoder = reader(data)?.into_decoder().map_err(unreadable)?;
    let turn = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).map_err(unreadable)?;
    if let Some(turn) = turn {
        image.apply_orientation(turn);
    }
    Ok(image)
}

fn webp(image: &DynamicImage, quality: u8) -> Result<Picture, Unreadable> {
    let want = Want { width: None, height: None, format: Format::Webp, quality, upright: true, animated: false };
    let data = write(image, &want)?;
    Ok(Picture { data: data.into(), content_type: "image/webp", width: image.width(), height: image.height() })
}

/// A linear value of sRGB.
fn linear(byte: u8) -> f64 {
    let v = f64::from(byte) / 255.0;
    if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

/// Where the most of interest is in a picture, after libvips' `attention`: edges, the colour of skin and saturation,
/// on a copy of 32 by 32, blurred. It is that method and not those pixels.
fn attention(image: &DynamicImage, side: u32) -> (f64, f64) {
    const N: usize = 32;
    let small = image.resize_exact(N as u32, N as u32, FilterType::Triangle).to_rgb8();
    // X, Y and Z of D65, from 0 to 100.
    let xyz: Vec<[f64; 3]> = small
        .pixels()
        .map(|p| {
            let [r, g, b] = [linear(p[0]), linear(p[1]), linear(p[2])];
            [
                100.0 * (0.4124 * r + 0.3576 * g + 0.1805 * b),
                100.0 * (0.2126 * r + 0.7152 * g + 0.0722 * b),
                100.0 * (0.0193 * r + 0.1192 * g + 0.9505 * b),
            ]
        })
        .collect();
    let at = |x: usize, y: usize| xyz[y * N + x];
    let mut sum = vec![0.0f64; N * N];
    for y in 0..N {
        for x in 0..N {
            let [cx, cy, cz] = at(x, y);
            let around = at(x.saturating_sub(1), y)[1]
                + at((x + 1).min(N - 1), y)[1]
                + at(x, y.saturating_sub(1))[1]
                + at(x, (y + 1).min(N - 1))[1];
            let edge = (5.0 * (4.0 * cy - around)).abs();
            let mut score = edge;
            if cy > 5.0 {
                let length = (cx * cx + cy * cy + cz * cz).sqrt();
                let off = [cx / length - 0.78, cy / length - 0.57, cz / length - 0.44];
                let distance = off.iter().map(|d| d * d).sum::<f64>().sqrt();
                score += (100.0 - 100.0 * distance).max(0.0);
                // The a of Lab, green to red.
                let f = |t: f64| if t > 0.008_856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
                score += (500.0 * (f(cx / 95.047) - f(cy / 100.0))).max(0.0);
            }
            sum[y * N + x] = score;
        }
    }
    let scale = f64::from(N as u32);
    let (hscale, vscale) = (scale / f64::from(image.width()), scale / f64::from(image.height()));
    let sigma = ((f64::from(side) * hscale).hypot(f64::from(side) * vscale) / 10.0).max(1.0);
    let reach = (sigma * 2.5).ceil() as isize;
    let blur = |from: &[f64], across: bool| -> Vec<f64> {
        (0..N * N)
            .map(|i| {
                let (x, y) = ((i % N) as isize, (i / N) as isize);
                (-reach..=reach)
                    .map(|d| {
                        let (x, y) = if across { (x + d, y) } else { (x, y + d) };
                        let (x, y) = (x.clamp(0, N as isize - 1) as usize, y.clamp(0, N as isize - 1) as usize);
                        from[y * N + x] * (-((d * d) as f64) / (2.0 * sigma * sigma)).exp()
                    })
                    .sum()
            })
            .collect()
    };
    let sum = blur(&blur(&sum, true), false);
    let best = sum.iter().enumerate().fold((0, f64::MIN), |best, (i, &v)| if v > best.1 { (i, v) } else { best }).0;
    ((best % N) as f64 / hscale, (best / N) as f64 / vscale)
}

/// `resize(side, side, { fit: 'cover', position: attention })`, written as WebP.
pub async fn cover_attention(data: Bytes, side: u32, quality: u8) -> Result<Picture, Unreadable> {
    tokio::task::spawn_blocking(move || {
        let image = upright(&data)?;
        let scale = f64::from(side) / f64::from(image.width().min(image.height()));
        let to = |length: u32| ((f64::from(length) * scale).round() as u32).max(side);
        let image = image.resize_exact(to(image.width()), to(image.height()), FilterType::Lanczos3);
        let (x, y) = attention(&image, side);
        let corner = |centre: f64, length: u32| {
            (centre - f64::from(side) / 2.0).clamp(0.0, f64::from(length - side)).round() as u32
        };
        webp(&image.crop_imm(corner(x, image.width()), corner(y, image.height()), side, side), quality)
    })
    .await
    .map_err(unreadable)?
}

/// `renderBannerRendition`: the centred region of 3 by 1, at most 1500 wide, as WebP.
pub async fn banner(data: Bytes) -> Result<Picture, Unreadable> {
    tokio::task::spawn_blocking(move || {
        let image = upright(&data)?;
        let (width, height) = (image.width(), image.height());
        let third = (f64::from(width) / 3.0).round() as u32;
        let (w, h) = if third > height { ((height * 3).min(width), height) } else { (width, third) };
        if w < 1 || h < 1 {
            return Err(Unreadable("too small".to_owned()));
        }
        let region = image.crop_imm((width - w) / 2, (height - h) / 2, w, h);
        let to = w.min(1500);
        let tall = ((f64::from(to) / 3.0).round() as u32).max(1);
        webp(&region.resize_exact(to, tall, FilterType::Lanczos3), 82)
    })
    .await
    .map_err(unreadable)?
}

#[cfg(test)]
mod tests {
    use image::{Frame, RgbaImage};

    use super::*;

    fn png(width: u32, height: u32) -> Bytes {
        let mut out = Vec::new();
        DynamicImage::new_rgba8(width, height).write_with_encoder(PngEncoder::new(&mut out)).unwrap();
        out.into()
    }

    #[tokio::test]
    async fn a_square_and_a_banner_are_cut() {
        let square = cover_attention(png(900, 600), 512, 82).await.unwrap();
        assert_eq!((square.width, square.height), (512, 512));
        let wide = banner(png(3000, 2000)).await.unwrap();
        assert_eq!((wide.width, wide.height), (1500, 500));
    }

    #[tokio::test]
    async fn fitted_and_never_larger() {
        let want = Want { width: Some(100), height: Some(100), ..Want::default() };
        let small = optimize(png(400, 200), want).await.unwrap();
        assert_eq!((small.width, small.height, small.content_type), (100, 50, "image/webp"));
        assert_eq!(crate::sniff::image_type(&small.data), Some("image/webp"));
        let same = optimize(png(20, 10), Want { format: Format::Jpeg, ..want }).await.unwrap();
        assert_eq!((same.width, same.height), (20, 10));
        assert!(optimize("junk".into(), want).await.is_err());
    }

    #[tokio::test]
    async fn an_animation_stays_one() {
        let mut gif = Vec::new();
        {
            let mut encoder = image::codecs::gif::GifEncoder::new(&mut gif);
            let frame = |shade| Frame::new(RgbaImage::from_pixel(8, 8, image::Rgba([shade, 0, 0, 255])));
            encoder.encode_frames([frame(0), frame(255)]).unwrap();
        }
        let moving = optimize(gif.into(), Want { animated: true, ..Want::default() }).await.unwrap();
        assert!(WebPDecoder::new(Cursor::new(&moving.data[..])).unwrap().has_animation());
    }
}
