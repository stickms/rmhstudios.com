//! Pictures through the browser's own decoders and canvas (`canvas-engine.ts`). Writing a picture through the canvas
//! drops its metadata.

use js_sys::{Array, Function, Object, Reflect, Uint8Array};
use leptos::prelude::{document, window};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Blob, File};

use super::super::kit::{self, call, construct, get, global};
use super::{new_blob, object_url, resolved};
use crate::calc::tool::pictures::crop::{self, Crop};
use crate::calc::tool::pictures::formats::{self, extension_of};
use crate::calc::tool::pictures::image::{self, Size};
use crate::calc::tool::pictures::settings::Image;

/// The most pixels a picture may have: Chromium's and Firefox's largest canvas.
const MAX_PIXELS: f64 = 268_435_456.0;

/// Why a picture could not be worked: `unreadable`, `encode-unsupported`, `too-small` or `too-large`.
pub type Refused = &'static str;

pub struct Picture {
    /// An `ImageBitmap` or an `<img>`: what a canvas draws.
    pub source: JsValue,
    pub size: Size,
}

impl Picture {
    pub fn close(&self) {
        if get(&self.source, "close").is_function() {
            let _ = call(&self.source, "close", &[]);
        }
    }
}

/// Safari paints no canvas past 4096 × 4096 and then hands back no file at all, so a bigger picture is scaled to fit.
fn canvas_limit() -> f64 {
    let agent = window().navigator().user_agent().unwrap_or_default();
    let has = |words: &[&str]| words.iter().any(|w| agent.contains(w));
    let safari = agent.contains("AppleWebKit") && !has(&["Chrome", "Chromium", "CriOS", "Android", "Edg"]);
    if safari || has(&["iPhone", "iPad", "iPod"]) { 16_777_216.0 } else { MAX_PIXELS }
}

fn sized(source: JsValue, width: &str, height: &str) -> Option<Picture> {
    let number = |name: &str| get(&source, name).as_f64().unwrap_or_default();
    let mut size = Size { width: number(width), height: number(height) };
    if size.width <= 0.0 || size.height <= 0.0 {
        size = Size { width: number("width"), height: number("height") };
    }
    (size.width > 0.0 && size.height > 0.0).then_some(Picture { source, size })
}

/// An SVG through an `<img>`: `createImageBitmap` does not take one everywhere.
async fn svg(file: &Blob) -> Option<Picture> {
    let url = object_url(file);
    let img = document().create_element("img").ok()?;
    let img: JsValue = img.into();
    kit::set(&img, "src", &url.as_str().into());
    let ready = resolved(call(&img, "decode", &[])).await;
    let _ = web_sys::Url::revoke_object_url(&url);
    ready?;
    // An SVG without a size draws at 300 × 150; give it a usable one.
    if get(&img, "naturalWidth").as_f64().unwrap_or_default() <= 0.0 {
        kit::set(&img, "width", &1024.into());
        kit::set(&img, "height", &1024.into());
    }
    sized(img, "naturalWidth", "naturalHeight")
}

async fn bitmap(args: &[JsValue]) -> Option<JsValue> {
    let create: Function = global("createImageBitmap")?.dyn_into().ok()?;
    let args: Array = args.iter().collect();
    resolved(create.apply(&JsValue::NULL, &args).ok()).await
}

async fn oriented(file: &Blob) -> Option<Picture> {
    let options = kit::object(&[("imageOrientation", "from-image")]);
    sized(bitmap(&[file.clone().into(), options]).await?, "width", "height")
}

/// The picture in `file` as the browser reads it; None where it cannot.
pub async fn browser_decode(file: &File) -> Option<Picture> {
    if extension_of(&file.name()) == "svg" || file.type_() == "image/svg+xml" {
        svg(file).await
    } else {
        oriented(file).await
    }
}

/// Refused before it is drawn, rather than left to exhaust the tab's memory.
pub fn bounded(picture: Picture) -> Result<Picture, Refused> {
    if picture.size.width * picture.size.height > MAX_PIXELS {
        picture.close();
        return Err("too-large");
    }
    Ok(picture)
}

pub async fn decoded(png: &Blob) -> Option<Picture> {
    sized(bitmap(&[png.clone().into()]).await?, "width", "height")
}

struct Canvas {
    element: JsValue,
    context: JsValue,
    size: Size,
}

