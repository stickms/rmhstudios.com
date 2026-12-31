//! The pictures a card draws (`lib/og/media.server.ts`): read from the site's own files, its own addresses or another
//! host, turned the right way up, cut to their box and handed to the card as a `data:` address.

use std::io::Cursor;
use std::path::{Component, Path};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, Rgb, RgbImage};

use crate::Env;
use crate::html::data_uri;

const MOST_BYTES: usize = 12 * 1024 * 1024;
/// A picture of more pixels than this is not opened: a few bytes can say they are very many.
const MOST_PIXELS: u32 = 12_000;

/// A picture at the size it is drawn at.
pub struct Picture {
    pub src: String,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Fit {
    Cover,
    /// Inside the box, never larger than it is.
    Contain,
}

/// The bytes a source names: `/api/…` through the site, another path from `public/`, or an address elsewhere.
pub async fn read(env: &Env, source: &str) -> Option<Vec<u8>> {
    let bytes = if source.starts_with("/api/") {
        env.host.own(source).await?
    } else if source.starts_with('/') {
        public(env, source).await?
    } else if source.len() > 8 && (starts(source, "http://") || starts(source, "https://")) {
        env.host.remote(source, MOST_BYTES).await?
    } else {
        return None;
    };
    (!bytes.is_empty() && bytes.len() <= MOST_BYTES).then_some(bytes)
}

fn starts(text: &str, head: &str) -> bool {
    text.get(..head.len()).is_some_and(|at| at.eq_ignore_ascii_case(head))
}

/// A file under `public/`, and nothing above it.
pub async fn public(env: &Env, path: &str) -> Option<Vec<u8>> {
    let path = path.split(['?', '#']).next()?.trim_start_matches('/');
    if !Path::new(path).components().all(|part| matches!(part, Component::Normal(_))) {
        return None;
    }
    let file = env.public.join(path);
    tokio::task::spawn_blocking(move || {
        let fits = std::fs::metadata(&file).ok()?.len() <= MOST_BYTES as u64;
        fits.then(|| std::fs::read(&file).ok())?
    })
    .await
    .ok()?
}

/// Decoded, and turned as its EXIF says: phone photos are stored on their side.
fn open(bytes: &[u8]) -> Option<DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MOST_PIXELS);
    limits.max_image_height = Some(MOST_PIXELS);
    limits.max_alloc = Some(256 << 20);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let turned = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    if let Some(turned) = turned {
        image.apply_orientation(turned);
    }
    Some(image)
}

/// Its width and height, without decoding it.
pub fn measure(bytes: &[u8]) -> Option<(u32, u32)> {
    ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?.into_dimensions().ok()
}

/// Cut to `width`×`height` and encoded: a PNG where its own transparency has to last, else a JPEG on white.
pub fn encode(bytes: &[u8], width: u32, height: u32, fit: Fit, alpha: bool) -> Option<Picture> {
    if width == 0 || height == 0 {
        return None;
    }
    let image = open(bytes)?;
    let image = match fit {
        Fit::Cover => cover(&image, width, height),
        Fit::Contain if image.width() <= width && image.height() <= height => image,
        Fit::Contain => image.resize(width, height, FilterType::Lanczos3),
    };
    let (width, height) = (image.width(), image.height());
    let mut out = Vec::new();
    let src = if alpha {
        image.write_to(&mut Cursor::new(&mut out), ImageFormat::Png).ok()?;
        data_uri("image/png", &out)
    } else {
        let rgba = image.to_rgba8();
        let flat = RgbImage::from_fn(width, height, |x, y| {
            let [r, g, b, a] = rgba.get_pixel(x, y).0;
            let on = |c: u8| ((u32::from(c) * u32::from(a) + 255 * (255 - u32::from(a)) + 127) / 255) as u8;
            Rgb([on(r), on(g), on(b)])
        });
        flat.write_with_encoder(JpegEncoder::new_with_quality(&mut out, 82)).ok()?;
        data_uri("image/jpeg", &out)
    };
    Some(Picture { src, width: f64::from(width), height: f64::from(height) })
}

/// Scaled to cover the box, and cut where the eye would look first: sharp's `attention` (libvips's smartcrop), which
/// scores edges, skin and strong colour in a small copy and centres the box on the best place.
pub(crate) fn cover(image: &DynamicImage, width: u32, height: u32) -> DynamicImage {
    let scale = (f64::from(width) / f64::from(image.width())).max(f64::from(height) / f64::from(image.height()));
    let sized = |side: u32, least: u32| ((f64::from(side) * scale).round() as u32).max(least);
    let whole = image.resize_exact(sized(image.width(), width), sized(image.height(), height), FilterType::Lanczos3);
    if whole.width() == width && whole.height() == height {
        return whole;
    }
    let (x, y) = attention(&whole);
    let at = |point: f64, side: u32, of: u32| ((point - f64::from(side) / 2.0).max(0.0) as u32).min(of - side);
    whole.crop_imm(at(x, width, whole.width()), at(y, height, whole.height()), width, height)
}

