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