fn canvas(size: Size) -> Result<Canvas, Refused> {
    let element: JsValue = document().create_element("canvas").map_err(|_| "encode-unsupported")?.into();
    kit::set(&element, "width", &size.width.into());
    kit::set(&element, "height", &size.height.into());
    let context = call(&element, "getContext", &["2d".into()]).filter(|c| c.is_object()).ok_or("encode-unsupported")?;
    kit::set(&context, "imageSmoothingQuality", &"high".into());
    Ok(Canvas { element, context, size })
}

impl Canvas {
    fn paint(&self, source: &JsValue, x: f64, y: f64, width: f64, height: f64) {
        let _ = call(&self.context, "drawImage", &[source.clone(), x.into(), y.into(), width.into(), height.into()]);
    }

    fn fill(&self, colour: &str) {
        kit::set(&self.context, "fillStyle", &colour.into());
        let args = [0.into(), 0.into(), self.size.width.into(), self.size.height.into()];
        let _ = call(&self.context, "fillRect", &args);
    }

    /// The canvas as a file of `mime`. A browser that cannot write a format hands back a PNG instead: said, not
    /// mislabelled.
    async fn blob(&self, mime: &str, quality: Option<f64>) -> Result<Blob, Refused> {
        let element = self.element.clone();
        let promise = js_sys::Promise::new(&mut |done, _| {
            let quality = quality.map_or(JsValue::UNDEFINED, Into::into);
            if call(&element, "toBlob", &[done.clone().into(), mime.into(), quality]).is_none() {
                let _ = done.call1(&JsValue::NULL, &JsValue::NULL);
            }
        });
        let value = resolved(Some(promise.into())).await.ok_or("too-large")?;
        let blob: Blob = value.dyn_into().map_err(|_| "too-large")?;
        if blob.type_() == mime { Ok(blob) } else { Err("encode-unsupported") }
    }
}

fn draw(picture: &Picture, wanted: Size, background: Option<&str>) -> Result<Canvas, Refused> {
    let size = image::fit_canvas(wanted, canvas_limit());
    let canvas = canvas(size)?;
    if let Some(colour) = background {
        canvas.fill(colour);
    }
    canvas.paint(&picture.source, 0.0, 0.0, size.width, size.height);
    Ok(canvas)
}

/// Whether this browser's canvas can write `mime`.
pub async fn can_write(mime: &str) -> bool {
    match canvas(Size { width: 2.0, height: 2.0 }) {
        Ok(canvas) => canvas.blob(mime, None).await.is_ok(),
        Err(_) => false,
    }
}

/// The part of `picture` inside `crop`, as a picture of its own.
pub async fn cropped(picture: Picture, cut: Option<Crop>) -> Result<Picture, Refused> {
    let Some(cut) = cut.filter(|_| !crop::is_full(cut)) else { return Ok(picture) };
    let full = draw(&picture, picture.size, None)?;
    let r = crop::pixels(cut, full.size.width, full.size.height);
    let args = [full.element.clone(), r.x.into(), r.y.into(), r.width.into(), r.height.into()];
    let source = bitmap(&args).await.ok_or("unreadable")?;
    picture.close();
    Ok(Picture { source, size: Size { width: r.width, height: r.height } })
}

pub fn size_under(picture: &Picture, settings: &Image) -> Size {
    image::target_size(picture.size, settings.max_side, settings.width, settings.height)
}

async fn ico(picture: &Picture, sides: &[u32]) -> Result<Blob, Refused> {
    let mut images = Vec::new();
    for &side in sides {
        // Square: the picture fitted inside, centred, on transparency.
        let square = f64::from(side);
        let canvas = canvas(Size { width: square, height: square })?;
        let k = (square / picture.size.width).min(square / picture.size.height);
        let w = (picture.size.width * k).round().max(1.0);
        let h = (picture.size.height * k).round().max(1.0);
        canvas.paint(&picture.source, ((square - w) / 2.0).floor(), ((square - h) / 2.0).floor(), w, h);
        let png = canvas.blob("image/png", None).await?;
        images.push((side, kit::bytes(&png).await.ok_or("too-large")?));
    }
    kit::blob(&image::encode_ico(&images), "image/x-icon").ok_or("too-large")
}