/// The point of most interest, in the picture's own pixels.
fn attention(image: &DynamicImage) -> (f64, f64) {
    const N: usize = 32;
    let small = image.resize_exact(N as u32, N as u32, FilterType::Triangle).to_rgb8();
    let linear = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let xyz: Vec<[f64; 3]> = small
        .pixels()
        .map(|p| {
            let [r, g, b] = p.0.map(linear);
            [
                100.0 * (0.4124 * r + 0.3576 * g + 0.1805 * b),
                100.0 * (0.2126 * r + 0.7152 * g + 0.0722 * b),
                100.0 * (0.0193 * r + 0.1192 * g + 0.9505 * b),
            ]
        })
        .collect();
    let light = |x: usize, y: usize| xyz[y * N + x][1];
    let mut score = vec![0.0f64; N * N];
    for y in 0..N {
        for x in 0..N {
            let [cx, cy, cz] = xyz[y * N + x];
            if cy <= 5.0 {
                continue;
            }
            let around = light(x.saturating_sub(1), y)
                + light((x + 1).min(N - 1), y)
                + light(x, y.saturating_sub(1))
                + light(x, (y + 1).min(N - 1));
            let edge = (4.0 * cy - around).abs() * 5.0;
            let long = (cx * cx + cy * cy + cz * cz).sqrt().max(1e-6);
            let away = ((cx / long - 0.78).powi(2) + (cy / long - 0.57).powi(2) + (cz / long - 0.44).powi(2)).sqrt();
            let skin = (100.0 - 100.0 * away).max(0.0);
            // CIELAB's `a`, how far from grey towards red.
            let f = |t: f64| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
            let colour = 500.0 * (f(cx / 95.047) - f(cy / 100.0));
            score[y * N + x] = edge + skin + colour;
        }
    }
    // Blurred, so that one bright speck does not win over a face.
    let weights: Vec<f64> = (-6i32..=6).map(|d| (-f64::from(d * d) / 18.0).exp()).collect();
    let blur = |from: &[f64], across: bool| -> Vec<f64> {
        (0..N * N)
            .map(|i| {
                let (x, y) = ((i % N) as i32, (i / N) as i32);
                weights
                    .iter()
                    .enumerate()
                    .map(|(k, weight)| {
                        let d = k as i32 - 6;
                        let (x, y) = if across { (x + d, y) } else { (x, y + d) };
                        let clamp = |v: i32| v.clamp(0, N as i32 - 1) as usize;
                        from[clamp(y) * N + clamp(x)] * weight
                    })
                    .sum()
            })
            .collect()
    };
    let blurred = blur(&blur(&score, true), false);
    let best = (0..N * N).fold(0, |best, i| if blurred[i] > blurred[best] { i } else { best });
    let back = |cell: usize, side: u32| (cell as f64 + 0.5) / N as f64 * f64::from(side);
    (back(best % N, image.width()), back(best / N, image.height()))
}

/// `loadOgImage`.
pub async fn load(env: &Env, source: &str, width: f64, height: f64, fit: Fit, alpha: bool) -> Option<Picture> {
    let bytes = read(env, source).await?;
    let (width, height) = (width.round() as u32, height.round() as u32);
    tokio::task::spawn_blocking(move || encode(&bytes, width, height, fit, alpha)).await.ok()?
}

/// An author's avatar, at the one size every card asks for.
pub async fn avatar(env: &Env, url: Option<&str>) -> Option<String> {
    Some(load(env, url?, 128.0, 128.0, Fit::Cover, true).await?.src)
}

/// The first source that is large enough to stand beside a card's words.
pub async fn first_large(env: &Env, sources: &[String]) -> Option<String> {
    const LARGE_ENOUGH: f64 = 400.0;
    for source in sources {
        let Some(bytes) = read(env, source).await else { continue };
        let Some((width, height)) = measure(&bytes) else { continue };
        if f64::from(width.min(height)) >= LARGE_ENOUGH * 0.6 && f64::from(width.max(height)) >= LARGE_ENOUGH {
            return Some(source.clone());
        }
    }
    None
}