/// `picture` written as `target` at `size`.
pub async fn encode(
    picture: &Picture,
    target: &str,
    settings: &Image,
    size: Size,
    quality: f64,
) -> Result<Blob, Refused> {
    match target {
        "bmp" => {
            let canvas = draw(picture, size, None)?;
            let (width, height) = (canvas.size.width, canvas.size.height);
            let args = [0.into(), 0.into(), width.into(), height.into()];
            let data = call(&canvas.context, "getImageData", &args).ok_or("too-large")?;
            let rgba = Uint8Array::new(&get(&data, "data")).to_vec();
            let bytes =
                image::encode_bmp(&rgba, width as usize, height as usize, image::hex_to_rgb(&settings.background));
            kit::blob(&bytes, "image/bmp").ok_or("too-large")
        }
        "ico" => ico(picture, &settings.ico_sizes).await,
        _ => {
            let mime = if target == "gif-still" { "image/png" } else { formats::target(target).mime };
            let opaque = target == "jpg";
            let canvas = draw(picture, size, opaque.then_some(settings.background.as_str()))?;
            canvas.blob(mime, (mime != "image/png").then_some(quality / 100.0)).await
        }
    }
}

/// `picture` as close under `max` bytes as the format allows: the quality is searched first, then the picture is made
/// smaller a step at a time.
pub async fn fit(picture: &Picture, target: &str, settings: &Image, max: f64) -> Result<Blob, Refused> {
    let lossy = matches!(target, "jpg" | "webp" | "avif");
    let mut size = size_under(picture, settings);
    for _ in 0..12 {
        if lossy {
            let mut lo = 20.0;
            let mut hi = settings.quality.min(95.0);
            let top = encode(picture, target, settings, size, hi).await?;
            if top.size() <= max {
                return Ok(top);
            }
            let mut best = None;
            for _ in 0..6 {
                if lo > hi {
                    break;
                }
                let mid = ((lo + hi) / 2.0).round();
                let blob = encode(picture, target, settings, size, mid).await?;
                if blob.size() <= max {
                    best = Some(blob);
                    lo = mid + 1.0;
                } else {
                    hi = mid - 1.0;
                }
            }
            if let Some(best) = best {
                return Ok(best);
            }
        } else {
            let blob = encode(picture, target, settings, size, settings.quality).await?;
            if blob.size() <= max {
                return Ok(blob);
            }
        }
        if size.width <= 16.0 || size.height <= 16.0 {
            break;
        }
        size = Size { width: (size.width * 0.8).round().max(1.0), height: (size.height * 0.8).round().max(1.0) };
    }
    Err("too-small")
}

/// Pictures drawn as PNG frames of one size: the first one's, held to `max_width` and to even numbers.
pub async fn frames(pictures: Vec<Picture>, max_width: f64) -> Result<Vec<Blob>, Refused> {
    let Some(first) = pictures.first() else { return Ok(Vec::new()) };
    let Size { mut width, mut height } = first.size;
    if max_width > 0.0 && width > max_width {
        height = (height * max_width / width).round();
        width = max_width;
    }
    width -= width % 2.0;
    height -= height % 2.0;
    let mut out = Vec::new();
    for picture in pictures {
        let canvas = canvas(Size { width, height })?;
        let k = (width / picture.size.width).min(height / picture.size.height);
        let (w, h) = ((picture.size.width * k).round(), (picture.size.height * k).round());
        canvas.paint(&picture.source, ((width - w) / 2.0).round(), ((height - h) / 2.0).round(), w, h);
        out.push(canvas.blob("image/png", None).await?);
        picture.close();
    }
    Ok(out)
}

/// A still picture redrawn as a PNG, for the clipboard.
pub async fn as_png(blob: &Blob) -> Option<Blob> {
    let picture = decoded(blob).await?;
    let canvas = draw(&picture, picture.size, None).ok()?;
    picture.close();
    canvas.blob("image/png", None).await.ok()
}

/// A `{ name: value }` object whose value may be a promise, as `ClipboardItem` takes.
pub fn clipboard_item(mime: &str, value: &JsValue) -> Option<JsValue> {
    let entry = Object::new();
    Reflect::set(&entry, &mime.into(), value).ok()?;
    construct(&global("ClipboardItem")?, &[entry.into()])
}

pub fn text_blob(text: &str, mime: &str) -> Option<Blob> {
    new_blob(&[text.into()], mime)
}
